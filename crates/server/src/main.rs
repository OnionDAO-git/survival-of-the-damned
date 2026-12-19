//! Headless authoritative server for Survival of the Damned.

use std::{
    collections::HashMap,
    net::{Ipv4Addr, SocketAddr},
    time::SystemTime,
};

use bevy::{app::ScheduleRunnerPlugin, prelude::*};
use bevy_replicon::prelude::*;
use bevy_replicon::shared::backend::connected_client::NetworkId;
use bevy_replicon_renet2::{
    RenetChannelsExt, RepliconRenetPlugins,
    netcode::{NetcodeServerTransport, ServerAuthentication, ServerSetupConfig, WebSocketAcceptor, WebSocketServer, WebSocketServerConfig},
    renet2::{ConnectionConfig, RenetServer},
};
use sotd_shared::{
    combat::{raycast_player, raycast_world},
    consts::*,
    map::WorldMap,
    movement::{MoveState, PlayerInput, step_drop, step_player},
    protocol::*,
    rng::SplitMix64,
    weapons::WeaponKind,
    zone::{ZONE_START_RADIUS, ZoneState},
};

fn main() {
    let port: u16 = env_var("SOTD_PORT", DEFAULT_PORT);
    let min_players: u8 = env_var("SOTD_MIN_PLAYERS", 2);
    let lobby_countdown: f32 = env_var("SOTD_LOBBY_COUNTDOWN", 20.0);
    let zone_speed: f32 = env_var("SOTD_ZONE_SPEED", 1.0);
    let seed: u64 = std::env::var("SOTD_SEED").ok().and_then(|v| v.parse().ok()).unwrap_or_else(|| {
        SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0x5EED)
    });

    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins.set(ScheduleRunnerPlugin::run_loop(std::time::Duration::from_secs_f64(1.0 / 60.0))),
        bevy::log::LogPlugin::default(),
        bevy::state::app::StatesPlugin,
        RepliconPlugins,
        RepliconRenetPlugins,
        ProtocolPlugin,
    ))
    .insert_resource(Time::<Fixed>::from_hz(TICK_HZ))
    .insert_resource(ServerCfg { port, min_players, lobby_countdown, zone_speed, seed })
    .insert_resource(TokioRt(tokio::runtime::Runtime::new().expect("tokio runtime")))
    .insert_resource(MatchState::default())
    .insert_resource(InputInbox::default())
    .insert_resource(FireInbox::default())
    .insert_resource(SimClock::default())
    .insert_resource(ServerRng(SplitMix64::new(seed ^ 0x5EED_5EED)))
    .add_systems(Startup, setup)
    .add_systems(FixedUpdate, (tick_sim, tick_match).chain())
    .add_systems(PreUpdate, (connect_clients, disconnect_clients))
    .add_observer(on_input)
    .add_observer(on_set_name)
    .add_observer(on_fire)
    .add_observer(on_reload)
    .add_observer(on_pickup)
    .add_observer(on_switch_weapon)
    .add_observer(on_use_medkit)
    .add_observer(on_watch)
    .run();
}

fn env_var<T: std::str::FromStr>(name: &str, default: T) -> T {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}

#[derive(Resource)]
struct TokioRt(tokio::runtime::Runtime);

#[derive(Resource)]
struct ServerCfg {
    port: u16,
    min_players: u8,
    lobby_countdown: f32,
    zone_speed: f32,
    seed: u64,
}

#[derive(Resource, Default)]
struct SimClock {
    now: f32,
}

#[derive(Resource)]
struct ServerRng(SplitMix64);

#[derive(Resource, Default)]
struct MatchState {
    zone: Option<ZoneState>,
    last_zone_phase: u8,
    match_num: u64,
}

/// client entity -> pending inputs (they arrive unordered).
#[derive(Resource, Default)]
struct InputInbox(HashMap<Entity, Vec<PlayerInput>>);

/// Fire events are processed inside the fixed tick (observers cannot be exclusive systems).
#[derive(Resource, Default)]
struct FireInbox(Vec<(ClientId, Fire)>);

/// Marks passive viewers: never reset into the Lobby or spawned into matches.
#[derive(Component)]
struct Watcher;

/// Server-only per-player simulation data.
#[derive(Component)]
struct Sim {
    client_entity: Entity,
    last_shot: f32,
    reload_end: Option<f32>,
    medkit_ready_at: f32,
}

type PlayerQ = (
    Entity,
    &'static Sim,
    &'static Player,
    &'static mut NetTransform,
    &'static mut Health,
    &'static mut PlayerState,
    &'static mut Loadout,
    &'static mut Kills,
);

