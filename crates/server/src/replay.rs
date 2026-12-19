//! Optional, server-local frame recorder. Nothing in this module is replicated or
//! consulted by match logic. A missing `end` record means the file is incomplete.
use super::*;
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{File, OpenOptions},
    io::{self, BufWriter, Write},
    path::Path,
};

const FRAME_TICKS: u64 = 15;
type Pair = (u8, u8);

fn pair(a: u8, b: u8) -> Pair {
    (a.min(b), a.max(b))
}

#[derive(Default)]
struct Review {
    // First observed tick, not number of samples: exactly 60 seconds isn't >60.
    near_since: BTreeMap<Pair, u64>,
    kills: BTreeMap<Pair, [u16; 2]>,
}

impl Review {
    fn sample(&mut self, tick: u64, near: &BTreeSet<Pair>) -> Vec<Pair> {
        self.near_since.retain(|p, _| near.contains(p));
        near.iter()
            .copied()
            .filter(|p| {
                let first = *self.near_since.entry(*p).or_insert(tick);
                tick - first == (60. * TICK_HZ) as u64 + 1
            })
            .collect()
    }

    fn kill(&mut self, attacker: u8, victim: u8) -> Option<[u16; 2]> {
        if attacker == victim {
            return None;
        }
        let counts = self.kills.entry(pair(attacker, victim)).or_default();
        let direction = usize::from(attacker > victim);
        counts[direction] = counts[direction].saturating_add(1);
        counts.iter().all(|&n| n > 0).then_some(*counts)
    }
}

#[derive(Resource)]
pub(super) struct Replay {
    tick: u64,
    out: Option<BufWriter<File>>,
    review: Review,
}

impl Replay {
    pub(super) fn disconnect(&mut self, id: u64, state: PlayerState) {
        self.row(
            "event",
            json!({"type":"disconnect","id":id.to_string(),"state":state}),
            false,
        );
    }

    fn row(&mut self, kind: &str, data: impl Serialize, flush: bool) {
        let Some(out) = self.out.as_mut() else { return };
        #[derive(Serialize)]
        struct Row<'a, T> {
            tick: u64,
            kind: &'a str,
            data: T,
        }
        let result = serde_json::to_writer(
            &mut *out,
            &Row {
                tick: self.tick,
                kind,
                data,
            },
        )
        .map_err(io::Error::other)
        .and_then(|()| out.write_all(b"\n"))
        .and_then(|()| if flush { out.flush() } else { Ok(()) });
        if let Err(e) = result {
            error!("replay incomplete; stopping recording: {e}");
            self.out = None;
        }
    }

    pub(super) fn action(
        &mut self,
        sim: &Sim,
        id: u64,
        name: &'static str,
        detail: impl Serialize,
    ) {
        if sim.in_match {
            self.row(
                "action",
                json!({"id":id.to_string(),"action":name,"detail":detail}),
                false,
            );
        }
    }
}

fn open(dir: &Path, seed: u64, num: u64) -> io::Result<File> {
    let mut dirs = std::fs::DirBuilder::new();
    dirs.recursive(true);
    let mut opts = OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
        dirs.mode(0o700);
        opts.mode(0o600);
    }
    dirs.create(dir)?;
    for attempt in 0.. {
        let path = dir.join(format!(
            "review-{seed:016x}-{num}-{}-{attempt}.jsonl",
            std::process::id()
        ));
        match opts.open(&path) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            result => return result,
        }
    }
    unreachable!()
}

// Called only on the esports round-start path.
pub(super) fn begin(world: &mut World, map: u64, seed: u64, num: u64, arena: esports::FinalArena) {
    let Some(dir) = std::env::var_os("SOTD_MATCH_REPLAY_DIR").filter(|s| !s.is_empty()) else {
        return;
    };
    if !world.resource::<ServerCfg>().mode.esports() {
        return;
    }
    let file = match open(Path::new(&dir), seed, num) {
        Ok(f) => f,
        Err(e) => {
            error!("could not open private match replay: {e}");
            return;
        }
    };
    start_file(world, file, map, seed, num, arena);
}

