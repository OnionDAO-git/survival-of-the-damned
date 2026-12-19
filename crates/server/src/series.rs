//! Series history stays on the server; only the compact cumulative table is replicated.
use super::*;
use sotd_shared::draft_series::{FINALS_MAX_GAMES, FINALS_MIN_GAMES, RoundResult, SeriesStanding, SeriesTable};

#[derive(Resource, Default)]
pub struct Tournament {
    pub roster: Vec<(Entity, esports::SquadAssignment)>,
    history: Vec<Vec<RoundResult>>,
    departed_objectives: [f32; esports::SQUAD_COUNT],
}

pub fn start(world: &mut World, squads: &[u8]) {
    let finals = env_var("SOTD_SERIES_FINALS", 0u8) == 1;
    start_with_rules(world, squads, env_var("SOTD_SERIES_LENGTH", 1u32), finals);
}

fn start_with_rules(world: &mut World, squads: &[u8], requested: u32, finals: bool) {
    let length = if finals {
        requested.clamp(FINALS_MIN_GAMES, FINALS_MAX_GAMES)
    } else {
        requested.max(1)
    };
    if length > 1 {
        world.spawn(SeriesTable {
            length,
            finals,
            played: 0,
            standings: squads
                .iter()
                .map(|&squad| SeriesStanding { squad, ..default() })
                .collect(),
            champion: None,
        });
    }
}

// An extractor/depositor can disconnect. Preserve their objective subtotal before the
// player despawns; team scores themselves already include disconnected attackers.
pub fn save_departed_objectives(
    event: On<Remove<PlayerScore>>,
    players: Query<(&Squad, &PlayerScore, &Sim)>,
    mut t: ResMut<Tournament>,
) {
    if let Ok((s, p, sim)) = players.get(event.entity)
        && sim.in_match
    {
        t.departed_objectives[s.0 as usize] += p.objective_points;
    }
}

pub fn finish(world: &mut World, winner: Option<String>, squad: Option<u8>) {
    let mut phase = MatchPhase::Ended {
        winner: winner.clone(),
        restart_in: END_RESTART_DELAY,
    };
    if let Ok(entity) = world.query_filtered::<Entity, With<SeriesTable>>().single(world) {
        let mut objectives = std::mem::take(&mut world.resource_mut::<Tournament>().departed_objectives);
        for (s, p, sim) in world.query::<(&Squad, &PlayerScore, &Sim)>().iter(world) {
            if sim.in_match {
                objectives[s.0 as usize] += p.objective_points;
            }
        }
        let rt = world.resource::<EsportsRuntime>();
        if let Some(s) = rt.beacon_claimed {
            objectives[s as usize] += esports::beacon_points();
        }
        let placements = rt.placements;
        let scores = world
            .query::<&EsportsInfo>()
            .single(world)
            .unwrap()
            .squad_scores
            .clone();
        let mut table = world.get_mut::<SeriesTable>(entity).unwrap();
        let lines: Vec<_> = table
            .standings
            .iter()
            .map(|r| {
                let i = r.squad as usize;
                let score = scores[i];
                let placement = placements[i];
                let objective_points = objectives[i];
                RoundResult {
                    squad: r.squad,
                    placement,
                    score,
                    objective_points,
                    elimination_credit: (score - esports::placement_points(placement) - objective_points).max(0.),
                }
            })
            .collect();
        table.finish(&lines, squad);
        info!(
            "series standings after match {}: {:?}; round results: {:?}",
            table.played, table.standings, lines
        );
        if let Some(champion) = table.champion {
            info!("series champion: squad-{:02}", champion + 1);
        } else {
            phase = MatchPhase::Intermission {
                winner,
                restart_in: 16.,
            };
        }
        world.resource_mut::<Tournament>().history.push(lines);
    }
    set_match_phase(world, phase);
}

pub fn intermission(world: &mut World, winner: Option<String>, restart_in: f32) {
    if restart_in > TICK_DT {
        set_match_phase(
            world,
            MatchPhase::Intermission {
                winner,
                restart_in: restart_in - TICK_DT,
            },
        );
    } else {
        reset_to_lobby(world);
        // Do not carry objective points from players leaving during the intermission.
        world.resource_mut::<Tournament>().departed_objectives.fill(0.);
        draft::begin(world);
    }
}