fn setup(mut commands: Commands, cfg: Res<ServerCfg>, rt: Res<TokioRt>, channels: Res<RepliconChannels>, mut rng: ResMut<ServerRng>) {
    let server = RenetServer::new(ConnectionConfig::from_channels(channels.server_configs(), channels.client_configs()));
    let current_time = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap();
    // Bind address: loopback for local dev (clients reach us through the trunk /ws proxy),
    // 0.0.0.0 in containers (Dockerfile.server sets SOTD_BIND_IP=0.0.0.0).
    let public_addr = SocketAddr::new(env_var("SOTD_BIND_IP", Ipv4Addr::LOCALHOST).into(), cfg.port);
    let mut ws_config = WebSocketServerConfig::new(public_addr, MAX_CLIENTS);
    // Behind a TLS-terminating proxy (caddy in dev, platform edge in prod) clients connect with
    // wss:// and the wasm netcode client encrypts packets; without this the server can't decode them.
    if std::env::var("SOTD_TLS_PROXY").ok().as_deref() == Some("1") {
        ws_config.acceptor = WebSocketAcceptor::Plain { has_tls_proxy: true };
        info!("TLS proxy mode: expecting encrypted netcode packets (wss clients)");
    }
    let socket = WebSocketServer::new(ws_config, rt.0.handle().clone()).expect("websocket server bind");
    let server_config = ServerSetupConfig {
        current_time,
        max_token_lifetime: 60,
        max_clients: MAX_CLIENTS,
        protocol_id: PROTOCOL_ID,
        authentication: ServerAuthentication::Unsecure,
        socket_addresses: vec![vec![public_addr]],
    };
    let transport = NetcodeServerTransport::new(server_config, socket).expect("netcode transport");
    commands.insert_resource(server);
    commands.insert_resource(transport);
    info!("sotd-server listening on ws://{}:{} (seed {})", public_addr.ip(), cfg.port, cfg.seed);

    // Generate the map deterministically; it is constant for the process lifetime.
    let map = WorldMap::generate(cfg.seed);
    info!("map generated: {} obstacles, {} landmarks", map.obstacles.len(), map.landmarks.len());
    let _ = &mut rng.0;
    commands.insert_resource(map);

    commands.spawn(MatchInfo {
        phase: MatchPhase::Lobby { countdown: None, min_players: cfg.min_players },
        alive: 0,
        total: 0,
        seed: cfg.seed,
    });
    commands.spawn(ZoneInfo { radius: ZONE_START_RADIUS, ..default() });
}

// ---------- connection lifecycle ----------

fn lobby_spawn_pos(rng: &mut SplitMix64) -> Vec3 {
    Vec3::new(rng.range_f32(-8.0, 8.0), 0.0, rng.range_f32(-8.0, 8.0))
}

fn connect_clients(
    mut commands: Commands,
    new_clients: Query<(Entity, &NetworkId), Added<ConnectedClient>>,
    match_info: Query<&MatchInfo>,
) {
    for (client_entity, network_id) in &new_clients {
        let net_id = network_id.get();
        let in_match = matches!(
            match_info.single().map(|m| &m.phase),
            Ok(MatchPhase::InProgress) | Ok(MatchPhase::Ended { .. })
        );
        let mut rng = SplitMix64::new(net_id);
        let pos = lobby_spawn_pos(&mut rng);
        let state = if in_match { PlayerState::Spectating } else { PlayerState::Lobby };
        info!("client {net_id} connected as {state:?}");
        commands.spawn((
            Player { client_id: net_id, name: format!("player-{net_id:04x}") },
            NetTransform { pos, grounded: true, ..default() },
            Health(MAX_HP),
            state,
            Loadout::default(),
            Kills(0),
            Sim { client_entity, last_shot: -10.0, reload_end: None, medkit_ready_at: 0.0 },
        ));
    }
}

fn disconnect_clients(
    mut commands: Commands,
    mut removed: RemovedComponents<ConnectedClient>,
    mut inbox: ResMut<InputInbox>,
    players: Query<(Entity, &Sim, &PlayerState, &Player)>,
) {
    for client_entity in removed.read() {
        inbox.0.remove(&client_entity);
        for (entity, sim, state, player) in &players {
            if sim.client_entity == client_entity {
                info!("client {} disconnected ({state:?})", player.client_id);
                if *state == PlayerState::Alive {
                    commands.server_trigger(ToClients {
                        targets: SendTargets::All,
                        message: KillFeed { killer: None, victim: player.name.clone(), cause: KillCause::Left },
                    });
                }
                commands.entity(entity).despawn();
            }
        }
    }
}

// ---------- input handling ----------

fn on_input(trigger: On<FromClient<PlayerInput>>, mut inbox: ResMut<InputInbox>) {
    let input = trigger.message;
    if !input.move_dir.is_finite() || !input.yaw.is_finite() || !input.pitch.is_finite() {
        return;
    }
    if let ClientId::Client(entity) = trigger.client_id {
        inbox.0.entry(entity).or_default().push(input);
    }
}

/// The single fixed-tick simulation: clock, inputs/movement, reloads, zone, match flow.
fn tick_sim(world: &mut World) {
    world.resource_mut::<SimClock>().now += TICK_DT;
    process_fire_events(world);
    apply_inputs(world);
    finish_reloads(world);
    tick_zone(world);
}