fn start_file(
    world: &mut World,
    file: File,
    map: u64,
    seed: u64,
    num: u64,
    arena: esports::FinalArena,
) {
    let cfg = world.resource::<ServerCfg>();
    let landmarks: Vec<_> = world
        .resource::<WorldMap>()
        .landmarks
        .iter()
        .map(|p| json!({"label":p.name,"pos":p.pos}))
        .collect();
    let mut replay = Replay {
        tick: 0,
        out: Some(BufWriter::new(file)),
        review: Review::default(),
    };
    replay.row("header", json!({
        "format":"sotd-review","version":1,"server_version":env!("CARGO_PKG_VERSION"),
        "protocol":PROTOCOL_ID.to_string(),"mode":"esports","map_seed":map.to_string(),
        "match_seed":seed.to_string(),"match_number":num,"arena":arena,"map_half":MAP_HALF,"landmarks":landmarks,
        "min_players":cfg.min_players,"lobby_countdown":cfg.lobby_countdown,"zone_speed":cfg.zone_speed,
        "relay_unlock_at":cfg.relay_unlock_at,"tick_hz":TICK_HZ,"frame_ticks":FRAME_TICKS
    }), true);
    world.insert_resource(replay);
}

pub(super) fn advance(world: &mut World) {
    if let Some(mut r) = world.get_resource_mut::<Replay>() {
        r.tick += 1;
    }
}

pub(super) fn moves(world: &mut World, mut rows: Vec<(u64, PlayerInput)>) {
    if !rows.is_empty()
        && let Some(mut r) = world.get_resource_mut::<Replay>()
    {
        rows.sort_unstable_by_key(|(id, _)| *id);
        r.row(
            "moves",
            rows.into_iter()
                .map(|(id, input)| (id.to_string(), input))
                .collect::<Vec<_>>(),
            false,
        );
    }
}

pub(super) fn event(world: &mut World, build: impl FnOnce() -> Value) {
    if let Some(mut r) = world.get_resource_mut::<Replay>() {
        r.row("event", build(), false);
    }
}

pub(super) fn fire(
    world: &mut World,
    id: u64,
    weapon: WeaponKind,
    ordinal: u32,
    origin: Vec3,
    dir: Vec3,
) {
    event(world, || {
        json!({"type":"fire","id":id.to_string(),"weapon":weapon,
        "ordinal":ordinal,"origin":origin,"dir":dir})
    });
}

pub(super) fn damage(
    world: &mut World,
    attacker: u64,
    squad: Option<u8>,
    target: Entity,
    amount: f32,
) {
    if !world.contains_resource::<Replay>() {
        return;
    }
    let victim = world.get::<Player>(target).map(|p| p.client_id.to_string());
    let other = world.get::<Squad>(target).map(|s| s.0);
    let mut r = world.resource_mut::<Replay>();
    if let (Some(a), Some(b)) = (squad, other)
        && a != b
    {
        r.review.near_since.remove(&pair(a, b));
    }
    r.row(
        "event",
        json!({"type":"damage","attacker":attacker.to_string(),"victim":victim,"amount":amount}),
        false,
    );
}

pub(super) fn predator_hit(world: &mut World, target: Entity, amount: f32) {
    if !world.contains_resource::<Replay>() {
        return;
    }
    let victim = world.get::<Player>(target).map(|p| p.client_id.to_string());
    event(
        world,
        || json!({"type":"predator_hit","victim":victim,"amount":amount}),
    );
}

pub(super) fn death(
    world: &mut World,
    victim: Option<u64>,
    squad: Option<u8>,
    cause: KillCause,
    killer: Option<(Entity, u64)>,
) {
    if !world.contains_resource::<Replay>() {
        return;
    }
    let attacker = killer.and_then(|(e, _)| world.get::<Squad>(e).map(|s| s.0));
    let mut r = world.resource_mut::<Replay>();
    r.row("event", json!({"type":"death","victim":victim.map(|id|id.to_string()),"cause":cause,
        "killer":killer.map(|(_,id)|id.to_string()),"victim_squad":squad,"attacker_squad":attacker}), false);
    if let (Some(a), Some(b)) = (attacker, squad)
        && let Some(counts) = r.review.kill(a, b)
    {
        r.row(
            "flag",
            json!({"type":"mutual_kills","squads":pair(a,b),"directional_counts":counts}),
            false,
        );
    }
}