pub fn clear(world: &mut World) {
    if let Ok(e) = world.query_filtered::<Entity, With<SeriesTable>>().single(world) {
        world.despawn(e);
    }
    *world.resource_mut::<Tournament>() = Tournament::default();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finals_caps_do_not_change_ordinary_series_lengths() {
        for (request, finals, expected) in [
            (1, false, None),
            (2, false, Some(2)),
            (12, false, Some(12)),
            (1, true, Some(6)),
            (5, true, Some(6)),
            (8, true, Some(8)),
            (11, true, Some(10)),
        ] {
            let mut w = World::new();
            start_with_rules(&mut w, &[0], request, finals);
            let table = w.query::<&SeriesTable>().single(&w).ok();
            assert_eq!(table.map(|t| (t.length, t.finals)), expected.map(|n| (n, finals)));
        }
    }

    #[test]
    fn declared_arena_launches_and_schedule_restarts_with_new_series() {
        use sotd_shared::draft_series::{DraftBoard, series_arena};
        let seed = 42;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin, RepliconPlugins, ProtocolPlugin));
        app.finish();
        app.cleanup();
        let w = app.world_mut();
        w.insert_resource(ServerCfg {
            port: 0,
            min_players: 1,
            lobby_countdown: 0.,
            zone_speed: 1.,
            relay_unlock_at: 0.,
            seed,
            mode: GameMode::Esports,
            private: false,
        });
        w.init_resource::<Tournament>();
        w.init_resource::<MatchState>();
        w.init_resource::<EsportsRuntime>();
        w.init_resource::<DamageLedger>();
        w.init_resource::<SimClock>();
        w.insert_resource(WorldMap::generate(seed));
        w.insert_resource(ServerRng(SplitMix64::new(seed)));
        let mut sim = Sim::pending(Entity::PLACEHOLDER);
        sim.joined = true;
        sim.join_index = Some(0);
        w.spawn((
            sim,
            Player { client_id: 1, is_bot: false, name: "entrant".into() },
            PlayerState::Lobby,
            Health(MAX_HP),
            Loadout::default(),
            NetTransform::default(),
        ));
        for series_idx in 0..2 {
            start_with_rules(w, &[0], 2, false);
            for played in 0..2 {
                draft::begin(w);
                let mut board = w.query::<&mut DraftBoard>().single_mut(w).unwrap();
                assert_eq!(board.current(), Some(0)); // Declaration is present before the pick.
                assert_eq!(board.round, u64::from(series_idx * 2 + played + 1));
                let declared = board.final_arena;
                assert_eq!(declared, series_arena(seed, played));
                board.gates[0] = Some(0);
                draft::tick(w);
                let info = w.query::<&EsportsInfo>().single(w).unwrap();
                assert_eq!(info.final_arena_name, declared.display_name());
                assert_eq!(w.resource::<EsportsRuntime>().final_arena, Some(declared));
                finish(w, None, None);
                if played == 0 {
                    reset_to_lobby(w);
                } else {
                    ended_tick(w, None, 0.);
                }
            }
        }
    }

    #[test]
    fn disconnected_depositor_and_team_beacon_are_objectives_not_eliminations() {
        let mut world = World::new();
        world.init_resource::<Tournament>();
        world.add_observer(save_departed_objectives);
        let mut sim = Sim::pending(Entity::PLACEHOLDER);
        sim.in_match = true;
        let leaver = world
            .spawn((
                sim,
                Squad(0),
                PlayerScore {
                    objective_points: 4.,
                    ..default()
                },
            ))
            .id();
        world.despawn(leaver);
        assert_eq!(world.resource::<Tournament>().departed_objectives[0], 4.);
        let mut rt = EsportsRuntime::default();
        rt.placements[0] = 1;
        rt.beacon_claimed = Some(0);
        world.insert_resource(rt);
        world.spawn(EsportsInfo {
            final_arena: 0,
            final_arena_name: String::new(),
            final_center: Vec2::ZERO,
            match_time: 0.,
            relays_unlocked: true,
            beacon_active: true,
            beacon_pos: Vec3::ZERO,
            beacon_progress: 0.,
            beacon_progress_squad: None,
            beacon_claimed_by: Some(0),
            squad_scores: vec![19.25],
            squad_alive: vec![1],
            squad_placements: vec![1],
        });
        world.spawn(SeriesTable {
            length: 2,
            finals: false,
            played: 0,
            standings: vec![default()],
            champion: None,
        });
        finish(&mut world, Some("squad-01".into()), Some(0));
        let line = world.resource::<Tournament>().history[0][0];
        assert_eq!(
            (line.objective_points, line.elimination_credit, line.score),
            (6., 1.25, 19.25)
        );
    }
}