fn apply_inputs(world: &mut World) {
    let mut inbox = world.resource_mut::<InputInbox>();
    // Drain all pending inputs; the observer re-creates entries as new inputs arrive.
    let mut pending: HashMap<Entity, Vec<PlayerInput>> = std::mem::take(&mut inbox.0);
    drop(inbox);

    let mut landings: Vec<Entity> = Vec::new();
    world.resource_scope(|world, map: Mut<WorldMap>| {
        let map: &WorldMap = &map;
        let mut query: QueryState<PlayerQ> = world.query();
        for (entity, sim, _player, mut net, _h, state, _l, _k) in query.iter_mut(world) {
            if matches!(*state, PlayerState::Dead | PlayerState::Spectating) {
                continue;
            }
            let latest = pending
                .remove(&sim.client_entity)
                .unwrap_or_default()
                .into_iter()
                .filter(|i| i.seq > net.ack_seq)
                .max_by_key(|i| i.seq);

            let mut ms = MoveState { pos: net.pos, vel_y: net.vel_y, grounded: net.grounded };
            let mut landed = false;
            let mut applied = false;
            if let Some(input) = latest {
                landed |= step_one(&mut ms, &input, *state, map);
                net.yaw = input.yaw;
                net.pitch = input.pitch;
                net.ack_seq = input.seq;
                applied = true;
            }
            if !applied {
                // No input this tick: only step physics when it can change anything
                // (airborne players keep falling; dropping players keep descending).
                if !ms.grounded || ms.vel_y != 0.0 || *state == PlayerState::Dropping {
                    let idle = PlayerInput { seq: net.ack_seq, yaw: net.yaw, pitch: net.pitch, ..default() };
                    landed |= step_one(&mut ms, &idle, *state, map);
                }
            }
            net.pos = ms.pos;
            net.vel_y = ms.vel_y;
            net.grounded = ms.grounded;
            if landed {
                landings.push(entity);
            }
        }
    });
    for entity in landings {
        if let Ok(mut e) = world.get_entity_mut(entity) {
            if let Some(mut state) = e.get_mut::<PlayerState>() {
                if *state == PlayerState::Dropping {
                    *state = PlayerState::Alive;
                    let pos = e.get::<NetTransform>().map(|n| n.pos).unwrap_or(Vec3::ZERO);
                    info!("player landed at ({:.0}, {:.0})", pos.x, pos.z);
                }
            }
        }
    }
}

fn step_one(ms: &mut MoveState, input: &PlayerInput, state: PlayerState, map: &WorldMap) -> bool {
    match state {
        PlayerState::Dropping => step_drop(ms, input, TICK_DT, map),
        PlayerState::Alive | PlayerState::Lobby => {
            step_player(ms, input, TICK_DT, map);
            false
        }
        _ => false,
    }
}

fn finish_reloads(world: &mut World) {
    let now = world.resource::<SimClock>().now;
    let mut query: QueryState<(&mut Sim, &mut Loadout)> = world.query();
    for (mut sim, mut loadout) in query.iter_mut(world) {
        if !loadout.reloading {
            sim.reload_end = None;
            continue;
        }
        if sim.reload_end.is_none() {
            if let Some(w) = loadout.active_weapon() {
                sim.reload_end = Some(now + w.stats().reload);
            } else {
                loadout.reloading = false;
                continue;
            }
        }
        if let Some(end) = sim.reload_end {
            if now >= end {
                let slot = loadout.active as usize;
                if let Some(w) = loadout.slots[slot] {
                    let need = w.stats().mag.saturating_sub(loadout.mags[slot]);
                    let take = need.min(loadout.reserve);
                    loadout.mags[slot] += take;
                    loadout.reserve -= take;
                }
                loadout.reloading = false;
                sim.reload_end = None;
            }
        }
    }
}

fn tick_zone(world: &mut World) {
    let in_progress = world
        .query_filtered::<&MatchInfo, ()>()
        .iter(world)
        .next()
        .map(|m| matches!(m.phase, MatchPhase::InProgress))
        .unwrap_or(false);
    if !in_progress {
        return;
    }
    let zone_speed = world.resource::<ServerCfg>().zone_speed;
    let mut match_state = world.resource_mut::<MatchState>();
    if match_state.zone.is_none() {
        return;
    }
    let last_phase = match_state.last_zone_phase;
    let zone = match_state.zone.as_mut().unwrap();
    zone.tick(TICK_DT * zone_speed);
    let info_snapshot = zone.info();
    let phase_changed = zone.phase != last_phase;
    let dps = zone.dps;
    let center = zone.center;
    let radius = zone.radius;
    if phase_changed {
        info!(
            "zone phase {} -> {} (center {:.0},{:.0} r {:.0} -> {:.0})",
            last_phase, info_snapshot.phase, center.x, center.y, radius, info_snapshot.next_radius
        );
        match_state.last_zone_phase = zone.phase;
    }
    drop(match_state);

    let mut zi_q: QueryState<&mut ZoneInfo> = world.query();
    for mut zi in zi_q.iter_mut(world) {
        *zi = info_snapshot;
    }

    // Damage players outside the zone.
    let mut dead: Vec<Entity> = Vec::new();
    {
        let mut q: QueryState<(Entity, &NetTransform, &mut Health, &PlayerState)> = world.query();
        for (e, net, mut health, state) in q.iter_mut(world) {
            if *state != PlayerState::Alive {
                continue;
            }
            if Vec2::new(net.pos.x, net.pos.z).distance(center) > radius {
                health.0 -= dps * TICK_DT;
                if health.0 <= 0.0 {
                    dead.push(e);
                }
            }
        }
    }
    for e in dead {
        handle_death(world, e, KillCause::Zone, None);
    }
}