fn frame(world: &mut World, r: &mut Replay) {
    let mut players = Vec::new();
    for (sim, p, sq, net, state, hp, shield, score) in world
        .query::<(
            &Sim,
            &Player,
            &Squad,
            &NetTransform,
            &PlayerState,
            &Health,
            &Shield,
            &PlayerScore,
        )>()
        .iter(world)
    {
        if sim.in_match {
            players.push((
                p.client_id,
                json!({"id":p.client_id.to_string(),"squad":sq.0,"pos":net.pos,
                "state":state,"hp":hp.0,"shield":shield.0,"score":score}),
            ));
        }
    }
    players.sort_unstable_by_key(|(id, _)| *id);
    let mut cores: Vec<_> = world.query::<&RelayCore>().iter(world).copied().collect();
    cores.sort_by_key(|c| c.id);
    let cores: Vec<_> = cores.iter().map(|c|json!({"id":c.id,"pos":c.pos,"state":c.state,
        "carrier":c.carrier_client_id.map(|id|id.to_string()),"channel":c.channel,"channel_total":c.channel_total,"channel_squad":c.channel_squad})).collect();
    let mut ports: Vec<_> = world.query::<&RelayPort>().iter(world).copied().collect();
    ports.sort_by_key(|p| p.id);
    let zone = world.query::<&ZoneInfo>().iter(world).next().copied();
    let board = world.query::<&EsportsInfo>().iter(world).next();
    r.row(
        "frame",
        json!({"players":players.into_iter().map(|(_,p)|p).collect::<Vec<_>>(),
        "zone":zone,"board":board,"cores":cores,"ports":ports}),
        true,
    );
}

// Last system of FixedUpdate, after movement, damage and lifecycle/score updates.
pub(super) fn capture(world: &mut World) {
    if !world.contains_resource::<Replay>() {
        return;
    }
    world.resource_scope(|world, mut r: Mut<Replay>| {
        let players: Vec<_> = world
            .query::<(&NetTransform, &Squad, &Sim, &PlayerState)>()
            .iter(world)
            .filter(|(_, _, sim, state)| {
                sim.in_match && matches!(**state, PlayerState::Alive | PlayerState::Dropping)
            })
            .map(|(net, s, _, _)| (s.0, net.pos))
            .collect();
        let mut near = BTreeSet::new();
        for (i, (a, p)) in players.iter().enumerate() {
            for (b, q) in &players[i + 1..] {
                if a != b && p.distance_squared(*q) <= 30. * 30. {
                    near.insert(pair(*a, *b));
                }
            }
        }
        let tick = r.tick;
        for squads in r.review.sample(tick, &near) {
            r.row(
                "flag",
                json!({"type":"proximity","squads":squads,"duration_ticks":(60.*TICK_HZ) as u64+1}),
                false,
            );
        }
        if tick % FRAME_TICKS == 0 {
            frame(world, &mut r);
        }
    });
    if world.resource::<Replay>().out.is_none() {
        world.remove_resource::<Replay>();
    }
}

