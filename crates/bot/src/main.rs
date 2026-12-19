//! Headless bot client for Survival of the Damned: dev/test tool and lobby filler.
//!
//! `sotd-bot --count N --server ws://127.0.0.1:5001`
//!
//! Flags:
//!   `--squads N`  squad-aware competitive behavior (0 = off, the default). Bots read the
//!                 replicated `Squad` components, never aim or fire at squadmates, and run
//!                 relay-core objectives once `EsportsInfo.relays_unlocked` replicates.
//!   `--spectate`  join watch-only (`JoinLobby.watch_only`) and stay connected without
//!                 sending inputs; intended for broadcast/spectator validation. Watch-only
//!                 players never enter the Lobby state server-side, so they do not count
//!                 toward `min_players`.
//!   `--difficulty easy|medium|hard|mixed`  combat profile (default medium). `mixed`
//!                 resolves per bot index: idx % 3 -> easy, medium, hard.

mod difficulty;
mod ws_client;

use std::{net::SocketAddr, time::SystemTime};

use bevy::{app::ScheduleRunnerPlugin, prelude::*};
use bevy_replicon::prelude::*;
use bevy_replicon_renet2::{
    RenetChannelsExt, RepliconRenetPlugins,
    netcode::{ClientAuthentication, NetcodeClientTransport},
    renet2::{ConnectionConfig, RenetClient},
};
use sotd_shared::{
    combat::raycast_world,
    consts::*,
    map::WorldMap,
    movement::PlayerInput,
    power::PowerPadState,
    protocol::*,
    rng::SplitMix64,
    weapons::WeaponKind,
};
use difficulty::{Difficulty, Engagement};
use ws_client::NativeWsClientSocket;

const REVIVE_SEARCH_RANGE: f32 = 25.0;
const REVIVE_THREAT_RANGE: f32 = 20.0;
const REVIVE_INTERACTION_RANGE: f32 = PICKUP_RANGE * 0.8;

fn main() {
    let mut count = 1usize;
    let mut server = "ws://127.0.0.1:5001".to_string();
    let mut cfg = BotCfg { squads: 0, spectate: false, debug: std::env::var("SOTD_BOT_DEBUG").as_deref() == Ok("1"), difficulty: Difficulty::Medium };
    let args: Vec<String> = std::env::args().collect();
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--count" => {
                count = args.get(i + 1).and_then(|v| v.parse().ok()).unwrap_or(1);
                i += 2;
            }
            "--server" => {
                server = args.get(i + 1).cloned().unwrap_or(server);
                i += 2;
            }
            "--squads" => {
                cfg.squads = args.get(i + 1).and_then(|v| v.parse().ok()).unwrap_or(0);
                i += 2;
            }
            "--spectate" => {
                cfg.spectate = true;
                i += 1;
            }
            "--difficulty" => {
                let parsed = args.get(i + 1).filter(|v| !v.starts_with("--")).and_then(|v| Difficulty::parse(v));
                match parsed {
                    Some(d) => cfg.difficulty = d,
                    None => {
                        eprintln!("sotd-bot: --difficulty requires one of easy|medium|hard|mixed");
                        std::process::exit(2);
                    }
                }
                i += 2;
            }
            _ => i += 1,
        }
    }
    println!(
        "sotd-bot: spawning {count} {} -> {server}",
        if cfg.spectate { "spectators" } else { "bots" },
    );
    if cfg.squads > 0 {
        println!("sotd-bot: squad rules enabled ({} squads)", cfg.squads);
    }

    let mut handles = Vec::new();
    for idx in 0..count {
        let url = server.clone();
        handles.push(std::thread::spawn(move || run_bot(&url, idx, cfg)));
    }
    for h in handles {
        let _ = h.join();
    }
}

fn run_bot(server_url: &str, idx: usize, cfg: BotCfg) {
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("tokio runtime");
    // Keep the runtime alive on this thread; tasks are driven because the bevy
    // schedule runner yields often enough? No — current_thread runtime needs pumping.
    // We instead build a multi-threaded runtime so ws tasks progress independently.
    drop(runtime);
    let runtime = tokio::runtime::Runtime::new().expect("tokio runtime");

    let seed = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1)
        ^ (idx as u64).wrapping_mul(0x9E37_79B9);
    let mut rng = SplitMix64::new(seed);
    let client_id = rng.next_u64();

    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins.set(ScheduleRunnerPlugin::run_loop(std::time::Duration::from_millis(8))),
        bevy::state::app::StatesPlugin,
        RepliconPlugins,
        RepliconRenetPlugins,
        ProtocolPlugin,
    ))
    .insert_resource(Time::<Fixed>::from_hz(TICK_HZ))
    .insert_resource(BotState {
        client_id,
        idx,
        seq: 0,
        rng: SplitMix64::new(seed ^ 1),
        strafe: 1.0,
        wander_timer: 0.0,
        last_fire: 0.0,
        last_pickup_try: 0.0,
        last_medkit_try: 0.0,
        reload_sent: false,
        clock: 0.0,
        drop_target: None,
        name_sent: false,
        obj_role: 0,
        squad_logged: false,
        obj_progress_log: 0.0,
        esports_snap_log: 0.0,
        stuck_ref_pos: Vec2::ZERO,
        stuck_ref_time: 0.0,
        stuck_until: 0.0,
        stuck_sign: 1.0,
        engagement: Engagement::default(),
    })
    .insert_resource(BotNetSetup { server_url: server_url.to_string(), client_id, runtime })
    .insert_resource(cfg)
    .add_systems(Startup, connect)
    .add_systems(FixedUpdate, pick_draft_gate)
    .add_systems(FixedUpdate, bot_tick);
    if std::env::var_os("SOTD_BOT_TLS_PROXY").is_some() || std::env::var("SOTD_PRIVATE").as_deref() == Ok("1") {
        app.add_systems(Update, exit_private_worker);
    }
    app.run();
}

fn pick_draft_gate(board: Query<&sotd_shared::draft_series::DraftBoard>, bot: Res<BotState>,
    mut commands: Commands, mut sent: Local<Option<u64>>) {
    let Ok(b) = board.single() else { return };
    let Some(squad) = b.current() else { return };
    if *sent == Some(b.round) || b.captains[squad as usize] != Some(bot.client_id) { return; }
    // Stable across network timing and random client ids.
    let preferred = (b.round.wrapping_mul(7) + squad as u64 * 11) as u8 % 16;
    if let Some(gate) = (0..16).map(|i| (preferred+i)%16).find(|&g| b.free(g)) {
        commands.client_trigger(sotd_shared::draft_series::PickGate { round: b.round, gate });
        *sent = Some(b.round);
    }
}