/// Drops loot, sets Dead, sends KillFeed + MatchResult. `killer` = (name, weapon).
fn handle_death(world: &mut World, victim: Entity, cause: KillCause, killer: Option<(String, WeaponKind)>) {
    // Alive count before this death.
    let mut alive_before = 0u8;
    let mut total = 0u8;
    {
        let mut q: QueryState<&PlayerState> = world.query();
        for state in q.iter(world) {
            if matches!(*state, PlayerState::Alive | PlayerState::Dropping) {
                alive_before += 1;
            }
        }
        let mut mi: QueryState<&MatchInfo> = world.query();
        if let Some(m) = mi.iter(world).next() {
            total = m.total;
        }
    }

    let mut victim_name = String::new();
    let mut victim_client: Option<Entity> = None;
    let mut kills = 0u16;
    let mut already_dead = false;
    // Mutate victim.
    if let Some(mut e) = world.get_entity_mut(victim).ok() {
        if let Some(state) = e.get::<PlayerState>() {
            already_dead = *state != PlayerState::Alive;
        }
        victim_name = e.get::<Player>().map(|p| p.name.clone()).unwrap_or_default();
        kills = e.get::<Kills>().map(|k| k.0).unwrap_or(0);
        victim_client = e.get::<Sim>().map(|s| s.client_entity);
        if already_dead {
            return;
        }
        let pos = e.get::<NetTransform>().map(|n| n.pos).unwrap_or(Vec3::ZERO);
        let loadout = e.get::<Loadout>().copied().unwrap_or_default();
        if let Some(mut state) = e.get_mut::<PlayerState>() {
            *state = PlayerState::Dead;
        }
        if let Some(mut lo) = e.get_mut::<Loadout>() {
            *lo = Loadout::default();
        }
        // Drop loot.
        let mut drops = Vec::new();
        for slot in 0..2 {
            if let Some(w) = loadout.slots[slot] {
                drops.push(LootKind::Weapon(w, loadout.mags[slot]));
            }
        }
        if loadout.reserve > 0 {
            drops.push(LootKind::Ammo(loadout.reserve));
        }
        for _ in 0..loadout.medkits {
            drops.push(LootKind::Medkit);
        }
        drop(e);
        for kind in drops {
            world.spawn(LootItem { kind, pos });
        }
    }

    info!("kill: {:?} -> {} ({cause:?})", killer.as_ref().map(|k| &k.0), victim_name);
    world.commands().server_trigger(ToClients {
        targets: SendTargets::All,
        message: KillFeed { killer: killer.map(|(n, _)| n), victim: victim_name, cause },
    });
    if let Some(client_entity) = victim_client {
        world.commands().server_trigger(ToClients {
            targets: SendTargets::Single(ClientId::Client(client_entity)),
            message: MatchResult { placement: alive_before, kills, total },
        });
    }
}

// ---------- match flow ----------

fn tick_match(world: &mut World) {
    let phase = {
        let mut mi: QueryState<&MatchInfo> = world.query();
        mi.iter(world).next().map(|m| m.phase.clone())
    };
    let Some(phase) = phase else { return };
    match phase {
        MatchPhase::Lobby { countdown, min_players } => lobby_tick(world, countdown, min_players),
        MatchPhase::InProgress => in_progress_tick(world),
        MatchPhase::Ended { winner, restart_in } => ended_tick(world, winner, restart_in),
    }
}

fn set_match_phase(world: &mut World, phase: MatchPhase) {
    let mut mi: QueryState<&mut MatchInfo> = world.query();
    for mut m in mi.iter_mut(world) {
        m.phase = phase.clone();
    }
}

fn lobby_tick(world: &mut World, countdown: Option<f32>, min_players: u8) {
    let lobby_count = {
        let mut q: QueryState<&PlayerState> = world.query();
        q.iter(world).filter(|s| **s == PlayerState::Lobby).count() as u8
    };
    if lobby_count >= min_players {
        match countdown {
            None => {
                let t = world.resource::<ServerCfg>().lobby_countdown;
                info!("lobby countdown started ({lobby_count} players, {t}s)");
                set_match_phase(world, MatchPhase::Lobby { countdown: Some(t), min_players });
            }
            Some(t) => {
                let t = t - TICK_DT;
                if t <= 0.0 {
                    start_match(world);
                } else {
                    set_match_phase(world, MatchPhase::Lobby { countdown: Some(t), min_players });
                }
            }
        }
    } else if countdown.is_some() {
        info!("lobby countdown cancelled");
        set_match_phase(world, MatchPhase::Lobby { countdown: None, min_players });
    }
}

