//! Lock consecutive join-order trios once per series. The lowest connected client id
//! of each trio at the start of the draft is captain; absent captains time out.
use super::*;
use sotd_shared::draft_series::*;

#[derive(Resource)]
struct Clock {
    deadline: f64,
    turn_deadline: f64,
    allowance: f64,
}

pub struct DraftPlugin;
impl Plugin for DraftPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<series::Tournament>()
            .add_observer(on_pick)
            .add_observer(series::save_departed_objectives);
    }
}

pub fn begin(world: &mut World) {
    let round = world.resource::<MatchState>().match_num + 1;
    let seed = world.resource::<ServerCfg>().seed ^ round.wrapping_mul(0x9E37_79B9);
    if world.resource::<series::Tournament>().roster.is_empty() {
        let mut entrants: Vec<_> = world
            .query_filtered::<(Entity, &Sim, &Player, &PlayerState), Without<Watcher>>()
            .iter(world)
            .filter(|(_, s, _, state)| s.joined && **state == PlayerState::Lobby)
            .map(|(e, s, p, _)| (s.join_index.unwrap_or(usize::MAX), p.client_id, e, s.private_slot))
            .collect();
        entrants.sort_unstable();
        let mut t = world.resource_mut::<series::Tournament>();
        // Public play compacts join-order holes; a private reservation never moves.
        t.roster = entrants
            .iter()
            .enumerate()
            .map(|(i, (_, _, e, slot))| (*e, esports::squad_assignment(slot.map_or(i, usize::from))))
            .collect();
    }
    let roster = world.resource::<series::Tournament>().roster.clone();
    let mut captains: [Option<u64>; esports::SQUAD_COUNT] = [None; esports::SQUAD_COUNT];
    for &(entity, a) in &roster {
        if let Some(p) = world.get::<Player>(entity) {
            let id = p.client_id;
            let c = &mut captains[a.squad as usize];
            *c = Some(c.map_or(id, |old| old.min(id)));
            world.entity_mut(entity).insert(Squad(a.squad));
        }
    }
    let squads: Vec<u8> = (0..16).filter(|&s| captains[s as usize].is_some()).collect();
    if squads.is_empty() {
        series::clear(world);
        super::reset_to_lobby(world);
        return;
    }
    // Between rounds reset_to_lobby also reset late joiners. They wait until a NEW series.
    for (entity, mut state) in world.query::<(Entity, &mut PlayerState)>().iter_mut(world) {
        if *state == PlayerState::Lobby && !roster.iter().any(|(e, _)| *e == entity) {
            *state = PlayerState::Spectating;
        }
    }
    let mut order = if let Some(table) = world.query::<&SeriesTable>().iter(world).next() {
        table.next_order()
    } else {
        series::start(world, &squads);
        seeded_first_match_draft_order(seed, &squads)
    };
    order.retain(|s| captains[*s as usize].is_some());
    let seconds = env_var("SOTD_DRAFT_SECONDS", 60u8).clamp(1, 60);
    let now = world.get_resource_or_init::<Time<Real>>().elapsed_secs_f64();
    let allowance = f64::from(seconds) / 4.;
    let final_arena = match world.query::<&SeriesTable>().single(world) {
        Ok(table) => series_arena(world.resource::<ServerCfg>().seed, table.played),
        Err(_) => esports::final_arena_for_seed(seed),
    };
    info!("draft {round} opened: final arena {final_arena}, order {order:?}, deadline {seconds}s");
    world.insert_resource(Clock {
        deadline: now + f64::from(seconds),
        turn_deadline: now + allowance,
        allowance,
    });
    world.spawn(DraftBoard {
        final_arena,
        order,
        captains,
        gates: [None; 16],
        round,
        total_seconds: seconds,
        turn_seconds: seconds.div_ceil(4),
    });
    set_match_phase(world, MatchPhase::Drafting);
}

fn assign(board: &mut DraftBoard, gate: u8, timeout: bool) -> GatePicked {
    let squad = board.current().expect("pending pick");
    board.gates[squad as usize] = Some(gate);
    info!(
        "draft pick: squad {} gate {} ({})",
        squad + 1,
        gate + 1,
        if timeout { "timeout" } else { "captain" }
    );
    GatePicked { squad, gate, timeout }
}

fn on_pick(
    event: On<FromClient<PickGate>>,
    mut board: Query<&mut DraftBoard>,
    clock: Option<ResMut<Clock>>,
    time: Res<Time<Real>>,
    t: Res<series::Tournament>,
    players: Query<(&Player, &Sim), Without<Watcher>>,
    mut commands: Commands,
) {
    let ClientId::Client(sender) = event.client_id else {
        return;
    };
    let (Ok(mut b), Some(mut clock)) = (board.single_mut(), clock) else {
        return;
    };
    let Some((p, _)) = t
        .roster
        .iter()
        .filter(|(_, a)| Some(a.squad) == b.current())
        .filter_map(|(e, _)| players.get(*e).ok())
        .find(|(_, s)| s.joined && s.client_entity == sender)
    else {
        return;
    };
    let now = time.elapsed_secs_f64();
    if now < clock.turn_deadline && b.accepts(p.client_id, event.message) {
        let message = assign(&mut b, event.message.gate, false);
        commands.server_trigger(ToClients {
            targets: SendTargets::All,
            message,
        });
        clock.turn_deadline = (now + clock.allowance).min(clock.deadline);
        b.turn_seconds = (clock.turn_deadline - now).ceil() as u8;
    }
}