// The parent server owns the other end of the socket. Renet reports its closure
// even on abrupt shutdown; bound the initial handshake separately.
fn exit_private_worker(
    time: Res<Time<Real>>,
    client: Option<Res<RenetClient>>,
    transport: Option<Res<NetcodeClientTransport>>,
    mut exit: MessageWriter<AppExit>,
) {
    if let (Some(client), Some(transport)) = (client, transport)
        && !client.is_disconnected()
        && !transport.is_disconnected()
        && (client.is_connected() || time.elapsed_secs() < 45.0)
    {
        return;
    }
    exit.write(AppExit::Success);
}

#[derive(Resource)]
struct BotNetSetup {
    server_url: String,
    client_id: u64,
    runtime: tokio::runtime::Runtime,
}

/// Process-wide behavior knobs, identical for every bot in this process (CLI flags).
#[derive(Resource, Clone, Copy)]
struct BotCfg {
    /// Number of squads in the match (Crownfall: 16). Zero disables all squad logic and
    /// reproduces the classic free-for-all behavior exactly.
    squads: u8,
    /// Join watch-only and idle; the bot stays connected but never plays.
    spectate: bool,
    /// `SOTD_BOT_DEBUG=1`: print squad/objective role transitions for e2e verification.
    debug: bool,
    /// Combat difficulty profile (`--difficulty`); `Mixed` is resolved per bot index.
    difficulty: Difficulty,
}

#[derive(Resource)]
struct BotState {
    client_id: u64,
    #[allow(dead_code)]
    idx: usize,
    seq: u32,
    rng: SplitMix64,
    strafe: f32,
    wander_timer: f32,
    last_fire: f32,
    last_pickup_try: f32,
    last_medkit_try: f32,
    reload_sent: bool,
    clock: f32,
    drop_target: Option<Vec2>,
    name_sent: bool,
    /// Last logged objective role (debug aid): 0 none, 1 core, 2 port, 3 escort, 4 power pad.
    obj_role: u8,
    /// Debug aid: squad assignment was printed once.
    squad_logged: bool,
    /// Debug aid: clock time of the last periodic objective progress line.
    obj_progress_log: f32,
    /// Debug aid: clock time of the last periodic esports snapshot heartbeat line.
    esports_snap_log: f32,
    /// Stuck recovery: position/time reference for the detection window. While the bot is
    /// trying to move but covers < 1m in a window, an evasive heading is held until
    /// `stuck_until`, steering steadily to `stuck_sign`'s side so repeated traps slide the
    /// bot along the wall in one consistent direction instead of ping-ponging.
    stuck_ref_pos: Vec2,
    stuck_ref_time: f32,
    stuck_until: f32,
    stuck_sign: f32,
    /// Aim/engagement state driven by the difficulty profile.
    engagement: Engagement,
}

fn connect(mut commands: Commands, setup: Res<BotNetSetup>, channels: Res<RepliconChannels>) {
    // Second arg: the underlying socket (WebSocket) is reliable, so renet downgrades its own reliability layer.
    let client = RenetClient::new(ConnectionConfig::from_channels(channels.server_configs(), channels.client_configs()), true);
    let server_addr: SocketAddr = ws_client::resolve_server_addr(&setup.server_url)
        .unwrap_or(SocketAddr::from(([127, 0, 0, 1], 5001)));
    let current_time = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap();
    let socket = NativeWsClientSocket::new(&setup.server_url, setup.runtime.handle().clone()).expect("ws client socket");
    let authentication = ClientAuthentication::Unsecure {
        client_id: setup.client_id,
        protocol_id: PROTOCOL_ID,
        socket_id: 0,
        server_addr,
        user_data: None,
    };
    let transport = NetcodeClientTransport::new(current_time, authentication, socket).expect("netcode client transport");
    commands.insert_resource(client);
    commands.insert_resource(transport);
}