fn in_progress_tick(world: &mut World) {
    let mut alive_entities: Vec<(Entity, String, Entity, u16)> = Vec::new();
    {
        let mut q: QueryState<(Entity, &Sim, &Player, &PlayerState, &Kills)> = world.query();
        for (e, sim, p, state, kills) in q.iter(world) {
            if matches!(*state, PlayerState::Alive | PlayerState::Dropping) {
                alive_entities.push((e, p.name.clone(), sim.client_entity, kills.0));
            }
        }
    }
    let alive = alive_entities.len() as u8;
    let total = {
        let mut mi: QueryState<&mut MatchInfo> = world.query();
        let mut total = 0;
        for mut m in mi.iter_mut(world) {
            m.alive = alive;
            total = m.total;
        }
        total
    };
    if total > 0 && (alive == 0 || (total > 1 && alive == 1)) {
        let winner = alive_entities.first().map(|(_, n, _, _)| n.clone());
        info!("match ended, winner: {winner:?}");
        if let Some((_, _, client_entity, kills)) = alive_entities.first() {
            world.commands().server_trigger(ToClients {
                targets: SendTargets::Single(ClientId::Client(*client_entity)),
                message: MatchResult { placement: 1, kills: *kills, total },
            });
        }
        set_match_phase(world, MatchPhase::Ended { winner, restart_in: END_RESTART_DELAY });
    }
}

fn ended_tick(world: &mut World, winner: Option<String>, restart_in: f32) {
    let r = restart_in - TICK_DT;
    if r > 0.0 {
        set_match_phase(world, MatchPhase::Ended { winner, restart_in: r });
        return;
    }
    info!("resetting to lobby");
    // Despawn loot.
    let loot_entities: Vec<Entity> = {
        let mut q: QueryState<Entity, With<LootItem>> = world.query_filtered();
        q.iter(world).collect()
    };
    for e in loot_entities {
        let _ = world.get_entity_mut(e).map(|e| e.despawn());
    }
    world.resource_mut::<MatchState>().zone = None;
    // Reset players.
    let seed = world.resource::<ServerCfg>().seed;
    let mut rng = SplitMix64::new(seed.wrapping_add(7));
    let mut q: QueryState<(&mut NetTransform, &mut Health, &mut PlayerState, &mut Loadout), Without<Watcher>> = world.query_filtered();
    for (mut net, mut health, mut state, mut loadout) in q.iter_mut(world) {
        *state = PlayerState::Lobby;
        *health = Health(MAX_HP);
        *loadout = Loadout::default();
        net.pos = lobby_spawn_pos(&mut rng);
        net.vel_y = 0.0;
        net.grounded = true;
    }
    let mut zi: QueryState<&mut ZoneInfo> = world.query();
    for mut z in zi.iter_mut(world) {
        *z = ZoneInfo { radius: ZONE_START_RADIUS, ..default() };
    }
    let min_players = world.resource::<ServerCfg>().min_players;
    let mut mi: QueryState<&mut MatchInfo> = world.query();
    for mut m in mi.iter_mut(world) {
        m.phase = MatchPhase::Lobby { countdown: None, min_players };
        m.alive = 0;
    }
}

