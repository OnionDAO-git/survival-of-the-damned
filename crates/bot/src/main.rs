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
    protocol::*,
    rng::SplitMix64,
    throwables::{GrenadeStock, ThrowGrenade, ThrowableKind},
    weapons::WeaponKind,
};
use difficulty::{Difficulty, Engagement};
use ws_client::NativeWsClientSocket;

const REVIVE_SEARCH_RANGE: f32 = 25.0;
const REVIVE_THREAT_RANGE: f32 = 20.0;
const REVIVE_INTERACTION_RANGE: f32 = PICKUP_RANGE * 0.8;

const AVOID_ANGLES: [f32; 6] = [0.45, -0.45, 0.9, -0.9, 1.35, -1.35];
const AVOID_PROBE_DIST: f32 = 4.5;
const AVOID_FAN_DIST: f32 = 8.0;
const AVOID_HYSTERESIS_CLEAR: f32 = 5.5;
const AVOID_COMMIT_SECS: f32 = 0.45;
const ROAM_ARRIVE_DIST: f32 = 4.5;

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
        strafe_until: 0.0,
        wander_timer: 0.0,
        last_fire: 0.0,
        last_pickup_try: 0.0,
        last_medkit_try: 0.0,
        next_throw_at: 0.0,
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
        roam_target: None,
        roam_until: 0.0,
        avoid_yaw_offset: 0.0,
        avoid_until: 0.0,
        ignore_loot_pos: None,
        ignore_loot_until: 0.0,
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
    strafe_until: f32,
    wander_timer: f32,
    last_fire: f32,
    last_pickup_try: f32,
    last_medkit_try: f32,
    next_throw_at: f32,
    clock: f32,
    drop_target: Option<Vec2>,
    name_sent: bool,
    /// Last logged objective role (debug aid): 0 none, 1 core, 2 port, 3 escort.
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
    /// Persistent tactical patrol waypoint inside the upcoming safe zone and brief scan hold.
    roam_target: Option<Vec2>,
    roam_until: f32,
    /// Committed obstacle-avoidance yaw offset and expiry (hysteresis prevents wall twitching).
    avoid_yaw_offset: f32,
    avoid_until: f32,
    /// Recently attempted or unreachable loot position temporarily ignored to avoid looping.
    ignore_loot_pos: Option<Vec2>,
    ignore_loot_until: f32,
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
    let mut q: QueryState<(&Player, &NetTransform, &PlayerState, &Loadout, &Health, Option<&Squad>, Option<&GrenadeStock>)> = world.query();
    let me = q
        .iter(world)
        .find(|(p, _, _, _, _, _, _)| p.client_id == my_id)
        .map(|(_, net, state, loadout, health, squad, stock)| (net.pos, net.yaw, net.pitch, *state, *loadout, health.0, valid_squad(squad), stock.copied()));
    let Some((pos, yaw, pitch, state, loadout, hp, my_squad, grenade_stock)) = me else { return };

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
    let loot: Vec<LootItem> = {
        let mut q: QueryState<&LootItem> = world.query();
        q.iter(world).copied().collect()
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
    let power_role = world.resource::<BotState>().idx % 3;
    let near_power = if squads_enabled && power_role != 2 {
        // One rotator anticipates a published spawn; a second squad member will join
        // a nearby contest. Don't send the team into a closed circle for an old pad.
        let round_time = world.query::<&EsportsInfo>().iter(world).next().map_or(0.,|e|e.match_time);
        world.query::<&sotd_shared::power::PowerPad>().iter(world)
            .filter(|p| {
                use sotd_shared::power::PadState::*;
                let live = matches!(p.state, Announced | Available);
                let distance = p.pos.distance(pos);
                (live && distance <= 40. || power_role == 0 && distance <= 175.
                    && (live || p.state != Spent && p.due - round_time <= 45.))
                    && zone.is_none_or(|z| p.pos.xz().distance(z.center) + 2. <= z.radius)
            })
            .min_by(|a,b|a.pos.distance_squared(pos).total_cmp(&b.pos.distance_squared(pos))).map(|p|p.pos.xz())
    } else { None };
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
        let mut bs = world.resource_mut::<BotState>();
        bs.engagement = Engagement::default();
        bs.roam_target = None;
        bs.roam_until = 0.0;
        bs.ignore_loot_pos = None;
        bs.ignore_loot_until = 0.0;
        bs.strafe_until = 0.0;
        bs.next_throw_at = 0.0;
        if state != PlayerState::Downed {
            bs.avoid_yaw_offset = 0.0;
            bs.avoid_until = 0.0;
        }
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
    let mut throw_cmd: Option<ThrowGrenade> = None;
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
            // Steer toward a dispersed drop target inside the upcoming safe zone.
            let mut bs = world.resource_mut::<BotState>();
            if bs.drop_target.is_none() {
                bs.drop_target = Some(bs.rng.in_disk(60.0));
            }
            let target = bs.drop_target.unwrap();
            drop(bs);
            if let Some(z) = zone {
                let t = if z.next_radius > 1.0 {
                    let scale = ((z.next_radius * 0.72) / 60.0).min(1.0);
                    z.next_center + target * scale
                } else if z.center.length() > 1.0 {
                    z.center
                } else {
                    target
                };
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
                    let nav_xz = river_navigate(xz, target_xz);
                    let desired = yaw_toward(xz, nav_xz);
                    let mut bs = world.resource_mut::<BotState>();
                    let BotState { avoid_yaw_offset, avoid_until, .. } = &mut *bs;
                    new_yaw = steer_around_obstacles(map, pos, desired, now, avoid_yaw_offset, avoid_until);
                    move_dir = Vec2::Y;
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

            // Relay/objective layer. Only produces a goal once relays have unlocked in a
            // squad-rules match; `None` everywhere in classic/blitz/snipers. Combat movement
            // takes precedence while a hostile target is acquired, but the pickup logic below
            // uses this either way.
            let objective = if relays_unlocked {
                squad_objective(my_id, my_squad, pos, &others, &cores, &ports)
            } else {
                None
            };

            // Debug aid (SOTD_BOT_DEBUG=1): objective role transitions, so e2e runs can prove
            // the runner/carrier/escort layer activated without any server-side logging.
            if world.resource::<BotCfg>().debug {
                let role = match objective {
                    None => 0u8,
                    Some(Objective::Core(_)) => 1,
                    Some(Objective::Port(_)) => 2,
                    Some(Objective::Escort(_)) => 3,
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
                        Objective::Core(t) | Objective::Port(t) | Objective::Escort(t) => t,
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

            if let Some((_, ally_pos)) = revive_target {
                let ally_xz = Vec2::new(ally_pos.x, ally_pos.z);
                new_pitch = 0.0;
                if pos.distance(ally_pos) <= REVIVE_INTERACTION_RANGE {
                    new_yaw = yaw_toward(xz, ally_xz);
                    interact = true;
                } else {
                    let nav_xz = river_navigate(xz, ally_xz);
                    let desired = yaw_toward(xz, nav_xz);
                    let mut bs = world.resource_mut::<BotState>();
                    let BotState { avoid_yaw_offset, avoid_until, .. } = &mut *bs;
                    new_yaw = steer_around_obstacles(map, pos, desired, now, avoid_yaw_offset, avoid_until);
                    move_dir = Vec2::Y;
                    sprint = pos.distance(ally_pos) > 10.0;
                }
            } else if let Some((_, aim, dist)) = target.filter(|(_,_,dist)|near_power.is_none() || power_role != 0 || *dist < 24.) {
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
                    if mag == 0 && !w.limited() && !loadout.reloading {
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
                // Tactical grenade throw against hostiles at 10–30m (server handles distance-falloff AoE).
                if let Some(stock) = grenade_stock
                    && (10.0..=30.0).contains(&dist)
                    && now >= world.resource::<BotState>().next_throw_at
                    && world.resource::<BotState>().engagement.ready(now, profile.reaction)
                {
                    let prefs = if dist <= 18.0 {
                        [ThrowableKind::Molotov, ThrowableKind::Flashbang, ThrowableKind::Frag]
                    } else {
                        [ThrowableKind::Frag, ThrowableKind::Molotov, ThrowableKind::Flashbang]
                    };
                    if let Some(kind) = prefs.into_iter().find(|&k| stock.count(k) > 0) {
                        let base = (aim - eye).normalize_or_zero();
                        let lift = (dist / 36.0).clamp(0.05, 0.28);
                        let throw_dir = (base + Vec3::Y * lift).normalize_or_zero();
                        if throw_dir.length_squared() > 0.5
                            && raycast_world(map, eye, throw_dir, 4.0).is_none()
                        {
                            throw_cmd = Some(ThrowGrenade { origin: eye, dir: throw_dir, kind });
                            let mut bs = world.resource_mut::<BotState>();
                            bs.next_throw_at = now + bs.rng.range_f32(8.0, 15.0);
                        }
                    }
                }
                // Hold each combat strafe direction smoothly for 1.2–2.8s instead of jittering.
                let strafe_sign = {
                    let mut bs = world.resource_mut::<BotState>();
                    if bs.strafe != -1.0 && bs.strafe != 1.0 {
                        bs.strafe = if bs.rng.chance(0.5) { 1.0 } else { -1.0 };
                    }
                    if now >= bs.strafe_until {
                        bs.strafe = -bs.strafe;
                        bs.strafe_until = now + bs.rng.range_f32(1.2, 2.8);
                    } else {
                        let right = Vec3::new(new_yaw.cos(), 0.0, -new_yaw.sin());
                        let probe = pos + Vec3::Y * 0.9;
                        let cur_dir = right * bs.strafe;
                        if raycast_world(map, probe, cur_dir, 1.8).is_some()
                            && raycast_world(map, probe, -cur_dir, 2.5).is_none()
                        {
                            bs.strafe = -bs.strafe;
                            bs.strafe_until = now + bs.rng.range_f32(1.2, 2.8);
                        }
                    }
                    bs.stuck_ref_pos = xz;
                    bs.stuck_ref_time = now;
                    bs.strafe
                };
                // If outside the current zone while fighting, sprint/move directly toward
                // `z.next_center` while returning fire instead of strafing into the storm.
                let (combat_move, combat_sprint) =
                    combat_move_input(xz, new_yaw, dist, strafe_sign, zone.as_ref());
                move_dir = combat_move;
                sprint = combat_sprint;
            } else {
                // Out-of-combat tactical reload when half-empty.
                let slot = loadout.active as usize;
                if let Some(w) = loadout.active_weapon() {
                    let stats = w.stats_for_mode(squads_enabled);
                    if !w.limited()
                        && !loadout.reloading
                        && loadout.reserve > 0
                        && loadout.mags[slot] < stats.mag / 2
                    {
                        want_reload = true;
                    }
                }

                // Move: proactive zone rotation, power pads, squad objectives, needed safe loot,
                // or persistent tactical patrol waypoints inside the upcoming safe zone.
                let safe_center = zone.map(|z| z.next_center).unwrap_or(Vec2::ZERO);
                let safe_radius = zone.map(|z| z.next_radius).unwrap_or(120.0);
                let rotate_zone = zone.as_ref().is_some_and(|z| needs_zone_rotation(xz, z));
                let (ignore_pos, ignore_until) = {
                    let bs = world.resource::<BotState>();
                    (bs.ignore_loot_pos, bs.ignore_loot_until)
                };
                let near_loot = select_loot_target(
                    pos,
                    &loadout,
                    &loot,
                    zone.as_ref(),
                    now,
                    ignore_pos,
                    ignore_until,
                );

                #[derive(Clone, Copy, PartialEq, Eq)]
                enum NavKind {
                    Zone,
                    Power,
                    Objective,
                    Loot,
                    Roam,
                }

                // (goal, sprint, hold radius, kind): hold radius > 0 stops the bot cleanly so
                // channels/pickups/patrols never overshoot and run in circles.
                let safe_goal = |t: Vec2| zone.as_ref().is_none_or(|z| !needs_zone_rotation(t, z));
                let safe_objective = objective.filter(|obj| match *obj {
                    Objective::Core(t) | Objective::Port(t) | Objective::Escort(t) => safe_goal(t),
                });
                let (target_xz, goal_sprint, hold, nav_kind, roam_holding) = if rotate_zone {
                    // Survival first: proactively rotate into `z.next_center` before the storm hits.
                    let hold = if safe_radius < 12.0 { 3.0 } else { 0.0 };
                    (safe_center, true, hold, NavKind::Zone, false)
                } else if let Some(p) = near_power
                    .filter(|&p| safe_goal(p) && !matches!(objective, Some(Objective::Port(_))))
                {
                    (p, true, 0.6, NavKind::Power, false)
                } else if let Some(obj) = safe_objective {
                    match obj {
                        Objective::Core(t) | Objective::Port(t) => {
                            let d = xz.distance(t);
                            (t, d > 14.0, 1.8, NavKind::Objective, false)
                        }
                        Objective::Escort(t) => {
                            let d = xz.distance(t);
                            (t, d > 12.0, 7.0, NavKind::Objective, false)
                        }
                    }
                } else if let Some(lxz) = near_loot {
                    (lxz, true, 1.2, NavKind::Loot, false)
                } else {
                    // Persistent tactical patrol inside `z.next_center` (`next_radius * 0.72`).
                    let (wp, holding) = {
                        let mut bs = world.resource_mut::<BotState>();
                        let max_valid_r = (safe_radius * 0.80).max(ROAM_ARRIVE_DIST);
                        let invalid = bs.roam_target.is_none_or(|t| t.distance(safe_center) > max_valid_r);
                        let hold_done = bs.roam_until > 0.0 && now >= bs.roam_until;
                        if invalid || hold_done {
                            let next_wp = pick_roam_waypoint(map, xz, safe_center, safe_radius, &mut bs.rng);
                            bs.roam_target = Some(next_wp);
                            bs.roam_until = 0.0;
                        }
                        let wp = bs.roam_target.unwrap();
                        let dist_to_wp = xz.distance(wp);
                        if dist_to_wp <= ROAM_ARRIVE_DIST {
                            if bs.roam_until <= 0.0 {
                                bs.roam_until = now + bs.rng.range_f32(2.5, 4.5);
                            }
                            (wp, true)
                        } else {
                            if bs.roam_until > 0.0 && dist_to_wp > ROAM_ARRIVE_DIST + 1.5 {
                                bs.roam_until = 0.0;
                            }
                            (wp, bs.roam_until > 0.0 && now < bs.roam_until)
                        }
                    };
                    let d = xz.distance(wp);
                    (wp, d > 14.0, ROAM_ARRIVE_DIST, NavKind::Roam, holding)
                };

                new_pitch = 0.0;
                let holding = roam_holding || (hold > 0.0 && xz.distance(target_xz) <= hold);
                if holding {
                    move_dir = Vec2::ZERO;
                    sprint = false;
                    {
                        let mut bs = world.resource_mut::<BotState>();
                        bs.stuck_ref_pos = xz;
                        bs.stuck_ref_time = now;
                        bs.avoid_yaw_offset = 0.0;
                        bs.avoid_until = 0.0;
                    }
                    if matches!(nav_kind, NavKind::Roam | NavKind::Zone) {
                        // Scan smoothly around the horizon while holding a patrol/final point.
                        let bot_idx = world.resource::<BotState>().idx;
                        let base = if xz.distance(safe_center) > 2.0 {
                            yaw_toward(xz, safe_center)
                        } else {
                            (bot_idx as f32) * 1.1
                        };
                        let scan_target = base + (now * 1.1 + bot_idx as f32 * 1.7).sin() * 1.15;
                        new_yaw = turn_toward(yaw, scan_target, 2.2 * TICK_DT);
                    } else {
                        new_yaw = yaw_toward(xz, target_xz);
                    }
                } else {
                    let nav_xz = river_navigate(xz, target_xz);
                    let desired_yaw = yaw_toward(xz, nav_xz);
                    move_dir = Vec2::new(0.0, 1.0);
                    sprint = goal_sprint;

                    // Stuck recovery. River banks (invisible to the probe raycast) and obstacle
                    // corners can wedge movement in an equilibrium. Detect windows with clear
                    // intent to move but < 1m progress and slide cleanly in a consistent direction.
                    let in_stuck = {
                        let mut bs = world.resource_mut::<BotState>();
                        let clock = bs.clock;
                        let elapsed = clock - bs.stuck_ref_time;
                        if elapsed > 2.0 {
                            bs.stuck_ref_pos = xz;
                            bs.stuck_ref_time = clock;
                        } else if elapsed >= 1.2 {
                            if xz.distance(bs.stuck_ref_pos) < 1.0 && clock >= bs.stuck_until {
                                bs.stuck_until = clock + 0.9;
                                if bs.rng.chance(0.25) {
                                    bs.stuck_sign = -bs.stuck_sign;
                                }
                                if nav_kind == NavKind::Loot {
                                    bs.ignore_loot_pos = Some(target_xz);
                                    bs.ignore_loot_until = clock + 10.0;
                                } else if nav_kind == NavKind::Roam {
                                    bs.roam_target = None;
                                    bs.roam_until = 0.0;
                                }
                            }
                            bs.stuck_ref_pos = xz;
                            bs.stuck_ref_time = clock;
                        }
                        if clock < bs.stuck_until {
                            new_yaw = desired_yaw + bs.stuck_sign * 1.4;
                            sprint = true;
                            if bs.rng.chance(0.04) {
                                jump = true;
                            }
                            true
                        } else {
                            false
                        }
                    };
                    if !in_stuck {
                        let mut bs = world.resource_mut::<BotState>();
                        let BotState { avoid_yaw_offset, avoid_until, .. } = &mut *bs;
                        new_yaw = steer_around_obstacles(
                            map,
                            pos,
                            desired_yaw,
                            now,
                            avoid_yaw_offset,
                            avoid_until,
                        );
                    }
                }
            }

            // Pickup. Besides loot, objective runners prods cores and carriers prod ports:
            // extraction/deposit channels are keyed off the interact event. Never fires for
            // objectives in standard modes (objective is always None there).
            if revive_target.is_none() && now - world.resource::<BotState>().last_pickup_try > 0.5 {
                let near_objective = matches!(objective, Some(Objective::Core(t) | Objective::Port(t)) if xz.distance(t) < PICKUP_RANGE * 1.5);
                // A pad can displace a gun right at our feet. Don't instantly swap it back
                // while holding a loaded power weapon and a full second slot.
                let guard_power = loadout.slots.iter().all(Option::is_some)
                    && loadout.active_weapon().is_some_and(|w| w.limited())
                    && loadout.mags[loadout.active as usize] > 0;
                let (ignore_pos, ignore_until) = {
                    let bs = world.resource::<BotState>();
                    (bs.ignore_loot_pos, bs.ignore_loot_until)
                };
                let pickup_loot = if !guard_power {
                    loot.iter()
                        .filter(|l| {
                            let is_loaded_power = matches!(l.kind, LootKind::Weapon(w, mag) if w.limited() && mag > 0);
                            (needs_loot(&loadout) && wants_loot_item(&loadout, l.kind)) || is_loaded_power
                        })
                        .filter(|l| l.pos.distance(pos) < PICKUP_RANGE * 0.9)
                        .map(|l| Vec2::new(l.pos.x, l.pos.z))
                        .find(|&lxz| !is_loot_ignored(lxz, now, ignore_pos, ignore_until))
                } else {
                    None
                };
                if near_objective || pickup_loot.is_some() {
                    want_pickup = true;
                    let mut bs = world.resource_mut::<BotState>();
                    bs.last_pickup_try = now;
                    if !near_objective && let Some(lxz) = pickup_loot {
                        bs.ignore_loot_pos = Some(lxz);
                        bs.ignore_loot_until = now + 8.0;
                    }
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
    let input = PlayerInput { seq, move_dir, yaw: new_yaw, pitch: new_pitch, sprint, jump, interact, slide: false };
    let connected = world.resource::<RenetClient>().is_connected();
    if !connected {
        return;
    }
    world.commands().client_trigger(input);
    if state == PlayerState::Alive {
        if let Some(fire) = fire_cmd {
            world.commands().client_trigger(fire);
        }
        if let Some(throw) = throw_cmd {
            world.commands().client_trigger(throw);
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
    if matches!(state, PlayerState::Alive) {
        let prefer = (0..2).find(|&i|loadout.slots[i].is_some_and(|w|w.limited()) && loadout.mags[i]>0)
            .or_else(|| (0..2).find(|&i|loadout.slots[i] == Some(WeaponKind::TacticalDmr)
                && (loadout.mags[i] > 0 || loadout.reserve > 0)))
            .or_else(|| (0..2).find(|&i|loadout.slots[i].is_some_and(|w|!w.limited())
                && (loadout.mags[i] > 0 || loadout.reserve > 0)))
            .or_else(|| (0..2).find(|&i|loadout.slots[i].is_some_and(|w|!w.limited())));
        if let Some(i) = prefer && i != loadout.active as usize { world.commands().client_trigger(SwitchWeapon(i as u8)); }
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
    let r = from.length();
    if r >= RIVER_INNER - 1.0 && r <= RIVER_OUTER + 1.0 {
        let exit_r = if to.length() < RIVER_INNER { RIVER_INNER - 2.5 } else { RIVER_OUTER + 2.5 };
        if from.y.abs() <= BRIDGE_HALF_WIDTH {
            return Vec2::new(from.x.signum() * exit_r, 0.0);
        }
        if from.x.abs() <= BRIDGE_HALF_WIDTH {
            return Vec2::new(0.0, from.y.signum() * exit_r);
        }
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

fn wrap_angle(a: f32) -> f32 {
    let mut x = (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    if x < -std::f32::consts::PI {
        x += std::f32::consts::TAU;
    }
    x
}

fn turn_toward(current: f32, target: f32, max_step: f32) -> f32 {
    let delta = wrap_angle(target - current);
    current + delta.clamp(-max_step, max_step)
}

/// True when the bot should proactively rotate into `z.next_center` (checks BOTH the current
/// circle and the upcoming safe circle so bots never get caught by the storm).
fn needs_zone_rotation(xz: Vec2, z: &ZoneInfo) -> bool {
    let outside_current = xz.distance(z.center) > z.radius * 0.92;
    let outside_next = xz.distance(z.next_center) > z.next_radius * 0.85;
    outside_current || (outside_next && (z.shrinking || z.timer < 22.0))
}

/// Convert a desired world XZ direction into local `(right, forward)` `PlayerInput::move_dir`
/// coordinates for a bot currently facing `yaw`.
fn world_dir_to_local_move(world_dir: Vec2, yaw: f32) -> Vec2 {
    let d = world_dir.normalize_or_zero();
    let f = Vec2::new(-yaw.sin(), -yaw.cos());
    let r = Vec2::new(yaw.cos(), -yaw.sin());
    Vec2::new(d.dot(r), d.dot(f))
}

/// Combat movement vector and sprint flag while aiming at a target. When outside the current
/// safe zone (`> z.radius * 0.95`), moves directly toward `z.next_center` while sprinting so
/// bots fight their way out of the storm instead of strafing deeper into it.
fn combat_move_input(
    xz: Vec2,
    aim_yaw: f32,
    target_dist: f32,
    strafe_sign: f32,
    zone: Option<&ZoneInfo>,
) -> (Vec2, bool) {
    if let Some(z) = zone {
        let dist_cur = xz.distance(z.center);
        if dist_cur > z.radius * 0.95 {
            let safe_nav = river_navigate(xz, z.next_center);
            let to_safe = (safe_nav - xz).normalize_or_zero();
            if to_safe.length_squared() > 1e-4 {
                return (world_dir_to_local_move(to_safe, aim_yaw), true);
            }
        } else if z.shrinking
            && dist_cur > z.radius * 0.85
            && xz.distance(z.next_center) > z.next_radius * 0.90
        {
            let safe_nav = river_navigate(xz, z.next_center);
            let to_safe = (safe_nav - xz).normalize_or_zero();
            if to_safe.length_squared() > 1e-4 {
                let strafe_world = Vec2::new(aim_yaw.cos(), -aim_yaw.sin()) * strafe_sign;
                let blended = (to_safe * 0.75 + strafe_world * 0.25).normalize_or_zero();
                return (world_dir_to_local_move(blended, aim_yaw), true);
            }
        }
    }
    let forward = if target_dist < 7.0 {
        -0.2
    } else if target_dist > 18.0 {
        0.35
    } else {
        0.1
    };
    (Vec2::new(strafe_sign, forward).normalize_or_zero(), false)
}

fn needs_loot(loadout: &Loadout) -> bool {
    loadout.slots.iter().any(Option::is_none) || loadout.reserve < 45 || loadout.medkits < 2
}

fn wants_loot_item(loadout: &Loadout, kind: LootKind) -> bool {
    match kind {
        LootKind::Weapon(w, mag) => {
            if w.limited() && mag == 0 {
                false
            } else {
                loadout.slots.iter().any(Option::is_none)
                    || (w.limited() && mag > 0 && !loadout.active_weapon().is_some_and(|cur| cur.limited()))
            }
        }
        LootKind::Ammo(_) => loadout.reserve < 45,
        LootKind::Medkit => loadout.medkits < 2,
    }
}

fn is_loot_ignored(loot_xz: Vec2, now: f32, ignore_pos: Option<Vec2>, ignore_until: f32) -> bool {
    now < ignore_until && ignore_pos.is_some_and(|p| p.distance(loot_xz) < 3.5)
}

/// Choose the nearest nearby loot item only if:
/// (a) it lies inside the upcoming safe zone (`next_center`, `next_radius * 0.92`),
/// (b) the bot actually needs loot, and
/// (c) it is not the same loot spot recently attempted / failed (`ignore_loot_pos`).
fn select_loot_target(
    pos: Vec3,
    loadout: &Loadout,
    loot: &[LootItem],
    zone: Option<&ZoneInfo>,
    now: f32,
    ignore_pos: Option<Vec2>,
    ignore_until: f32,
) -> Option<Vec2> {
    if !needs_loot(loadout) {
        return None;
    }
    loot.iter()
        .filter(|item| wants_loot_item(loadout, item.kind))
        .filter(|item| item.pos.distance(pos) < 60.0)
        .filter(|item| {
            let lxz = Vec2::new(item.pos.x, item.pos.z);
            zone.is_none_or(|z| {
                let max_r = if z.shrinking || z.timer < 22.0 {
                    z.next_radius * 0.82
                } else {
                    z.next_radius * 0.92
                };
                lxz.distance(z.next_center) <= max_r
            }) && !is_loot_ignored(lxz, now, ignore_pos, ignore_until)
        })
        .min_by(|a, b| a.pos.distance_squared(pos).total_cmp(&b.pos.distance_squared(pos)))
        .map(|item| Vec2::new(item.pos.x, item.pos.z))
}

/// Pick a clean open tactical patrol waypoint inside `safe_center` (`safe_radius * 0.72`).
fn pick_roam_waypoint(
    map: &WorldMap,
    xz: Vec2,
    safe_center: Vec2,
    safe_radius: f32,
    rng: &mut SplitMix64,
) -> Vec2 {
    let roam_r = (safe_radius * 0.72).min(MAP_HALF - 15.0).max(0.0);
    let lim = MAP_HALF - 2.0;
    if roam_r < 3.0 {
        return Vec2::new(safe_center.x.clamp(-lim, lim), safe_center.y.clamp(-lim, lim));
    }
    let min_step = (roam_r * 0.4).clamp(10.0, 28.0);
    let max_step = (roam_r * 1.4).max(85.0);
    let clear = PLAYER_RADIUS + 1.2;
    let mut fallback: Option<Vec2> = None;
    for _ in 0..24 {
        let cand = safe_center + rng.in_disk(roam_r);
        if !map.is_open_spot(cand, clear) {
            continue;
        }
        if fallback.is_none() {
            fallback = Some(cand);
        }
        let d = xz.distance(cand);
        if d >= min_step && d <= max_step {
            return cand;
        }
    }
    if let Some(p) = fallback {
        return p;
    }
    for _ in 0..16 {
        let cand = safe_center + rng.in_disk(roam_r);
        if map.is_open_spot(cand, PLAYER_RADIUS + 0.4) {
            return cand;
        }
    }
    Vec2::new(safe_center.x.clamp(-lim, lim), safe_center.y.clamp(-lim, lim))
}

fn ray_clearance(map: &WorldMap, origin: Vec3, yaw: f32, max_dist: f32) -> f32 {
    let dir = Vec3::new(-yaw.sin(), 0.0, -yaw.cos());
    raycast_world(map, origin, dir, max_dist).map(|h| h.dist).unwrap_or(max_dist)
}

/// Multi-angle ray-fan obstacle steering with commitment (`AVOID_COMMIT_SECS`) and side
/// hysteresis so bots curve smoothly around walls/buildings instead of twitching left-right.
fn steer_around_obstacles(
    map: &WorldMap,
    pos: Vec3,
    desired_yaw: f32,
    now: f32,
    avoid_yaw_offset: &mut f32,
    avoid_until: &mut f32,
) -> f32 {
    let probe = pos + Vec3::Y * 0.9;

    if now < *avoid_until && avoid_yaw_offset.abs() > 1e-3 {
        let cur_clear = ray_clearance(map, probe, desired_yaw + *avoid_yaw_offset, AVOID_PROBE_DIST);
        if cur_clear >= 1.5 {
            return desired_yaw + *avoid_yaw_offset;
        }
    }

    let straight_limit = if avoid_yaw_offset.abs() > 1e-3 {
        AVOID_HYSTERESIS_CLEAR
    } else {
        AVOID_PROBE_DIST
    };
    if ray_clearance(map, probe, desired_yaw, straight_limit) >= straight_limit {
        *avoid_yaw_offset = 0.0;
        *avoid_until = 0.0;
        return desired_yaw;
    }

    let prev_sign = if avoid_yaw_offset.abs() > 1e-3 {
        avoid_yaw_offset.signum()
    } else {
        0.0
    };
    let mut best_offset = AVOID_ANGLES[0];
    let mut best_score = f32::NEG_INFINITY;
    let mut best_clear = 0.0f32;
    for offset in AVOID_ANGLES {
        let clear = ray_clearance(map, probe, desired_yaw + offset, AVOID_FAN_DIST);
        let hysteresis = if prev_sign != 0.0 && offset.signum() == prev_sign {
            1.5
        } else {
            0.0
        };
        let score = clear - offset.abs() * 1.1 + hysteresis;
        if score > best_score {
            best_score = score;
            best_offset = offset;
            best_clear = clear;
        }
    }
    if best_clear < 1.2 {
        best_offset = if prev_sign != 0.0 { prev_sign * 1.8 } else { 1.8 };
    }
    *avoid_yaw_offset = best_offset;
    *avoid_until = now + AVOID_COMMIT_SECS;
    desired_yaw + *avoid_yaw_offset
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
}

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
    fn proactive_zone_rotation_and_storm_combat_bias() {
        let mut z = ZoneInfo {
            center: Vec2::ZERO,
            radius: 200.0,
            next_center: Vec2::new(60.0, 0.0),
            next_radius: 100.0,
            phase: 1,
            timer: 40.0,
            shrinking: false,
            dps: 2.5,
        };
        // Inside next_center * 0.85 (dist 20 <= 85) and inside current * 0.92: no rotation needed.
        let safe_pos = Vec2::new(80.0, 0.0);
        assert!(!needs_zone_rotation(safe_pos, &z));

        // Outside next_center * 0.85 (dist 100 > 85) but inside current * 0.92 (dist 40 <= 184)
        // with plenty of wait time left: hold off rotating yet.
        let edge_pos = Vec2::new(-40.0, 0.0);
        assert!(!needs_zone_rotation(edge_pos, &z));

        // Once timer drops below 22s, proactively rotate into next_center before shrinking starts.
        z.timer = 20.0;
        assert!(needs_zone_rotation(edge_pos, &z));

        // Or whenever the zone is actively shrinking.
        z.timer = 50.0;
        z.shrinking = true;
        assert!(needs_zone_rotation(edge_pos, &z));

        // Or whenever already outside current radius * 0.92, regardless of timer.
        z.shrinking = false;
        z.timer = 60.0;
        let near_storm = Vec2::new(-190.0, 0.0);
        assert!(needs_zone_rotation(near_storm, &z));

        // Combat movement while outside current radius * 0.95 biases directly toward next_center
        // and sprints, even while aiming perpendicular to safety.
        let storm_pos = Vec2::new(-195.0, 0.0);
        let aim_yaw = 0.0; // looking -Z while next_center is due +X
        let (md, sprint) = combat_move_input(storm_pos, aim_yaw, 25.0, -1.0, Some(&z));
        assert!(sprint, "must sprint when fighting outside the zone");
        let f = sotd_shared::movement::yaw_forward(aim_yaw);
        let r = sotd_shared::movement::yaw_right(aim_yaw);
        let wish_xz = Vec2::new(r.x, r.z) * md.x + Vec2::new(f.x, f.z) * md.y;
        let to_safe = (river_navigate(storm_pos, z.next_center) - storm_pos).normalize();
        assert!(
            wish_xz.normalize().dot(to_safe) > 0.98,
            "combat wish dir {wish_xz:?} should align toward safe zone {to_safe:?}"
        );

        // Comfortably inside safe zone: normal non-sprinting lateral strafe.
        let (_, safe_sprint) = combat_move_input(safe_pos, aim_yaw, 15.0, 1.0, Some(&z));
        assert!(!safe_sprint);
    }

    #[test]
    fn anti_oscillation_steering_commits_smoothly_around_wall() {
        use sotd_shared::map::{Biome, Obstacle, ObstacleKind, Shape};
        use sotd_shared::movement::{MoveState, step_player};

        // Wall blocking -Z at z = -3.0; extends 8m left (-X) and only 2m right (+X),
        // so the right side (-yaw offset) is clearly shorter/opener.
        let wall = Obstacle {
            shape: Shape::Box {
                center: Vec3::new(-3.0, 1.5, -3.0),
                half: Vec3::new(5.0, 1.5, 0.5),
            },
            kind: ObstacleKind::Wall,
            biome: Biome::Loop,
        };
        let map = WorldMap::from_obstacles(42, vec![wall], Vec::new());

        let mut move_state = MoveState { pos: Vec3::new(0.0, 0.0, 0.0), vel_y: 0.0, grounded: true, ..Default::default() };
        let goal = Vec2::new(0.0, -25.0);
        let mut avoid_offset = 0.0f32;
        let mut avoid_until = 0.0f32;
        let mut now = 0.0f32;

        // First tick detects wall ahead and picks the clearer right side (negative yaw offset).
        let desired0 = yaw_toward(Vec2::new(move_state.pos.x, move_state.pos.z), goal);
        let yaw0 = steer_around_obstacles(&map, move_state.pos, desired0, now, &mut avoid_offset, &mut avoid_until);
        assert!(avoid_offset < 0.0, "expected negative yaw offset toward shorter right edge, got {avoid_offset}");
        assert!((avoid_until - AVOID_COMMIT_SECS).abs() < 1e-4);
        let initial_sign = avoid_offset.signum();
        assert!((yaw0 - (desired0 + avoid_offset)).abs() < 1e-5);

        // Step across 30 ticks (1.0s): during the 0.45s commitment window offset must never
        // flip sign, and the bot must actually make forward progress past the wall instead
        // of twitching in place.
        let mut sign_flips = 0u32;
        let mut prev_sign = initial_sign;
        for step in 0..45 {
            now = step as f32 * TICK_DT;
            let xz = Vec2::new(move_state.pos.x, move_state.pos.z);
            let desired = yaw_toward(xz, goal);
            let steered = steer_around_obstacles(&map, move_state.pos, desired, now, &mut avoid_offset, &mut avoid_until);
            if avoid_offset.abs() > 1e-3 {
                let s = avoid_offset.signum();
                if s != prev_sign {
                    sign_flips += 1;
                    prev_sign = s;
                }
                if now < AVOID_COMMIT_SECS - 1e-4 {
                    assert_eq!(s, initial_sign, "flipped side inside 0.45s commit window at t={now}");
                }
            }
            let input = PlayerInput {
                seq: step as u32,
                move_dir: Vec2::Y,
                yaw: steered,
                pitch: 0.0,
                sprint: true,
                jump: false,
                interact: false,
                slide: false,
            };
            step_player(&mut move_state, &input, TICK_DT, &map);
        }
        assert_eq!(sign_flips, 0, "steering should never twitch left-right around a wall");
        assert!(move_state.pos.z < -6.0, "bot should clear past wall at z=-3, ended at {:?}", move_state.pos);
        assert_eq!(avoid_offset, 0.0, "avoidance offset should release once clear past wall");
    }

    #[test]
    fn loot_selection_and_roam_waypoint_respect_safe_zone() {
        let z = ZoneInfo {
            center: Vec2::ZERO,
            radius: 200.0,
            next_center: Vec2::new(40.0, 0.0),
            next_radius: 100.0,
            phase: 1,
            timer: 30.0,
            shrinking: false,
            dps: 2.5,
        };
        let full_loadout = Loadout {
            slots: [Some(WeaponKind::Rifle), Some(WeaponKind::Smg)],
            mags: [30, 25],
            active: 0,
            reserve: 90,
            medkits: 2,
            reloading: false,
        };
        let needy_loadout = Loadout {
            slots: [Some(WeaponKind::Pistol), None],
            mags: [6, 0],
            active: 0,
            reserve: 20,
            medkits: 0,
            reloading: false,
        };
        let safe_weapon = LootItem {
            kind: LootKind::Weapon(WeaponKind::Rifle, 30),
            pos: Vec3::new(30.0, 0.0, 0.0), // dist 10 from next_center (<= 92)
        };
        let unsafe_weapon = LootItem {
            kind: LootKind::Weapon(WeaponKind::Rifle, 30),
            pos: Vec3::new(-60.0, 0.0, 0.0), // dist 100 from next_center (> 92)
        };
        let pos = Vec3::new(10.0, 0.0, 0.0);

        // Full loadout ignores floor loot.
        assert!(select_loot_target(pos, &full_loadout, &[safe_weapon], Some(&z), 5.0, None, 0.0).is_none());
        // Loot outside next_center * 0.92 is ignored even when needy.
        assert!(select_loot_target(pos, &needy_loadout, &[unsafe_weapon], Some(&z), 5.0, None, 0.0).is_none());
        // Loot in the 0.85..0.92 ring is skipped once the zone is shrinking so bots never
        // ping-pong across the 0.85 proactive rotation boundary.
        let rim_weapon = LootItem {
            kind: LootKind::Weapon(WeaponKind::Rifle, 30),
            pos: Vec3::new(-48.0, 0.0, 0.0), // dist 88 from next_center (0.88 * next_radius)
        };
        let mut z_shrink = z;
        z_shrink.shrinking = true;
        assert!(select_loot_target(Vec3::new(-30.0, 0.0, 0.0), &needy_loadout, &[rim_weapon], Some(&z), 5.0, None, 0.0).is_some());
        assert!(select_loot_target(Vec3::new(-30.0, 0.0, 0.0), &needy_loadout, &[rim_weapon], Some(&z_shrink), 5.0, None, 0.0).is_none());
        // Safe needed loot is chosen unless recently ignored.
        assert!(select_loot_target(pos, &needy_loadout, &[safe_weapon], Some(&z), 5.0, None, 0.0).is_some());
        assert!(
            select_loot_target(pos, &needy_loadout, &[safe_weapon], Some(&z), 5.0, Some(Vec2::new(30.0, 0.0)), 12.0)
                .is_none()
        );
        assert!(
            select_loot_target(pos, &needy_loadout, &[safe_weapon], Some(&z), 13.0, Some(Vec2::new(30.0, 0.0)), 12.0)
                .is_some()
        );

        // Roam waypoints stay open and inside next_center * 0.72.
        let map = WorldMap::generate(7);
        let mut rng = SplitMix64::new(99);
        for _ in 0..20 {
            let wp = pick_roam_waypoint(&map, Vec2::new(40.0, 0.0), z.next_center, z.next_radius, &mut rng);
            assert!(
                wp.distance(z.next_center) <= z.next_radius * 0.72 + 1e-3,
                "roam waypoint {wp:?} exceeded next_radius * 0.72"
            );
            assert!(map.is_open_spot(wp, PLAYER_RADIUS + 0.4), "roam waypoint {wp:?} not open");
        }
    }
}