fn bot_tick(world: &mut World) {
    // Advance bot clock.
    world.resource_mut::<BotState>().clock += TICK_DT;

    // Spectators skip map generation and all gameplay: they only need the replicated player
    // entity (proof the server spawned it) so the join below is never lost.
    let spectate = world.resource::<BotCfg>().spectate;

    // Ensure the map exists once the seed is known.
    if !spectate && world.get_resource::<WorldMap>().is_none() {
        let seed = {
            let mut q: QueryState<&MatchInfo> = world.query();
            q.iter(world).next().map(|m| m.seed)
        };
        if let Some(seed) = seed {
            let map = WorldMap::generate(seed);
            world.insert_resource(map);
        } else {
            return;
        }
    }

    // Snapshot of own player.
    let my_id = world.resource::<BotState>().client_id;
    let squad_cap = world.resource::<BotCfg>().squads;
    let valid_squad = |s: Option<&Squad>| -> Option<u8> {
        // Squad ids are zero-based; anything at or beyond the configured squad count is
        // treated as absent (defensive: never invent hostility from corrupt data).
        s.map(|sq| sq.0).filter(|v| squad_cap == 0 || *v < squad_cap)
    };
    let mut q: QueryState<(&Player, &NetTransform, &PlayerState, &Loadout, &Health, Option<&Squad>)> = world.query();
    let me = q
        .iter(world)
        .find(|(p, _, _, _, _, _)| p.client_id == my_id)
        .map(|(_, net, state, loadout, health, squad)| (net.pos, net.yaw, net.pitch, *state, *loadout, health.0, valid_squad(squad)));
    let Some((pos, yaw, pitch, state, loadout, hp, my_squad)) = me else { return };

    // Debug aid (SOTD_BOT_DEBUG=1): log the replicated squad assignment once, so e2e kill
    // feeds (keyed by bot name) can be cross-checked for friendly-fire violations.
    if world.resource::<BotCfg>().debug && my_squad.is_some() {
        let mut bs = world.resource_mut::<BotState>();
        if !bs.squad_logged {
            println!("[bot {:02} cid={:x}] squad assigned: {:?}", bs.idx + 1, bs.client_id, my_squad);
            bs.squad_logged = true;
        }
    }

    // Register in the lobby once connected. Gated on the replicated player entity above so
    // the server's `on_join` always finds its entity. Watch-only spectators join passively
    // and never count toward `min_players` server-side (they stay out of the Lobby state).
    if !world.resource::<BotState>().name_sent && world.resource::<RenetClient>().is_connected() {
        world.resource_mut::<BotState>().name_sent = true;
        let idx = world.resource::<BotState>().idx;
        let name = if spectate { format!("Spectator {:02}", idx + 1) } else { format!("Bot {:02}", idx + 1) };
        let room_claim = std::env::var("SOTD_BOT_ROOM_CLAIMS").ok()
            .and_then(|s| s.split(',').nth(idx).and_then(sotd_shared::room_claim::RoomClaim::parse));
        world.commands().client_trigger(JoinLobby { name, is_bot: true, watch_only: spectate, caster: None, room_claim });
    }

    // Spectators only need to stay connected: no inputs, no commands.
    if spectate {
        return;
    }

    // Snapshots of others + loot + zone. `others` carries (client_id, squad, pos); squad is
    // `None` in standard modes where the server never replicates the component.
    let others: Vec<(u64, Option<u8>, Vec3)> = {
        let mut q: QueryState<(&Player, &NetTransform, &PlayerState, Option<&Squad>)> = world.query();
        q.iter(world)
            .filter(|(p, _, s, _)| p.client_id != my_id && matches!(**s, PlayerState::Alive | PlayerState::Dropping))
            .map(|(p, n, _, squad)| (p.client_id, valid_squad(squad), n.pos))
            .collect()
    };
    let living_squadmates: Vec<(u64, Option<u8>, Vec3)> = {
        let mut q: QueryState<(&Player, &NetTransform, &PlayerState, Option<&Squad>)> = world.query();
        q.iter(world)
            .filter(|(p, _, s, _)| p.client_id != my_id && **s == PlayerState::Alive)
            .map(|(p, n, _, squad)| (p.client_id, valid_squad(squad), n.pos))
            .collect()
    };
    let downed: Vec<(u64, Option<u8>, Vec3)> = {
        let mut q: QueryState<(&Player, &NetTransform, &PlayerState, Option<&Squad>)> = world.query();
        q.iter(world)
            .filter(|(p, _, s, _)| p.client_id != my_id && **s == PlayerState::Downed)
            .map(|(p, n, _, squad)| (p.client_id, valid_squad(squad), n.pos))
            .collect()
    };
    let loot: Vec<Vec3> = {
        let mut q: QueryState<&LootItem> = world.query();
        q.iter(world).map(|l| l.pos).collect()
    };
    let zone = {
        let mut q: QueryState<&ZoneInfo> = world.query();
        q.iter(world).next().copied()
    };
    let in_match = {
        let mut q: QueryState<&MatchInfo> = world.query();
        q.iter(world).next().map(|m| matches!(m.phase, MatchPhase::InProgress)).unwrap_or(false)
    };

    // Competitive snapshots. Cheap no-ops in standard modes: the server only spawns these
    // entities in esports matches, and the queries are empty.
    let squads_enabled = squad_cap > 0;
    let revive_target = if state == PlayerState::Alive && squads_enabled {
        my_squad.and_then(|mine| {
            downed
                .iter()
                .filter(|(_, squad, _)| *squad == Some(mine))
                .filter_map(|&(client_id, _, target_pos)| {
                    let distance = pos.distance(target_pos);
                    if distance > REVIVE_SEARCH_RANGE {
                        return None;
                    }
                    let threatened = others.iter().any(|(_, enemy_squad, enemy_pos)| {
                        hostile(squads_enabled, my_squad, *enemy_squad)
                            && (enemy_pos.distance(pos) <= REVIVE_THREAT_RANGE
                                || enemy_pos.distance(target_pos) <= REVIVE_THREAT_RANGE)
                    });
                    (!threatened).then_some((distance, client_id, target_pos))
                })
                .min_by(|a, b| {
                    a.0.partial_cmp(&b.0)
                        .unwrap_or(std::cmp::Ordering::Equal)
                        .then_with(|| a.1.cmp(&b.1))
                })
                .map(|(_, client_id, target_pos)| (client_id, target_pos))
        })
    } else {
        None
    };
    let relays_unlocked = squads_enabled && {
        let mut q: QueryState<&EsportsInfo> = world.query();
        q.iter(world).next().map(|e| e.relays_unlocked).unwrap_or(false)
    };
    let cores: Vec<CoreSnap> = if squads_enabled {
        let mut q: QueryState<&RelayCore> = world.query();
        q.iter(world)
            .map(|c| CoreSnap { id: c.id, state: c.state, pos: c.pos, home_pos: c.home_pos, carrier: c.carrier_client_id })
            .collect()
    } else {
        Vec::new()
    };
    let ports: Vec<(u8, Vec3)> = if squads_enabled {
        let mut q: QueryState<&RelayPort> = world.query();
        q.iter(world).map(|p| (p.id, p.pos)).collect()
    } else {
        Vec::new()
    };
    let power_pads: Vec<(u8, Vec3)> = {
        let mut q: QueryState<&PowerPad> = world.query();
        q.iter(world)
            .filter(|pad| matches!(pad.state, PowerPadState::Announced | PowerPadState::Available))
            .map(|pad| (pad.id, pad.pos))
            .collect()
    };

    // Debug aid (SOTD_BOT_DEBUG=1): periodic esports heartbeat independent of player state,
    // so e2e diagnosis can distinguish "relays never unlocked" / "cores never replicated"
    // / "bot dead or in lobby" without any server-side logging.
    if squads_enabled && world.resource::<BotCfg>().debug {
        let mut bs = world.resource_mut::<BotState>();
        if bs.clock - bs.esports_snap_log >= 10.0 {
            bs.esports_snap_log = bs.clock;
            let core_states: String = cores
                .iter()
                .map(|c| format!("{}:{:?}", c.id, c.state))
                .collect::<Vec<_>>()
                .join(",");
            println!(
                "[bot {:02} t={:.0}s] esports snap: unlocked={} state={:?} squad={:?} others={} ports={} cores=[{}]",
                bs.idx + 1,
                bs.clock,
                relays_unlocked,
                state,
                my_squad,
                others.len(),
                ports.len(),
                core_states,
            );
        }
    }

    let now = world.resource::<BotState>().clock;
    // Own death (or any non-Alive transition) drops all aim state: a respawned bot
    // reacts fresh instead of inheriting a stale reaction clock or error.
    if state != PlayerState::Alive {
        world.resource_mut::<BotState>().engagement = Engagement::default();
    }
    let profile = world.resource::<BotCfg>().difficulty.resolve(world.resource::<BotState>().idx).profile();
    let map_ptr = world.resource::<WorldMap>() as *const WorldMap;
    let map: &WorldMap = unsafe { &*map_ptr };

    // ----- decide movement + aim -----
    let mut move_dir = Vec2::ZERO;
    let mut new_yaw = yaw;
    let mut new_pitch = pitch;
    let mut sprint = false;
    let mut fire_cmd: Option<Fire> = None;
    let mut want_reload = false;
    let mut want_pickup = false;
    let mut want_medkit = false;
    let mut jump = false;
    let mut interact = false;

    let xz = Vec2::new(pos.x, pos.z);

    match state {
        PlayerState::Lobby => {
            // Wander around the plaza.
            let mut bs = world.resource_mut::<BotState>();
            bs.wander_timer -= TICK_DT;
            if bs.wander_timer <= 0.0 {
                bs.wander_timer = bs.rng.range_f32(1.5, 4.0);
                let target = bs.rng.in_disk(12.0);
                new_yaw = yaw_toward(xz, target);
                bs.strafe = new_yaw; // reuse strafe as wander yaw
            }
            new_yaw = bs.strafe;
            move_dir = Vec2::new(0.0, 0.6);
            drop(bs);
        }
        PlayerState::Dropping => {
            // Steer toward a drop target near the zone center.
            let mut bs = world.resource_mut::<BotState>();
            if bs.drop_target.is_none() {
                bs.drop_target = Some(bs.rng.in_disk(60.0));
            }
            let target = bs.drop_target.unwrap();
            drop(bs);
            if let Some(z) = zone {
                let t = if z.center.length() > 1.0 { z.center } else { target };
                new_yaw = yaw_toward(xz, t);
            } else {
                new_yaw = yaw_toward(xz, target);
            }
            move_dir = Vec2::new(0.0, 1.0);
        }
        PlayerState::Downed => {
            if squads_enabled
                && let Some(mine) = my_squad
                && let Some((_, _, target_pos)) = living_squadmates
                    .iter()
                    .filter(|(_, squad, _)| *squad == Some(mine))
                    .min_by(|a, b| {
                        pos.distance(a.2)
                            .partial_cmp(&pos.distance(b.2))
                            .unwrap_or(std::cmp::Ordering::Equal)
                            .then_with(|| a.0.cmp(&b.0))
                    })
            {
                let target_xz = Vec2::new(target_pos.x, target_pos.z);
                if pos.distance(*target_pos) > REVIVE_INTERACTION_RANGE {
                    new_yaw = yaw_toward(xz, target_xz);
                    move_dir = Vec2::Y;

                    let eye = pos + Vec3::Y * EYE_HEIGHT;
                    let fwd = Vec3::new(-new_yaw.sin(), 0.0, -new_yaw.cos());
                    if raycast_world(map, eye, fwd, 3.0).is_some() {
                        let left = new_yaw + 0.8;
                        let lfwd = Vec3::new(-left.sin(), 0.0, -left.cos());
                        new_yaw = if raycast_world(map, eye, lfwd, 3.0).is_none() {
                            left
                        } else {
                            new_yaw - 1.6
                        };
                    }
                }
            }
        }
        PlayerState::Alive => {
            // Acquire nearest visible enemy within 60m. Squadmates are excluded before any
            // distance or visibility check: a bot must never even aim at (let alone fire on)
            // a member of its own squad. Candidates are ordered by (distance, client_id) so
            // equal-distance picks are deterministic across ticks.
            let eye = pos + Vec3::Y * EYE_HEIGHT;
            let mut candidates: Vec<(f32, u64, Vec3)> = Vec::new();
            for &(cid, their_squad, opos) in &others {
                if !hostile(squads_enabled, my_squad, their_squad) {
                    continue;
                }
                let d = opos.distance(pos);
                if d > profile.range {
                    continue;
                }
                candidates.push((d, cid, opos));
            }
            candidates.sort_by(|a, b| {
                a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal).then_with(|| a.1.cmp(&b.1))
            });
            let mut target: Option<(u64, Vec3, f32)> = None;
            for &(d, cid, opos) in &candidates {
                let chest = opos + Vec3::Y * 1.2;
                let dir = (chest - eye).normalize_or_zero();
                if raycast_world(map, eye, dir, d).is_none() {
                    target = Some((cid, chest, d));
                    break;
                }
            }

            // Difficulty layer: track the engaged target. Any change (switch or loss)
            // restarts the reaction clock and resamples the signed yaw error.
            let aim_error = {
                let mut bs = world.resource_mut::<BotState>();
                let BotState { engagement, rng, .. } = &mut *bs;
                engagement.track(target.map(|(cid, _, _)| cid), now, profile.error, rng);
                engagement.error
            };

            // Relay roles wait for unlock; power pads can be contested as soon as they appear.
            let pad_objective = power_pad_objective(my_id, pos, &power_pads);
            let relay_objective = if relays_unlocked {
                squad_objective(my_id, my_squad, pos, &others, &cores, &ports)
            } else {
                None
            };
            let objective = prioritize_power_pad(pad_objective, relay_objective);

            // Debug aid (SOTD_BOT_DEBUG=1): objective role transitions, so e2e runs can prove
            // the runner/carrier/escort layer activated without any server-side logging.
            if world.resource::<BotCfg>().debug {
                let role = match objective {
                    None => 0u8,
                    Some(Objective::Core(_)) => 1,
                    Some(Objective::Port(_)) => 2,
                    Some(Objective::Escort(_)) => 3,
                    Some(Objective::PowerPad(_)) => 4,
                };
                let mut bs = world.resource_mut::<BotState>();
                if bs.obj_role != role {
                    println!(
                        "[bot {:02} t={:.0}s cid={:x} squad {:?}] objective role {} -> {}",
                        bs.idx + 1,
                        bs.clock,
                        bs.client_id,
                        my_squad,
                        bs.obj_role,
                        role,
                    );
                    bs.obj_role = role;
                }
                // Periodic progress line while an objective is active: reveals stuck pathing
                // vs. zone/objective oscillation in e2e diagnosis.
                if let Some(obj) = objective {
                    let obj_target = match obj {
                        Objective::Core(t) | Objective::Port(t) | Objective::Escort(t) | Objective::PowerPad(t) => t,
                    };
                    if bs.clock - bs.obj_progress_log > 5.0 {
                        bs.obj_progress_log = bs.clock;
                        println!(
                            "[bot {:02} t={:.0}s] objective progress: pos ({:.0},{:.0}) target ({:.0},{:.0}) dist {:.1}",
                            bs.idx + 1,
                            bs.clock,
                            pos.x,
                            pos.z,
                            obj_target.x,
                            obj_target.y,
                            xz.distance(obj_target),
                        );
                    }
                }
            }

            let pad_contest = matches!(objective, Some(Objective::PowerPad(_)));
            if let Some((_, ally_pos)) = revive_target {
                let ally_xz = Vec2::new(ally_pos.x, ally_pos.z);
                new_yaw = yaw_toward(xz, ally_xz);
                new_pitch = 0.0;
                if pos.distance(ally_pos) <= REVIVE_INTERACTION_RANGE {
                    interact = true;
                } else {
                    move_dir = Vec2::Y;
                    sprint = pos.distance(ally_pos) > 10.0;
                }
            } else if let Some((_, aim, dist)) = target.filter(|(_, _, dist)| should_engage_target(pad_contest, *dist)) {
                // The same errored direction drives both where the bot looks and where the
                // shot actually goes: aim error is a single per-shot perturbation.
                let dir = Quat::from_rotation_y(aim_error) * (aim - eye).normalize_or_zero();
                new_yaw = dir_yaw(dir);
                new_pitch = dir.y.asin();
                // Shoot if we can.
                let slot = loadout.active as usize;
                if let Some(w) = loadout.active_weapon() {
                    let stats = w.stats_for_mode(squads_enabled);
                    let mag = loadout.mags[slot];
                    if mag == 0 && !loadout.reloading {
                        want_reload = true;
                    } else if mag > 0
                        && !loadout.reloading
                        && now - world.resource::<BotState>().last_fire >= stats.fire_interval * profile.cadence
                        && dist <= stats.range
                        && world.resource::<BotState>().engagement.ready(now, profile.reaction)
                    {
                        fire_cmd = Some(Fire { origin: eye, dir });
                        let mut bs = world.resource_mut::<BotState>();
                        bs.last_fire = now;
                        let BotState { engagement, rng, .. } = &mut *bs;
                        engagement.resample(profile.error, rng);
                    }
                }
                // Strafe sideways while engaging.
                move_dir = Vec2::new(world.resource::<BotState>().strafe.signum(), 0.3);
                if world.resource_mut::<BotState>().rng.chance(0.005) {
                    world.resource_mut::<BotState>().strafe *= -1.0;
                }
            } else {
                // Move: stay inside zone, run squad objectives, hunt loot.
                let zone_center = zone.map(|z| z.center).unwrap_or(Vec2::ZERO);
                let zone_radius = zone.map(|z| z.radius).unwrap_or(430.0);
                let near_loot = loot.iter().min_by(|a, b| a.distance(pos).partial_cmp(&b.distance(pos)).unwrap_or(std::cmp::Ordering::Equal)).copied();

                // (goal, sprint, hold radius): hold radius > 0 stops the bot inside it so
                // extraction/deposit channels are not disturbed and escorts loiter instead
                // of body-blocking the carrier.
                let mut goal: Option<(Vec2, bool, f32)> = None;
                if xz.distance(zone_center) > zone_radius * 0.85
                    && !matches!(objective, Some(Objective::PowerPad(_)))
                {
                    // Survival first: outside the zone everything else waits.
                    goal = Some((zone_center, true, 0.0));
                } else if let Some(obj) = objective {
                    goal = Some(match obj {
                        Objective::Core(t) | Objective::Port(t) => {
                            let d = xz.distance(t);
                            (t, d > 14.0, 1.8)
                        }
                        Objective::PowerPad(t) => {
                            let target = power_pad_route_target(xz, t);
                            let hold = if target == t { 1.8 } else { 0.0 };
                            (target, xz.distance(target) > 14.0, hold)
                        }
                        Objective::Escort(t) => {
                            let d = xz.distance(t);
                            (t, d > 12.0, 7.0)
                        }
                    });
                } else if let Some(l) = near_loot {
                    if l.distance(pos) < 60.0 {
                        goal = Some((Vec2::new(l.x, l.z), true, 0.0));
                    }
                }
                let (target_xz, goal_sprint, hold) = goal.unwrap_or((zone_center, true, 0.0));
                let nav_xz = river_navigate(xz, target_xz);
                new_yaw = yaw_toward(xz, nav_xz);
                new_pitch = 0.0;
                if hold > 0.0 && xz.distance(target_xz) <= hold {
                    move_dir = Vec2::ZERO;
                    sprint = false;
                } else {
                    move_dir = Vec2::new(0.0, 1.0);
                    sprint = goal_sprint;
                }

                // Stuck recovery. River banks (invisible to the probe raycast) and obstacle
                // corners can wedge the probe-and-steer heuristic in a perfect equilibrium:
                // the input is exactly cancelled by collision push-out and the bot freezes
                // in place forever. Detect windows with clear intent to move but no progress
                // and hold an evasive heading for a moment, steering consistently to one
                // side so repeated traps slide along the wall in one direction rather than
                // ping-ponging. Inert unless the bot is already making zero progress, so
                // healthy movement is unchanged in every mode.
                if move_dir.length_squared() > 0.0 {
                    let mut bs = world.resource_mut::<BotState>();
                    let clock = bs.clock;
                    if clock - bs.stuck_ref_time >= 1.2 {
                        if xz.distance(bs.stuck_ref_pos) < 1.0 && clock >= bs.stuck_until {
                            bs.stuck_until = clock + 0.9;
                            // Mostly keep one consistent slide direction; flip occasionally
                            // so a long pocket that only opens the other way is escapable.
                            if bs.rng.chance(0.25) {
                                bs.stuck_sign = -bs.stuck_sign;
                            }
                        }
                        bs.stuck_ref_pos = xz;
                        bs.stuck_ref_time = clock;
                    }
                    if clock < bs.stuck_until {
                        new_yaw = yaw_toward(xz, target_xz) + bs.stuck_sign * 1.4;
                        sprint = true;
                    }
                }
            }

            // Crude obstacle avoidance: probe ahead, steer around.
            let fwd = Vec3::new(-new_yaw.sin(), 0.0, -new_yaw.cos());
            if raycast_world(map, eye, fwd, 3.0).is_some() {
                // try 45 degrees either way
                let left = new_yaw + 0.8;
                let lfwd = Vec3::new(-left.sin(), 0.0, -left.cos());
                if raycast_world(map, eye, lfwd, 3.0).is_none() {
                    new_yaw = left;
                } else {
                    new_yaw -= 1.6;
                }
                if world.resource_mut::<BotState>().rng.chance(0.02) {
                    jump = true;
                }
            }

            // Pickup. Besides loot, objective runners prods cores and carriers prod ports:
            // extraction/deposit channels are keyed off the interact event. Never fires for
            // objectives in standard modes (objective is always None there).
            if revive_target.is_none() && now - world.resource::<BotState>().last_pickup_try > 0.5 {
                let near_objective = matches!(objective, Some(Objective::Core(t) | Objective::Port(t) | Objective::PowerPad(t)) if xz.distance(t) < PICKUP_RANGE * 1.5);
                if near_objective || loot.iter().any(|l| l.distance(pos) < PICKUP_RANGE * 0.9) {
                    want_pickup = true;
                    world.resource_mut::<BotState>().last_pickup_try = now;
                }
            }
            // Medkit.
            if revive_target.is_none()
                && hp < 55.0
                && loadout.medkits > 0
                && now - world.resource::<BotState>().last_medkit_try > 4.5
            {
                want_medkit = true;
                world.resource_mut::<BotState>().last_medkit_try = now;
            }
            let _ = in_match;
        }
        _ => {}
    }

    // ----- send input + commands -----
    let seq = {
        let mut bs = world.resource_mut::<BotState>();
        bs.seq = bs.seq.wrapping_add(1);
        bs.seq
    };
    let input = PlayerInput { seq, move_dir, yaw: new_yaw, pitch: new_pitch, sprint, jump, interact };
    let connected = world.resource::<RenetClient>().is_connected();
    if !connected {
        return;
    }
    world.commands().client_trigger(input);
    if state == PlayerState::Alive {
        if let Some(fire) = fire_cmd {
            world.commands().client_trigger(fire);
        }
        if want_reload {
            world.commands().client_trigger(Reload);
        }
        if want_pickup {
            world.commands().client_trigger(Pickup);
        }
        if want_medkit {
            world.commands().client_trigger(UseMedkit);
        }
    }
    // Switch to slot 0 by default; if it is empty but slot 1 has a weapon, switch.
    if matches!(state, PlayerState::Alive) && loadout.slots[0].is_none() && loadout.slots[1].is_some() && loadout.active != 1 {
        world.commands().client_trigger(SwitchWeapon(1));
    } else if matches!(state, PlayerState::Alive) && loadout.slots[0].is_some() && loadout.active != 0 {
        world.commands().client_trigger(SwitchWeapon(0));
    }
    let _ = WeaponKind::Pistol; // silence unused in some cfgs
}