fn start_match(world: &mut World) {
    let seed = world.resource::<ServerCfg>().seed;
    let mut match_state = world.resource_mut::<MatchState>();
    match_state.match_num += 1;
    let match_num = match_state.match_num;
    let zone_seed = seed ^ match_num.wrapping_mul(0x9E37_79B9);
    let zone = ZoneState::new(zone_seed);
    let zinfo = zone.info();
    match_state.zone = Some(zone);
    match_state.last_zone_phase = 0;
    drop(match_state);
    info!("match {match_num} starting");

    let mut zi: QueryState<&mut ZoneInfo> = world.query();
    for mut z in zi.iter_mut(world) {
        *z = zinfo;
    }

    // Despawn old loot, spawn fresh.
    let loot_entities: Vec<Entity> = {
        let mut q: QueryState<Entity, With<LootItem>> = world.query_filtered();
        q.iter(world).collect()
    };
    for e in loot_entities {
        let _ = world.get_entity_mut(e).map(|e| e.despawn());
    }
    spawn_loot(world);

    // Reset and drop players.
    let mut total = 0u8;
    let mut spawn_spots: Vec<(Entity, Vec2)> = Vec::new();
    {
        let cfg_seed = seed ^ match_num.wrapping_mul(0x1234_5678);
        let mut rng = SplitMix64::new(cfg_seed);
        let mut q: QueryState<(Entity, &PlayerState)> = world.query();
        let map = world.resource::<WorldMap>();
        for (e, state) in q.iter(world) {
            if *state == PlayerState::Spectating {
                continue;
            }
            total += 1;
            let spot = map.find_open_spot(&mut rng, |p| (DROP_MIN_R..=DROP_MAX_R).contains(&p.length()));
            spawn_spots.push((e, spot));
        }
    }
    for (e, spot) in spawn_spots {
        if let Ok(mut ent) = world.get_entity_mut(e) {
            if let Some(mut net) = ent.get_mut::<NetTransform>() {
                net.pos = Vec3::new(spot.x, DROP_HEIGHT, spot.y);
                net.vel_y = 0.0;
                net.grounded = false;
            }
            if let Some(mut health) = ent.get_mut::<Health>() {
                *health = Health(MAX_HP);
            }
            if let Some(mut lo) = ent.get_mut::<Loadout>() {
                *lo = Loadout {
                    slots: [Some(WeaponKind::Pistol), None],
                    mags: [WeaponKind::Pistol.stats().mag, 0],
                    active: 0,
                    reserve: START_RESERVE,
                    medkits: 0,
                    reloading: false,
                };
            }
            if let Some(mut kills) = ent.get_mut::<Kills>() {
                kills.0 = 0;
            }
            if let Some(mut state) = ent.get_mut::<PlayerState>() {
                *state = PlayerState::Dropping;
            }
        }
    }
    let mut mi: QueryState<&mut MatchInfo> = world.query();
    for mut m in mi.iter_mut(world) {
        m.phase = MatchPhase::InProgress;
        m.total = total;
        m.alive = total;
    }
    info!("match {match_num} started with {total} players");
}

fn spawn_loot(world: &mut World) {
    let mut rng = {
        let mut r = world.resource_mut::<ServerRng>();
        SplitMix64::new(r.0.next_u64())
    };
    let mut items = Vec::new();
    {
        let map = world.resource::<WorldMap>();
        for _ in 0..LOOT_COUNT {
            let roll = rng.next_f32();
            let spot = if roll < 0.4 {
                map.find_open_spot(&mut rng, |p| p.length() < LOOP_RADIUS - 2.0)
            } else if roll < 0.7 && !map.landmarks.is_empty() {
                let lm = map.landmarks[rng.range_u32(0, map.landmarks.len() as u32) as usize].clone();
                map.find_open_spot(&mut rng, |p| p.distance(lm.pos) < 30.0)
            } else {
                map.find_open_spot(&mut rng, |p| p.length() < 290.0)
            };
            let kind_roll = rng.next_f32();
            let kind = if kind_roll < 0.4 {
                let idx = rng.weighted(&WeaponKind::LOOT_WEIGHTS);
                let w = WeaponKind::ALL[idx];
                LootKind::Weapon(w, w.stats().mag)
            } else if kind_roll < 0.7 {
                LootKind::Ammo(AMMO_PICKUP)
            } else {
                LootKind::Medkit
            };
            items.push((kind, Vec3::new(spot.x, 0.0, spot.y)));
        }
    }
    for (kind, pos) in items {
        world.spawn(LootItem { kind, pos });
    }
}

// ---------- client events ----------

fn client_player_entity(world: &mut World, client_id: ClientId) -> Option<Entity> {
    let ClientId::Client(client_entity) = client_id else { return None };
    let mut q: QueryState<(Entity, &Sim)> = world.query();
    q.iter(world).find(|(_, sim)| sim.client_entity == client_entity).map(|(e, _)| e)
}

fn on_set_name(trigger: On<FromClient<SetName>>, mut players: Query<(&Sim, &mut Player)>) {
    let ClientId::Client(client_entity) = trigger.client_id else { return };
    for (sim, mut player) in &mut players {
        if sim.client_entity == client_entity {
            player.name = trigger.message.0.chars().take(24).collect();
        }
    }
}

fn on_fire(trigger: On<FromClient<Fire>>, mut inbox: ResMut<FireInbox>) {
    inbox.0.push((trigger.client_id, trigger.message));
}

fn process_fire_events(world: &mut World) {
    let events: Vec<(ClientId, Fire)> = std::mem::take(&mut world.resource_mut::<FireInbox>().0);
    for (client_id, fire) in events {
        process_fire(world, client_id, fire);
    }
}

