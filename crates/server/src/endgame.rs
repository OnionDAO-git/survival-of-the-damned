//! Competitive match clock, adjudication, and optional server-produced JSON Lines audit.
use super::*;
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    fs::File,
    io::{self, BufWriter, Write},
    path::Path,
};

const REGULATION: f64 = 740.;
const CAP: f64 = 800.;
pub(super) const BEACON_RADIUS: f32 = 8.;

#[derive(Resource)]
pub(super) struct Endgame {
    ticks: u64,
    speed: f64,
    overtime: bool,
    log: Option<BufWriter<File>>,
}

impl Endgame {
    pub(super) fn seconds(&self) -> f64 {
        (self.ticks as f64 * self.speed / TICK_HZ).min(CAP)
    }

    pub(super) fn event(&mut self, make_event: impl FnOnce() -> Value) {
        if self.log.is_none() {
            return;
        }
        let line = json!({"tick": self.ticks, "seconds": self.seconds(), "event": make_event()});
        let writer = self.log.as_mut().unwrap();
        if let Err(e) = writeln!(writer, "{line}").and_then(|()| writer.flush()) {
            error!("match audit write failed; record incomplete: {e}");
            self.log = None;
        }
    }
}

fn open_log(dir: &Path, seed: u64, num: u64) -> io::Result<BufWriter<File>> {
    std::fs::create_dir_all(dir)?;
    // Exclusive create: same-seed matches and worker restarts must never truncate a record.
    for attempt in 0.. {
        let path = dir.join(format!(
            "match-{seed:016x}-{num}-{}-{attempt}.jsonl",
            std::process::id()
        ));
        match File::create_new(&path) {
            Ok(f) => {
                info!("writing match audit to {}", path.display());
                return Ok(BufWriter::new(f));
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    unreachable!()
}

pub(super) fn begin(world: &mut World, map_seed: u64, match_seed: u64, num: u64, arena: esports::FinalArena) {
    let speed = f64::from(world.resource::<ServerCfg>().zone_speed);
    let dir = std::env::var_os("SOTD_MATCH_AUDIT_DIR");
    world.insert_resource(start_record(
        dir.as_deref().map(Path::new),
        map_seed,
        match_seed,
        num,
        arena,
        speed,
    ));
}

fn start_record(
    dir: Option<&Path>,
    map_seed: u64,
    match_seed: u64,
    num: u64,
    arena: esports::FinalArena,
    speed: f64,
) -> Endgame {
    let log = dir.and_then(|dir| {
        open_log(dir, match_seed, num)
            .map_err(|e| error!("could not open match audit: {e}"))
            .ok()
    });
    let mut state = Endgame {
        ticks: 0,
        speed,
        overtime: false,
        log,
    };
    state.event(|| json!({
        "type": "start", "schema_version": 1, "server_version": env!("CARGO_PKG_VERSION"),
        "protocol_id": PROTOCOL_ID, "map_seed": map_seed.to_string(), "match_seed": match_seed.to_string(), "match_number": num,
        "arena": arena, "tick_hz": TICK_HZ, "zone_speed": speed
    }));
    state
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scaled_phase_clock_and_hard_cap_boundaries() {
        assert_eq!(
            esports::ESPORTS_ZONE_PHASES
                .iter()
                .map(|p| f64::from(p.wait + p.shrink))
                .sum::<f64>(),
            REGULATION
        );
        for speed in [1., 5.] {
            let mut clock = Endgame {
                ticks: (REGULATION * TICK_HZ / speed) as u64 - 1,
                speed,
                overtime: false,
                log: None,
            };
            assert_eq!(decision(2, clock.seconds(), false), Decision::Play);
            clock.ticks += 1;
            assert_eq!(decision(2, clock.seconds(), false), Decision::End("uncontested"));
            assert_eq!(decision(2, clock.seconds(), true), Decision::Overtime);
            clock.ticks += ((CAP - REGULATION) * TICK_HZ / speed) as u64 - 1;
            assert_eq!(decision(2, clock.seconds(), true), Decision::Overtime);
            assert_eq!(decision(2, clock.seconds(), false), Decision::End("uncontested"));
            clock.ticks += 1;
            assert_eq!(decision(2, clock.seconds(), true), Decision::End("hard_cap"));
            assert_eq!(decision(1, clock.seconds(), true), Decision::End("last_squad"));
            clock.ticks += 1;
            assert_eq!(clock.seconds(), CAP);
        }
    }

    #[test]
    fn final_contraction_finishes_on_the_published_tick() {
        for speed in [0.1, 1., 5., 7.] {
            let mut zone = ZoneState::new_esports(1, Vec2::ZERO);
            let mut tick = 0;
            loop {
                tick += 1;
                let seconds = tick as f64 * speed / TICK_HZ;
                zone.tick(zone_step(zone.info(), seconds));
                assert_eq!(zone.finished(), seconds >= REGULATION, "speed {speed}, tick {tick}");
                if zone.finished() {
                    assert_eq!(zone.radius, 0.);
                    break;
                }
            }
        }
    }

    fn fixture() -> (World, Entity, Entity) {
        let mut w = World::new();
        let mut rt = EsportsRuntime::default();
        rt.beacon_announced = true;
        rt.participating[..2].fill(true);
        rt.alive[..2].fill(1);
        w.insert_resource(rt);
        w.insert_resource(Endgame {
            ticks: (REGULATION * TICK_HZ) as u64,
            speed: 1.,
            overtime: false,
            log: None,
        });
        w.spawn(EsportsInfo {
            final_arena: 0,
            final_arena_name: "Loop".into(),
            final_center: Vec2::ZERO,
            match_time: 0.,
            relays_unlocked: true,
            beacon_active: true,
            beacon_pos: Vec3::ZERO,
            beacon_progress: 0.,
            beacon_progress_squad: None,
            beacon_claimed_by: None,
            squad_scores: vec![0.; esports::SQUAD_COUNT],
            squad_alive: vec![0; esports::SQUAD_COUNT],
            squad_placements: vec![0; esports::SQUAD_COUNT],
        });
        let mut player = |squad: u8| {
            let mut sim = Sim::pending(Entity::PLACEHOLDER);
            sim.in_match = true;
            w.spawn((
                sim,
                Player {
                    client_id: u64::from(squad),
                    name: String::new(),
                    is_bot: false,
                },
                NetTransform::default(),
                Squad(squad),
                PlayerState::Alive,
                Health(90.),
                Shield(f32::from(squad)),
            ))
            .id()
        };
        let a = player(0);
        let b = player(1);
        (w, a, b)
    }

    #[test]
    fn overtime_requires_active_opposition_and_publishes_frozen_placements() {
        let (mut w, a, _) = fixture();
        assert_eq!(resolve(&mut w), None);
        assert!(w.resource::<Endgame>().overtime);
        w.get_mut::<NetTransform>(a).unwrap().pos.x = BEACON_RADIUS + 1.;
        assert_eq!(resolve(&mut w), Some(Some(1)));
        let info = w.query::<&EsportsInfo>().single(&w).unwrap();
        assert_eq!(&info.squad_placements[..2], &[2, 1]);
        assert_eq!(
            &info.squad_scores[..2],
            &[esports::placement_points(2), esports::placement_points(1)]
        );
    }

    #[test]
    fn claimed_beacon_is_not_a_contest_but_opposed_deposit_is() {
        let (mut w, a, b) = fixture();
        w.resource_mut::<EsportsRuntime>().beacon_claimed = Some(1);
        assert_eq!(contest(&mut w), None);
        w.spawn(RelayPort { id: 0, pos: Vec3::ZERO });
        w.resource_mut::<EsportsRuntime>()
            .channels
            .push(esports_mode::RelayChannel {
                player: a,
                squad: 0,
                relay: 0,
                kind: ChannelKind::Deposit,
                progress: 1.,
                total: 4.,
                last_damage_at: -1000.,
            });
        assert_eq!(
            contest(&mut w),
            Some(Contest::Relay {
                core: 0,
                squads: [0, 1]
            })
        );
        *w.get_mut::<PlayerState>(b).unwrap() = PlayerState::Dead;
        assert_eq!(contest(&mut w), None);
    }

    #[test]
    fn elimination_on_cap_tick_preserves_last_squad_and_existing_award() {
        let (mut w, _, stronger) = fixture();
        w.insert_resource(ServerCfg {
            port: 5001,
            min_players: 2,
            lobby_countdown: 0.,
            zone_speed: 1.,
            relay_unlock_at: 0.,
            seed: 1,
            mode: GameMode::Esports,
            private: false,
        });
        w.resource_mut::<Endgame>().ticks = (CAP * TICK_HZ) as u64;
        *w.get_mut::<PlayerState>(stronger).unwrap() = PlayerState::Dead;
        refresh_squad_lifecycle(&mut w);
        assert_eq!(resolve(&mut w), Some(Some(0)));
        let info = w.query::<&EsportsInfo>().single(&w).unwrap();
        assert_eq!(&info.squad_placements[..2], &[1, 2]);
        assert_eq!(
            &info.squad_scores[..2],
            &[esports::placement_points(1), esports::placement_points(2)]
        );
    }

    #[test]
    fn all_fallback_keys_precede_stable_index() {
        let row = |squad, alive, hp_shield, points| Standing {
            squad,
            alive,
            hp_shield,
            points,
        };
        let mut rows = [
            row(3, 2, 50., 0.),
            row(1, 1, 50., 4.),
            row(0, 1, 40., 10.),
            row(2, 1, 50., 4.),
            row(4, 1, 50., 5.),
        ];
        rank(&mut rows);
        assert_eq!(rows.map(|r| r.squad), [3, 4, 1, 2, 0]);
    }

    #[test]
    fn record_keeps_authoritative_event_order_and_result() {
        let dir = std::env::temp_dir().join(format!("sotd-endgame-test-{}", std::process::id()));
        let (mut w, _, _) = fixture();
        w.insert_resource(start_record(Some(&dir), u64::MAX, 7, 1, esports::FinalArena::Loop, 1.));
        record_roster(&mut w);
        w.resource_mut::<Endgame>().ticks = (CAP * TICK_HZ) as u64;
        let winner = resolve(&mut w).unwrap();
        finish(&mut w, winner);
        let path = dir.read_dir().unwrap().next().unwrap().unwrap().path();
        let text = std::fs::read_to_string(path).unwrap();
        let lines: Vec<Value> = text.lines().map(|line| serde_json::from_str(line).unwrap()).collect();
        assert_eq!(lines[0]["event"]["map_seed"], u64::MAX.to_string());
        assert_eq!(lines[0]["event"]["match_seed"], "7");
        assert_eq!(lines[0]["event"]["server_version"], env!("CARGO_PKG_VERSION"));
        assert_eq!(lines[1]["event"]["type"], "roster");
        assert_eq!(lines[2]["event"]["reason"], "hard_cap");
        let last = lines.last().unwrap();
        assert_eq!(last["seconds"], CAP);
        assert_eq!(last["event"]["type"], "result");
        assert_eq!(last["event"]["winner"], 1);
        assert_eq!(last["event"]["placements"][0], 2);
        assert_eq!(last["event"]["scores"][1], esports::placement_points(1));
        std::fs::remove_dir_all(dir).unwrap();
    }
}

pub(super) fn event(world: &mut World, make_event: impl FnOnce() -> Value) {
    if let Some(mut state) = world.get_resource_mut::<Endgame>() {
        state.event(make_event);
    }
}

pub(super) fn record_roster(world: &mut World) {
    if !world.get_resource::<Endgame>().is_some_and(|s| s.log.is_some()) {
        return;
    }
    let mut roster: Vec<_> = world
        .query::<(&Sim, &Player, &Squad)>()
        .iter(world)
        .filter(|(sim, _, _)| sim.in_match)
        .map(|(_, p, s)| {
            (
                p.client_id,
                json!({"id":p.client_id.to_string(), "name":p.name, "squad":s.0, "bot":p.is_bot}),
            )
        })
        .collect();
    roster.sort_by_key(|row| row.0);
    event(
        world,
        || json!({"type":"roster", "players":roster.into_iter().map(|(_,p)| p).collect::<Vec<_>>() }),
    );
}

pub(super) fn tick(world: &mut World) {
    if let Some(mut state) = world.get_resource_mut::<Endgame>() {
        state.ticks += 1;
    }
}

pub(super) fn zone_step(zone: ZoneInfo, target_seconds: f64) -> f32 {
    // Stage timers store f32 remainders. Step from the actual stage time to the
    // absolute clock rather than accumulating thousands of rounding errors.
    let phases = esports::ESPORTS_ZONE_PHASES;
    let idx = zone.phase as usize;
    let Some(stage) = phases.get(idx) else { return 0. };
    let prior: f64 = phases[..idx].iter().map(|p| f64::from(p.wait + p.shrink)).sum();
    let stage_end = prior + f64::from(stage.wait) + if zone.shrinking { f64::from(stage.shrink) } else { 0. };
    let actual_seconds = stage_end - f64::from(zone.timer);
    (target_seconds.min(REGULATION) - actual_seconds).max(0.) as f32
}

#[derive(Serialize, Debug, PartialEq)]
enum Contest {
    Beacon { squads: [u8; 2] },
    Relay { core: u8, squads: [u8; 2] },
}

/// Return an opposing pair so an overtime ruling includes witnesses in the audit.
fn opposed(players: &[PlayerSnap], point: Vec3, radius: f32, owner: Option<u8>) -> Option<[u8; 2]> {
    let mut first = owner;
    for p in players {
        if p.in_match
            && p.state == PlayerState::Alive
            && p.pos.distance(point) <= radius
            && let Some(squad) = p.squad
        {
            if let Some(other) = first
                && other != squad
            {
                return Some([other, squad]);
            }
            first = Some(squad);
        }
    }
    None
}

fn contest(world: &mut World) -> Option<Contest> {
    let players = player_snapshots(world);
    let rt = world.resource::<EsportsRuntime>();
    if rt.beacon_announced
        && rt.beacon_claimed.is_none()
        && let Some(squads) = opposed(
            &players,
            Vec3::new(rt.final_center.x, 0., rt.final_center.y),
            BEACON_RADIUS,
            None,
        )
    {
        return Some(Contest::Beacon { squads });
    }
    // Only surviving validated channels are in this list (objective simulation already ran).
    let channels = rt.channels.clone();
    let range = PICKUP_RANGE + 0.7;
    for ch in channels {
        let Some(actor) = players.iter().find(|p| {
            p.entity == ch.player
                && p.in_match
                && p.state == PlayerState::Alive
                && p.last_damage_at <= ch.last_damage_at
        }) else {
            continue;
        };
        // PvE may have interrupted a previously valid handoff after channel simulation.
        if let ChannelKind::Handoff { donor, donor_damage_at } = ch.kind
            && !players
                .iter()
                .any(|p| p.entity == donor && p.state == PlayerState::Alive && p.last_damage_at <= donor_damage_at)
        {
            continue;
        }
        let contested = if matches!(ch.kind, ChannelKind::Deposit) {
            world
                .query::<&RelayPort>()
                .iter(world)
                .filter(|p| actor.pos.distance(p.pos) <= range)
                .find_map(|p| opposed(&players, p.pos, range, Some(ch.squad)))
        } else {
            world
                .query::<&RelayCore>()
                .iter(world)
                .find(|c| c.id == ch.relay)
                .and_then(|c| {
                    opposed(
                        &players,
                        if c.state == RelayCoreState::Vault {
                            c.home_pos
                        } else {
                            c.pos
                        },
                        range,
                        Some(ch.squad),
                    )
                })
        };
        if let Some(squads) = contested {
            return Some(Contest::Relay { core: ch.relay, squads });
        }
    }
    None
}

#[derive(Debug, PartialEq)]
enum Decision {
    Play,
    Overtime,
    End(&'static str),
}

fn decision(alive: usize, seconds: f64, contested: bool) -> Decision {
    if alive <= 1 {
        Decision::End(if alive == 1 { "last_squad" } else { "no_survivors" })
    } else if seconds < REGULATION {
        Decision::Play
    } else if seconds >= CAP {
        Decision::End("hard_cap")
    } else if contested {
        Decision::Overtime
    } else {
        Decision::End("uncontested")
    }
}

#[derive(Serialize)]
struct Standing {
    squad: u8,
    alive: u8,
    hp_shield: f64,
    points: f32,
}

fn rank(rows: &mut [Standing]) {
    rows.sort_by(|a, b| {
        b.alive
            .cmp(&a.alive)
            .then_with(|| b.hp_shield.total_cmp(&a.hp_shield))
            .then_with(|| b.points.total_cmp(&a.points))
            .then(a.squad.cmp(&b.squad))
    });
}

/// Called after same-tick damage, objective awards and eliminated-squad placements.
/// Returns a winner (or no survivors) only when the round has actually ended.
pub(super) fn resolve(world: &mut World) -> Option<Option<u8>> {
    let rt = world.resource::<EsportsRuntime>();
    let counts = rt.alive;
    let survivors: Vec<_> = (0..counts.len())
        .filter(|&i| rt.participating[i] && counts[i] > 0)
        .collect();
    let seconds = world.resource::<Endgame>().seconds();
    let objective = if survivors.len() > 1 && (REGULATION..CAP).contains(&seconds) {
        contest(world)
    } else {
        None
    };
    let reason = match decision(survivors.len(), seconds, objective.is_some()) {
        Decision::Play => return None,
        Decision::Overtime => {
            let mut state = world.resource_mut::<Endgame>();
            if !state.overtime {
                info!("match entered overtime at {seconds:.2}s: {objective:?}");
                state.event(|| json!({"type": "overtime", "contested": objective}));
                state.overtime = true;
            }
            return None;
        }
        Decision::End(reason) => reason,
    };
    let mut vitality = [0.; esports::SQUAD_COUNT];
    for (sim, state, sq, hp, shield) in world
        .query::<(&Sim, &PlayerState, &Squad, &Health, &Shield)>()
        .iter(world)
    {
        if sim.in_match && matches!(state, PlayerState::Alive | PlayerState::Dropping) {
            vitality[sq.0 as usize] += f64::from(hp.0.max(0.)) + f64::from(shield.0.max(0.));
        }
    }
    let scores = &world
        .query::<&EsportsInfo>()
        .single(world)
        .expect("esports scoreboard")
        .squad_scores;
    let mut rows: Vec<_> = survivors
        .into_iter()
        .map(|i| Standing {
            squad: i as u8,
            alive: counts[i],
            hp_shield: vitality[i],
            points: scores[i],
        })
        .collect();
    rank(&mut rows);
    info!("match ruling at {seconds:.2}s: {reason}");
    event(
        world,
        || json!({"type":"decision", "reason":reason, "ranked_survivors":rows}),
    );
    for (index, row) in rows.iter().enumerate() {
        let place = index as u8 + 1;
        let squad = row.squad;
        {
            let mut rt = world.resource_mut::<EsportsRuntime>();
            if rt.placement_awarded[squad as usize] {
                continue;
            }
            rt.placement_awarded[squad as usize] = true;
            rt.placements[squad as usize] = place;
        }
        add_squad_points(world, squad, esports::placement_points(place));
        send_squad_result(world, squad, place);
    }
    let placements = world.resource::<EsportsRuntime>().placements;
    for mut info in world.query::<&mut EsportsInfo>().iter_mut(world) {
        info.squad_placements = placements.to_vec();
    }
    Some(rows.first().map(|r| r.squad))
}

pub(super) fn finish(world: &mut World, winner: Option<u8>) {
    let Some(mut state) = world.remove_resource::<Endgame>() else {
        return;
    };
    state.event(|| {
        let mut players: Vec<_> = world
            .query::<(&Sim, &Player, &PlayerScore, &Kills)>()
            .iter(world)
            .filter(|(sim, _, _, _)| sim.in_match)
            .map(|(_, p, score, kills)| {
                (
                    p.client_id,
                    json!({"id":p.client_id.to_string(), "score":score, "kills":kills.0}),
                )
            })
            .collect();
        players.sort_by_key(|row| row.0);
        let info = world.query::<&EsportsInfo>().single(world).expect("esports scoreboard");
        json!({"type": "result", "winner": winner, "placements": info.squad_placements, "scores": info.squad_scores,
            "connected_players":players.into_iter().map(|(_,p)| p).collect::<Vec<_>>()})
    });
}