/// True when the straight segment from->to crosses the river annulus anywhere outside the
/// cardinal bridge strips. Sampled densely; endpoints inside the annulus on a bridge are legal.
fn river_blocked(from: Vec2, to: Vec2) -> bool {
    const SAMPLES: usize = 48;
    let margin = BRIDGE_HALF_WIDTH - 1.0;
    for i in 1..SAMPLES {
        let t = i as f32 / SAMPLES as f32;
        let p = from.lerp(to, t);
        let r = p.length();
        if r > RIVER_INNER && r < RIVER_OUTER && p.x.abs() > margin && p.y.abs() > margin {
            return true;
        }
    }
    false
}

/// Steer toward `to`, routing through the cheapest cardinal bridge when the straight line is
/// blocked by the river. Re-evaluated every tick: once the bot is mid-crossing on a bridge
/// strip the direct segment tests clear again and it resumes straight-line movement.
fn river_navigate(from: Vec2, to: Vec2) -> Vec2 {
    if !river_blocked(from, to) {
        return to;
    }
    let mid = (RIVER_INNER + RIVER_OUTER) * 0.5;
    let bridges = [Vec2::new(mid, 0.0), Vec2::new(-mid, 0.0), Vec2::new(0.0, mid), Vec2::new(0.0, -mid)];
    let mut best = bridges[0];
    let mut best_cost = f32::MAX;
    for b in bridges {
        let cost = from.distance(b) + b.distance(to);
        if cost < best_cost {
            best_cost = cost;
            best = b;
        }
    }
    best
}