fn process_fire(world: &mut World, client_id: ClientId, fire: Fire) {
    let in_progress = world
        .query_filtered::<&MatchInfo, ()>()
        .iter(world)
        .next()
        .map(|m| matches!(m.phase, MatchPhase::InProgress))
        .unwrap_or(false);
    if !in_progress {
        return;
    }
    let Some(shooter) = client_player_entity(world, client_id) else { return };
    let ClientId::Client(client_entity) = client_id else { return };
    let now = world.resource::<SimClock>().now;

    // Validate.
    let (weapon, shooter_pos, shooter_net_id) = {
        let ent = world.entity(shooter);
        let state = ent.get::<PlayerState>().copied().unwrap_or_default();
        if state != PlayerState::Alive {
            return;
        }
        let loadout = ent.get::<Loadout>().copied().unwrap_or_default();
        let sim = ent.get::<Sim>().unwrap();
        let Some(weapon) = loadout.active_weapon() else { return };
        let stats = weapon.stats();
        let pos = ent.get::<NetTransform>().map(|n| n.pos).unwrap_or(Vec3::ZERO);
        let valid = !loadout.reloading
            && sim.reload_end.is_none()
            && now - sim.last_shot >= stats.fire_interval
            && loadout.mags[loadout.active as usize] > 0
            && fire.origin.distance(pos) <= MAX_FIRE_ORIGIN_DIST
            && fire.dir.length_squared().is_finite()
            && fire.dir.length_squared() > 0.5;
        if !valid {
            return;
        }
        (weapon, pos, ent.get::<Player>().map(|p| p.client_id).unwrap_or(0))
    };

    // Consume ammo, record shot time.
    if let Ok(mut ent) = world.get_entity_mut(shooter) {
        if let Some(mut lo) = ent.get_mut::<Loadout>() {
            let slot = lo.active as usize;
            lo.mags[slot] = lo.mags[slot].saturating_sub(1);
        }
        if let Some(mut sim) = ent.get_mut::<Sim>() {
            sim.last_shot = now;
        }
    }

    let stats = weapon.stats();
    let dir_n = fire.dir.normalize_or_zero();

    // Snapshot other players for raycasts.
    let targets: Vec<(Entity, Vec3)> = {
        let mut q: QueryState<(Entity, &NetTransform, &PlayerState)> = world.query();
        q.iter(world)
            .filter(|(e, _, s)| *e != shooter && **s == PlayerState::Alive)
            .map(|(e, n, _)| (e, n.pos))
            .collect()
    };
    // Aim point + pellet raycasts. The map is read-only; scope the rng so no unsafe reborrow is needed.
    let (aim_point, muzzle, tracers, pellet_hits) = world.resource_scope(|world, mut rng: Mut<ServerRng>| {
        let map = world.resource::<WorldMap>();
        let mut aim_dist = raycast_world(map, fire.origin, dir_n, stats.range).map(|h| h.dist).unwrap_or(stats.range);
        for (_, pos) in &targets {
            if let Some((d, _)) = raycast_player(fire.origin, dir_n, aim_dist, *pos) {
                aim_dist = d;
            }
        }
        let aim_point = fire.origin + dir_n * aim_dist;

        let muzzle = shooter_pos + Vec3::Y * MUZZLE_HEIGHT;
        let base_dir = (aim_point - muzzle).normalize_or_zero();

        let mut pellet_hits: Vec<(Entity, bool, f32)> = Vec::new();
        let mut tracers: Vec<Vec3> = Vec::new();
        for _ in 0..stats.pellets {
            let dir = if stats.spread > 0.0 { jitter_dir(&mut rng.0, base_dir, stats.spread) } else { base_dir };
            let mut best = raycast_world(map, muzzle, dir, stats.range).map(|h| h.dist).unwrap_or(stats.range);
            let mut victim: Option<(Entity, bool)> = None;
            for (e, pos) in &targets {
                if let Some((d, head)) = raycast_player(muzzle, dir, best, *pos) {
                    best = d;
                    victim = Some((*e, head));
                }
            }
            tracers.push(muzzle + dir * best);
            if let Some((e, head)) = victim {
                pellet_hits.push((e, head, stats.damage * if head { HEADSHOT_MULT } else { 1.0 }));
            }
        }
        (aim_point, muzzle, tracers, pellet_hits)
    });

    let any_hit = !pellet_hits.is_empty();
    let any_head = pellet_hits.iter().any(|(_, h, _)| *h);
    let mut killed: Vec<Entity> = Vec::new();
    for (e, _, dmg) in &pellet_hits {
        if killed.contains(e) {
            continue;
        }
        let mut died = false;
        if let Ok(mut ent) = world.get_entity_mut(*e) {
            if let Some(mut health) = ent.get_mut::<Health>() {
                health.0 -= dmg;
                if health.0 <= 0.0 {
                    died = true;
                }
            }
        }
        if died {
            killed.push(*e);
        }
    }

    world.commands().server_trigger(ToClients {
        targets: SendTargets::All,
        message: ShotFired { shooter_client_id: shooter_net_id, weapon, from: muzzle, to: tracers.first().copied().unwrap_or(aim_point), hit: any_hit },
    });
    if any_hit {
        world.commands().server_trigger(ToClients {
            targets: SendTargets::Single(ClientId::Client(client_entity)),
            message: HitMarker { headshot: any_head, killed: !killed.is_empty() },
        });
    }
    if !killed.is_empty() {
        // Credit the shooter.
        if let Ok(mut ent) = world.get_entity_mut(shooter) {
            if let Some(mut k) = ent.get_mut::<Kills>() {
                k.0 += killed.len() as u16;
            }
        }
        let killer_name = world.entity(shooter).get::<Player>().map(|p| p.name.clone()).unwrap_or_default();
        for v in killed {
            handle_death(world, v, KillCause::Weapon(weapon), Some((killer_name.clone(), weapon)));
        }
    }
}