impl Clock {
    fn advance(&mut self, now: f64, b: &mut DraftBoard, mut notify: impl FnMut(GatePicked)) {
        // Absolute real-time deadlines: a stalled frame neither lengthens a pick nor
        // buys the final squads extra time. Only a valid manual pick starts a new timer.
        while b.current().is_some() && now >= self.turn_deadline {
            let gate = b.lowest_free().expect("one gate per squad");
            notify(assign(b, gate, true));
            self.turn_deadline = (self.turn_deadline + self.allowance).min(self.deadline);
        }
        b.total_seconds = (self.deadline - now).max(0.).ceil() as u8;
        b.turn_seconds = (self.turn_deadline - now).max(0.).ceil() as u8;
    }
}

pub fn tick(world: &mut World) {
    let mut notifications = Vec::new();
    let now = world.resource::<Time<Real>>().elapsed_secs_f64();
    let mut query = world.query::<(Entity, &mut DraftBoard)>();
    let completed = world.resource_scope(|world, mut clock: Mut<Clock>| {
        let (e, mut b) = query.single_mut(world).expect("draft board");
        // Replicate seconds/picks, not a mutation every simulation tick.
        let before = (b.total_seconds, b.turn_seconds, b.current());
        clock.advance(now, b.bypass_change_detection(), |p| notifications.push(p));
        if before != (b.total_seconds, b.turn_seconds, b.current()) {
            b.set_changed();
        }
        b.current().is_none().then_some((e, b.final_arena))
    });
    for message in notifications {
        world.server_trigger(ToClients {
            targets: SendTargets::All,
            message,
        });
    }
    if let Some((board, final_arena)) = completed {
        if world
            .resource::<series::Tournament>()
            .roster
            .iter()
            .any(|(e, _)| world.get::<Player>(*e).is_some())
        {
            start_match(world, Some(final_arena));
        } else {
            series::clear(world);
            super::reset_to_lobby(world);
        }
        world.despawn(board);
        world.remove_resource::<Clock>();
    }
}

pub fn launches(world: &mut World) -> Vec<(Entity, esports::SquadAssignment, u8)> {
    let board = world.query::<&DraftBoard>().single(world).unwrap();
    world
        .resource::<series::Tournament>()
        .roster
        .iter()
        .filter(|(e, _)| world.get::<Player>(*e).is_some())
        .map(|&(e, a)| (e, a, board.gates[a.squad as usize].unwrap()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn later_draft_keeps_roster_holes_and_excludes_late_joiners() {
        let mut w = World::new();
        w.insert_resource(ServerCfg {
            port: 0,
            min_players: 2,
            lobby_countdown: 0.,
            zone_speed: 1.,
            relay_unlock_at: 0.,
            seed: 44,
            mode: GameMode::Esports,
            private: false,
        });
        w.init_resource::<MatchState>();
        w.init_resource::<Time<Real>>();
        w.init_resource::<series::Tournament>();
        let spawn = |w: &mut World, index, id| {
            let mut sim = Sim::pending(Entity::PLACEHOLDER);
            sim.joined = true;
            sim.join_index = Some(index);
            w.spawn((
                sim,
                PlayerState::Lobby,
                Player {
                    client_id: id,
                    is_bot: false,
                    name: String::new(),
                },
            ))
            .id()
        };
        let a = spawn(&mut w, 0, 30);
        let b = spawn(&mut w, 1, 20);
        let c = spawn(&mut w, 2, 10);
        let d = spawn(&mut w, 3, 11);
        begin(&mut w);
        let (board, draft) = w.query::<(Entity, &DraftBoard)>().single(&w).unwrap();
        assert_eq!(draft.captains[..2], [Some(10), Some(11)]);
        w.despawn(board);
        w.despawn(c);
        let late = spawn(&mut w, 4, 9);
        begin(&mut w);
        let mut draft = w.query::<&mut DraftBoard>().single_mut(&mut w).unwrap();
        assert_eq!(draft.captains[..2], [Some(20), Some(11)]);
        draft.gates[0] = Some(5);
        draft.gates[1] = Some(7);
        assert_eq!(
            launches(&mut w),
            [
                (a, esports::squad_assignment(0), 5),
                (b, esports::squad_assignment(1), 5),
                (d, esports::squad_assignment(3), 7)
            ]
        );
        assert_eq!(w.get::<PlayerState>(late), Some(&PlayerState::Spectating));
    }
    #[test]
    fn full_lobby_with_no_picks_finishes_at_sixty_not_240_seconds() {
        let mut b = DraftBoard {
            round: 1,
            final_arena: esports::FinalArena::Loop,
            order: (0..16).rev().collect(),
            gates: [None; 16],
            captains: [None; 16],
            turn_seconds: 15,
            total_seconds: 60,
        };
        let mut c = Clock {
            deadline: 60.,
            allowance: 15.,
            turn_deadline: 15.,
        };
        for now in [0., 14.999, 15., 41., 59.999, 60.] {
            c.advance(now, &mut b, |_| {});
            let picked = b.gates.iter().flatten().count();
            assert_eq!(picked, if now == 60. { 16 } else { (now / 15.) as usize });
        }
        for (gate, s) in b.order.iter().enumerate() {
            assert_eq!(b.gates[*s as usize], Some(gate as u8));
        }
    }
}