fn yaw_toward(from: Vec2, to: Vec2) -> f32 {
    let d = to - from;
    if d.length_squared() < 1e-6 {
        return 0.0;
    }
    (-d.x).atan2(-d.y)
}

fn dir_yaw(d: Vec3) -> f32 {
    (-d.x).atan2(-d.z)
}

// ---------- squad / competitive helpers ----------

/// Snapshot of one replicated `RelayCore` (copy out of the world so no borrow is held).
#[derive(Clone, Copy)]
struct CoreSnap {
    id: u8,
    state: RelayCoreState,
    pos: Vec3,
    home_pos: Vec3,
    carrier: Option<u64>,
}

impl CoreSnap {
    /// Ground position to walk to. `pos` is documented as the current ground position when
    /// not carried; fall back to the vault anchor if the server leaves it zeroed.
    fn ground_pos(&self) -> Vec3 {
        if self.pos.length_squared() > 1e-6 { self.pos } else { self.home_pos }
    }
}

/// Movement objective for one bot this tick. Distances are re-evaluated every tick.
#[derive(Clone, Copy)]
enum Objective {
    /// Run to a Vault/Dropped core and channel extraction (or pick it up).
    Core(Vec2),
    /// Carry the core to a relay port and channel the deposit.
    Port(Vec2),
    /// Loiter near the squad's carrier (position of the carrier, updated per tick).
    Escort(Vec2),
    /// Contest a nearby available power pad.
    PowerPad(Vec2),
}