fn jitter_dir(rng: &mut SplitMix64, dir: Vec3, spread: f32) -> Vec3 {
    let up = if dir.y.abs() < 0.99 { Vec3::Y } else { Vec3::X };
    let right = dir.cross(up).normalize_or_zero();
    let up2 = dir.cross(right).normalize_or_zero();
    let r = spread * rng.next_f32().sqrt();
    let a = rng.next_f32() * std::f32::consts::TAU;
    (dir + right * (a.cos() * r) + up2 * (a.sin() * r)).normalize_or_zero()
}

fn on_reload(trigger: On<FromClient<Reload>>, mut players: Query<(&Sim, &mut Loadout)>) {
    let ClientId::Client(client_entity) = trigger.client_id else { return };
    for (sim, mut loadout) in &mut players {
        if sim.client_entity != client_entity {
            continue;
        }
        let Some(weapon) = loadout.active_weapon() else { continue };
        let slot = loadout.active as usize;
        if !loadout.reloading && loadout.mags[slot] < weapon.stats().mag && loadout.reserve > 0 {
            loadout.reloading = true;
        }
    }
}

fn on_pickup(
    trigger: On<FromClient<Pickup>>,
    mut commands: Commands,
    mut players: Query<(&Sim, &NetTransform, &PlayerState, &mut Loadout)>,
    loot: Query<(Entity, &LootItem)>,
) {
    let ClientId::Client(client_entity) = trigger.client_id else { return };
    for (sim, net, state, mut loadout) in &mut players {
        if sim.client_entity != client_entity || *state != PlayerState::Alive {
            continue;
        }
        let mut best: Option<(Entity, LootItem, f32)> = None;
        for (e, item) in &loot {
            let d = item.pos.distance(net.pos);
            if d <= PICKUP_RANGE && best.as_ref().map(|(_, _, bd)| d < *bd).unwrap_or(true) {
                best = Some((e, *item, d));
            }
        }
        let Some((loot_e, item, _)) = best else { return };
        match item.kind {
            LootKind::Weapon(w, mag) => {
                let empty = (0..2).find(|s| loadout.slots[*s].is_none());
                if let Some(slot) = empty {
                    loadout.slots[slot] = Some(w);
                    loadout.mags[slot] = mag;
                } else {
                    let slot = loadout.active as usize;
                    if let Some(old) = loadout.slots[slot] {
                        commands.spawn(LootItem { kind: LootKind::Weapon(old, loadout.mags[slot]), pos: net.pos });
                    }
                    loadout.slots[slot] = Some(w);
                    loadout.mags[slot] = mag;
                }
            }
            LootKind::Ammo(n) => loadout.reserve = loadout.reserve.saturating_add(n),
            LootKind::Medkit => loadout.medkits = loadout.medkits.saturating_add(1),
        }
        commands.entity(loot_e).despawn();
        return;
    }
}

fn on_watch(trigger: On<FromClient<WatchOnly>>, mut commands: Commands, mut q: Query<(Entity, &Sim, &mut PlayerState)>) {
    for (e, sim, mut state) in &mut q {
        if ClientId::Client(sim.client_entity) == trigger.client_id {
            *state = PlayerState::Spectating;
            commands.entity(e).insert(Watcher);
            info!("client is watch-only");
        }
    }
}

fn on_switch_weapon(trigger: On<FromClient<SwitchWeapon>>, mut players: Query<(&Sim, &mut Loadout)>) {
    let ClientId::Client(client_entity) = trigger.client_id else { return };
    for (sim, mut loadout) in &mut players {
        if sim.client_entity == client_entity {
            let slot = trigger.message.0;
            if slot < 2 && loadout.slots[slot as usize].is_some() {
                loadout.active = slot;
                loadout.reloading = false;
            }
        }
    }
}

fn on_use_medkit(trigger: On<FromClient<UseMedkit>>, clock: Res<SimClock>, mut players: Query<(&mut Sim, &PlayerState, &mut Health, &mut Loadout)>) {
    let ClientId::Client(client_entity) = trigger.client_id else { return };
    for (mut sim, state, mut health, mut loadout) in &mut players {
        if sim.client_entity != client_entity || *state != PlayerState::Alive {
            continue;
        }
        if loadout.medkits > 0 && clock.now >= sim.medkit_ready_at && health.0 < MAX_HP {
            loadout.medkits -= 1;
            health.0 = (health.0 + MEDKIT_HEAL).min(MAX_HP);
            sim.medkit_ready_at = clock.now + MEDKIT_COOLDOWN;
        }
    }
}