pub(super) fn finish(world: &mut World, winner: Option<u8>) {
    // Final sample after adjudication, including an off-cadence final frame.
    if world.contains_resource::<Replay>() {
        capture(world);
        if let Some(mut r) = world.remove_resource::<Replay>() {
            if r.tick % FRAME_TICKS != 0 {
                frame(world, &mut r);
            }
            r.row("end", json!({"winner":winner}), true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recording_uses_only_accepted_moves_and_authoritative_frames() {
        let dir =
            std::env::temp_dir().join(format!("sotd-private-replay-test-{}", std::process::id()));
        let file = open(&dir, 7, 1).unwrap();
        let path = dir.read_dir().unwrap().next().unwrap().unwrap().path();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(file.metadata().unwrap().permissions().mode() & 0o077, 0);
        }
        let mut w = World::new();
        w.insert_resource(InputInbox::default());
        w.insert_resource(WorldMap::generate(7));
        w.insert_resource(ServerCfg {
            port: 1,
            min_players: 2,
            lobby_countdown: 5.,
            zone_speed: 1.,
            relay_unlock_at: 120.,
            seed: 7,
            mode: GameMode::Esports,
            private: true,
        });
        start_file(&mut w, file, u64::MAX, 7, 1, esports::FinalArena::Loop);
        w.spawn(ZoneInfo {
            radius: 250.,
            ..default()
        });
        w.spawn(EsportsInfo {
            final_arena: 0,
            final_arena_name: "Loop".into(),
            final_center: Vec2::ZERO,
            match_time: 0.,
            relays_unlocked: false,
            beacon_active: false,
            beacon_pos: Vec3::ZERO,
            beacon_progress: 0.,
            beacon_progress_squad: None,
            beacon_claimed_by: None,
            squad_alive: vec![1, 1],
            squad_scores: vec![0., 0.],
            squad_placements: vec![0, 0],
        });
        let mut entities = vec![];
        for (id, squad) in [(u64::MAX, 1), (7, 0)] {
            let e = w.spawn_empty().id();
            w.entity_mut(e).insert((
                Sim {
                    in_match: true,
                    ..Sim::pending(e)
                },
                Player {
                    client_id: id,
                    name: "NEVER_RECORD_ME".into(),
                    is_bot: false,
                },
                NetTransform {
                    ack_seq: 2,
                    ..default()
                },
                PlayerState::Alive,
                Health(100.),
                Shield(25.),
                PlayerScore::default(),
                Loadout::default(),
                Kills::default(),
                Squad(squad),
            ));
            w.resource_mut::<InputInbox>().0.insert(
                e,
                vec![
                    PlayerInput {
                        seq: 4,
                        ..default()
                    },
                    PlayerInput {
                        seq: 3,
                        ..default()
                    },
                    PlayerInput {
                        seq: 1,
                        ..default()
                    },
                ],
            );
            entities.push(e);
        }
        capture(&mut w);
        advance(&mut w);
        apply_inputs(&mut w);
        // A positive enemy damage report clears this pair's continuous interval.
        assert!(
            w.resource::<Replay>()
                .review
                .near_since
                .contains_key(&(0, 1))
        );
        damage(&mut w, 7, Some(0), entities[0], 2.);
        assert!(
            !w.resource::<Replay>()
                .review
                .near_since
                .contains_key(&(0, 1))
        );
        finish(&mut w, Some(0));
        assert!(!w.contains_resource::<Replay>());
        let data = std::fs::read_to_string(path).unwrap();
        assert!(!data.contains("NEVER_RECORD_ME"));
        let rows: Vec<Value> = data
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(
            rows.iter()
                .map(|r| r["kind"].as_str().unwrap())
                .collect::<Vec<_>>(),
            ["header", "frame", "moves", "event", "frame", "end"]
        );
        assert_eq!(rows[0]["data"]["protocol"], PROTOCOL_ID.to_string());
        assert_eq!(rows[0]["data"]["map_seed"], u64::MAX.to_string());
        let moves = rows[2]["data"].as_array().unwrap();
        assert_eq!(moves.len(), 2);
        assert_eq!(moves[0][0], "7");
        assert_eq!(moves[1][0], u64::MAX.to_string());
        assert!(moves.iter().all(|m| m[1]["seq"] == 4));
        assert_eq!(rows[4]["data"]["zone"]["radius"], 250.);
        assert_eq!(rows[4]["data"]["players"][0]["shield"], 25.);
        assert_eq!(rows[5]["data"]["winner"], 0);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn review_intervals_are_continuous_and_strict_and_kills_are_directional() {
        let mut r = Review::default();
        let near = BTreeSet::from([(1, 4)]);
        for tick in 0..=1800 {
            assert!(r.sample(tick, &near).is_empty());
        }
        assert_eq!(r.sample(1801, &near), [(1, 4)]);
        assert!(r.sample(1802, &near).is_empty());
        r.sample(1803, &BTreeSet::new());
        for tick in 1804..=3604 {
            assert!(r.sample(tick, &near).is_empty());
        }
        assert_eq!(r.sample(3605, &near), [(1, 4)]);
        assert_eq!(r.kill(1, 4), None);
        assert_eq!(r.kill(1, 4), None);
        assert_eq!(r.kill(4, 1), Some([2, 1]));
        assert_eq!(r.kill(4, 1), Some([2, 2]));
        assert_eq!(r.kill(1, 1), None);
    }
}