const POWER_PAD_APPROACH_RADIUS: f32 = 300.0;

/// Hostility rule. With squad rules off this is the classic free-for-all: everyone is a
/// valid target. With squad rules on, a target is hostile only when BOTH squads are known
/// and differ — a player whose squad has not replicated yet (including the bot itself) is
/// never mistaken for an enemy, so squadmates can never be aimed at or shot, even
/// transiently. The tradeoff is that bots go passive if the server never replicates `Squad`
/// at all, which is a loud, easy-to-diagnose failure mode compared to friendly fire.
fn hostile(squads_enabled: bool, my_squad: Option<u8>, their_squad: Option<u8>) -> bool {
    if !squads_enabled {
        return true;
    }
    match (my_squad, their_squad) {
        (Some(mine), Some(theirs)) => mine != theirs,
        _ => false,
    }
}

/// Deterministic ordering key: ascending distance, ties broken by ascending id.
fn by_dist_then_id<T>(a: &(f32, u8, T), b: &(f32, u8, T)) -> std::cmp::Ordering {
    a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal).then_with(|| a.1.cmp(&b.1))
}

fn should_contest_power_pad(my_id: u64, pad_id: u8) -> bool {
    let seed = my_id ^ u64::from(pad_id).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    SplitMix64::new(seed).next_u64() % 4 != 0
}

fn power_pad_objective(my_id: u64, pos: Vec3, pads: &[(u8, Vec3)]) -> Option<Objective> {
    let xz = Vec2::new(pos.x, pos.z);
    let mut ranked: Vec<(f32, u8, Vec3)> = pads
        .iter()
        .filter(|(id, _)| should_contest_power_pad(my_id, *id))
        .map(|&(id, p)| (xz.distance(Vec2::new(p.x, p.z)), id, p))
        .filter(|(d, _, _)| *d <= POWER_PAD_APPROACH_RADIUS)
        .collect();
    ranked.sort_by(by_dist_then_id);
    ranked.first().map(|&(_, _, p)| Objective::PowerPad(Vec2::new(p.x, p.z)))
}

fn should_engage_target(pad_contest: bool, distance: f32) -> bool {
    !pad_contest || distance <= 6.0
}

fn power_pad_route_target(pos: Vec2, target: Vec2) -> Vec2 {
    let outer = RIVER_OUTER + PLAYER_RADIUS + 1.0;
    if pos.length() >= outer || target.length() <= outer {
        return target;
    }

    let inner = RIVER_INNER - PLAYER_RADIUS - 1.0;
    let x_sign = if target.x < 0.0 { -1.0 } else { 1.0 };
    let z_sign = if target.y < 0.0 { -1.0 } else { 1.0 };
    let x_inside = Vec2::new(x_sign * inner, 0.0);
    let x_outside = Vec2::new(x_sign * outer, 0.0);
    let z_inside = Vec2::new(0.0, z_sign * inner);
    let z_outside = Vec2::new(0.0, z_sign * outer);
    let x_cost = pos.distance(x_inside) + x_inside.distance(x_outside) + x_outside.distance(target);
    let z_cost = pos.distance(z_inside) + z_inside.distance(z_outside) + z_outside.distance(target);
    let (inside, outside) = if x_cost <= z_cost {
        (x_inside, x_outside)
    } else {
        (z_inside, z_outside)
    };

    let aligned = if inside.x == 0.0 {
        pos.x.abs() <= BRIDGE_HALF_WIDTH - PLAYER_RADIUS
    } else {
        pos.y.abs() <= BRIDGE_HALF_WIDTH - PLAYER_RADIUS
    };
    if !aligned && pos.distance(inside) > 3.0 {
        inside
    } else {
        outside
    }
}

fn prioritize_power_pad(pad: Option<Objective>, relay: Option<Objective>) -> Option<Objective> {
    pad.or(relay)
}

/// Pick this bot's squad objective for the tick, or `None` to fall back to loot/zone
/// movement. Pure function of the replicated snapshots, so every bot in a squad running the
/// same replicated state reaches the same role assignment: the lowest client_id among the
/// squad's alive/dropping members is the designated runner.
///
/// Priority: carrier self -> port; squad has a carrier -> escort it; runner self -> nearest
/// Vault/Dropped core; otherwise no objective (keep fighting/looting).
fn squad_objective(
    my_id: u64,
    my_squad: Option<u8>,
    pos: Vec3,
    others: &[(u64, Option<u8>, Vec3)],
    cores: &[CoreSnap],
    ports: &[(u8, Vec3)],
) -> Option<Objective> {
    let mine = my_squad?;

    // I am the carrier: deposit at the nearest port. Returns `None` when no port has
    // replicated yet — carrying is all-consuming either way, so never fall through to
    // core-hunting while holding one.
    if cores.iter().any(|c| c.state == RelayCoreState::Carried && c.carrier == Some(my_id)) {
        let mut ranked: Vec<(f32, u8, Vec3)> = ports.iter().map(|&(id, p)| (pos.distance(p), id, p)).collect();
        ranked.sort_by(by_dist_then_id);
        return ranked.first().map(|&(_, _, p)| Objective::Port(Vec2::new(p.x, p.z)));
    }

    // Squad members (alive/dropping), including me; deterministic ascending client_id.
    let mut members: Vec<u64> = others
        .iter()
        .filter(|(_, squad, _)| *squad == Some(mine))
        .map(|&(cid, _, _)| cid)
        .collect();
    members.push(my_id);
    members.sort_unstable();

    // Someone in the squad is carrying: everyone else converges on the carrier and loiters.
    let squad_carrier = cores
        .iter()
        .filter(|c| c.state == RelayCoreState::Carried)
        .filter_map(|c| c.carrier)
        .find(|cid| members.contains(cid));
    if let Some(carrier_id) = squad_carrier {
        // The carrier is another squadmate here (the self-carrier case returned above).
        if let Some(carrier_pos) = others.iter().find(|o| o.0 == carrier_id).map(|o| o.2) {
            return Some(Objective::Escort(Vec2::new(carrier_pos.x, carrier_pos.z)));
        }
    }

    // No squad carrier: the runner (lowest client_id) goes for the nearest obtainable core.
    if members.first() == Some(&my_id) {
        let mut ranked: Vec<(f32, u8, Vec3)> = cores
            .iter()
            .filter(|c| matches!(c.state, RelayCoreState::Vault | RelayCoreState::Dropped))
            .map(|c| {
                let g = c.ground_pos();
                (pos.distance(g), c.id, g)
            })
            .collect();
        ranked.sort_by(by_dist_then_id);
        if let Some(&(_, _, g)) = ranked.first() {
            return Some(Objective::Core(Vec2::new(g.x, g.z)));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn core(id: u8, state: RelayCoreState, pos: Vec3, carrier: Option<u64>) -> CoreSnap {
        CoreSnap { id, state, pos, home_pos: pos, carrier }
    }

    #[test]
    fn hostility_requires_known_distinct_squads() {
        // Classic free-for-all: everyone is hostile regardless of squad data.
        assert!(hostile(false, None, None));
        assert!(hostile(false, Some(1), Some(1)));
        // Squad rules: same squad or unknown squad is never hostile.
        assert!(!hostile(true, Some(2), Some(2)));
        assert!(!hostile(true, Some(2), None));
        assert!(!hostile(true, None, Some(3)));
        assert!(!hostile(true, None, None));
        assert!(hostile(true, Some(2), Some(3)));
    }

    #[test]
    fn runner_is_the_lowest_client_id_in_the_squad() {
        let cores = [core(0, RelayCoreState::Vault, Vec3::new(50.0, 0.0, 0.0), None)];
        let ports = [(0u8, Vec3::ZERO)];
        // I am client 10; squadmates 5 and 8 are alive. 5 must run, not me.
        let others = [(5u64, Some(1u8), Vec3::new(10.0, 0.0, 0.0)), (8, Some(1), Vec3::ZERO), (2, Some(0), Vec3::ZERO)];
        assert!(squad_objective(10, Some(1), Vec3::ZERO, &others, &cores, &ports).is_none());
        // From client 5's perspective it is the runner and heads for the core.
        let others5 = [(10u64, Some(1u8), Vec3::ZERO), (8, Some(1), Vec3::ZERO), (2, Some(0), Vec3::ZERO)];
        let obj = squad_objective(5, Some(1), Vec3::ZERO, &others5, &cores, &ports);
        assert!(matches!(obj, Some(Objective::Core(t)) if t.distance(Vec2::new(50.0, 0.0)) < 1e-3));
        // An enemy (squad 0) never affects the runner election.
    }

    #[test]
    fn carrier_goes_to_port_and_squadmates_escort() {
        let cores = [core(1, RelayCoreState::Carried, Vec3::ZERO, Some(7))];
        let ports = [(0u8, Vec3::new(100.0, 0.0, 0.0)), (1u8, Vec3::new(-100.0, 0.0, 0.0))];
        // Carrier 7 at (10,0,0): nearest port is +X.
        let others = [(5u64, Some(1u8), Vec3::ZERO)];
        let obj = squad_objective(7, Some(1), Vec3::new(10.0, 0.0, 0.0), &others, &cores, &ports);
        assert!(matches!(obj, Some(Objective::Port(t)) if t.x > 90.0));
        // Squadmate 5 escorts the carrier instead of hunting cores.
        let others5 = [(7u64, Some(1u8), Vec3::new(10.0, 0.0, 0.0))];
        let obj5 = squad_objective(5, Some(1), Vec3::ZERO, &others5, &cores, &ports);
        assert!(matches!(obj5, Some(Objective::Escort(t)) if (t.x - 10.0).abs() < 1e-3));
    }

    #[test]
    fn dropped_cores_are_targets_and_deposited_or_enemy_carried_are_not() {
        let cores = [
            core(0, RelayCoreState::Deposited, Vec3::new(5.0, 0.0, 0.0), None),
            core(1, RelayCoreState::Carried, Vec3::new(5.0, 0.0, 0.0), Some(999)), // enemy carry
            core(2, RelayCoreState::Dropped, Vec3::new(40.0, 0.0, 0.0), None),
        ];
        let ports = [];
        let obj = squad_objective(1, Some(0), Vec3::ZERO, &[], &cores, &ports);
        assert!(matches!(obj, Some(Objective::Core(t)) if (t.x - 40.0).abs() < 1e-3));
    }

    #[test]
    fn vault_core_falls_back_to_home_pos_when_pos_is_zeroed() {
        let mut c = core(0, RelayCoreState::Vault, Vec3::ZERO, None);
        c.home_pos = Vec3::new(200.0, 0.0, 0.0);
        let obj = squad_objective(1, Some(0), Vec3::ZERO, &[], &[c], &[]);
        assert!(matches!(obj, Some(Objective::Core(t)) if (t.x - 200.0).abs() < 1e-3));
    }

    #[test]
    fn power_pad_contest_choice_is_deterministic_and_varied() {
        assert_eq!(should_contest_power_pad(42, 3), should_contest_power_pad(42, 3));
        let outcomes: Vec<bool> = (0..64).map(|id| should_contest_power_pad(id, 3)).collect();
        assert!(outcomes.iter().any(|v| *v));
        assert!(outcomes.iter().any(|v| !*v));
    }

    #[test]
    fn pad_contestants_only_interrupt_movement_for_close_threats() {
        assert!(!should_engage_target(true, 20.0));
        assert!(should_engage_target(true, 5.0));
        assert!(should_engage_target(false, 60.0));
    }

    #[test]
    fn nearby_selected_power_pad_becomes_objective() {
        let id = (0..1024).find(|&id| should_contest_power_pad(id, 3)).expect("a contesting id");
        let pads = [(3u8, Vec3::new(30.0, 0.0, 0.0))];
        let obj = power_pad_objective(id, Vec3::ZERO, &pads);
        assert!(matches!(obj, Some(Objective::PowerPad(t)) if (t.x - 30.0).abs() < 1e-3));
    }

    #[test]
    fn power_pads_outside_approach_radius_or_not_selected_are_ignored() {
        let id = (0..1024).find(|&id| should_contest_power_pad(id, 3)).expect("a contesting id");
        let outside = [(3u8, Vec3::new(POWER_PAD_APPROACH_RADIUS + 1.0, 0.0, 0.0))];
        assert!(power_pad_objective(id, Vec3::ZERO, &outside).is_none());

        let id = (0..1024).find(|&id| !should_contest_power_pad(id, 3)).expect("a non-contesting id");
        let inside = [(3u8, Vec3::new(20.0, 0.0, 0.0))];
        assert!(power_pad_objective(id, Vec3::ZERO, &inside).is_none());
    }

    #[test]
    fn nearest_selected_power_pad_wins() {
        let id = (0..4096)
            .find(|&id| should_contest_power_pad(id, 4) && should_contest_power_pad(id, 5))
            .expect("an id contesting both pads");
        let pads = [(4u8, Vec3::new(35.0, 0.0, 0.0)), (5u8, Vec3::new(15.0, 0.0, 0.0))];
        let obj = power_pad_objective(id, Vec3::ZERO, &pads);
        assert!(matches!(obj, Some(Objective::PowerPad(t)) if (t.x - 15.0).abs() < 1e-3));
    }

    #[test]
    fn power_pad_outranks_relay_objectives() {
        let pad = Some(Objective::PowerPad(Vec2::new(10.0, 0.0)));
        let core = Some(Objective::Core(Vec2::new(20.0, 0.0)));
        let port = Some(Objective::Port(Vec2::new(30.0, 0.0)));
        assert!(matches!(prioritize_power_pad(pad, core), Some(Objective::PowerPad(_))));
        assert!(matches!(prioritize_power_pad(pad, port), Some(Objective::PowerPad(_))));
        assert!(matches!(prioritize_power_pad(None, core), Some(Objective::Core(_))));
    }

    #[test]
    fn power_pad_route_crosses_via_the_nearest_bridge() {
        let target = Vec2::new(-179.0, 45.0);
        let inner = power_pad_route_target(Vec2::new(-68.0, 17.0), target);
        assert!(inner.x < 0.0 && inner.y.abs() < 1e-3);

        let outside = power_pad_route_target(Vec2::new(-71.0, 0.0), target);
        assert!(outside.x < -RIVER_OUTER && outside.y.abs() < 1e-3);

        let north = power_pad_route_target(Vec2::new(0.0, 75.0), target);
        assert!(north.y > RIVER_OUTER && north.x.abs() < 1e-3);

        let outside = power_pad_route_target(inner, target);
        assert!(outside.x < -RIVER_OUTER && outside.y.abs() < 1e-3);
        assert_eq!(power_pad_route_target(outside, target), target);
    }
}
