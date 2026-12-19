//! Headless authoritative server for Survival of the Damned.

mod rooms;
mod room_seats;
mod gateway;
mod control;
mod instances;
mod esports_mode;
mod power_weapons;
#[cfg(test)]
mod relay_tests;
mod draft;
mod series;
mod endgame;
mod caster;
mod sight;
mod damage;
mod pressure;

use std::{
    collections::HashMap,
    net::{Ipv4Addr, SocketAddr, TcpListener},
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
use esports_mode::{CarryingCore, ChannelKind, DamageLedger, DamageRecord, EsportsRuntime, ZoneModel};
use sotd_shared::{
    combat::{raycast_player, raycast_world, shot_hits},
    downed::{BLEED_OUT_RATE, CRAWL_SPEED, DOWNED_HP, HEAL_CHANNEL_SECONDS, REVIVE_HP},
    esports,
    consts::*,
    map::WorldMap,
    movement::{MoveState, PlayerInput, is_position_free, step_drop, step_player},
    protocol::*,
    rng::SplitMix64,
    weapons::WeaponKind,
    zone::{ZONE_START_RADIUS, ZoneState},
};

fn main() {
    let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
    let port: u16 = env_var("SOTD_PORT", DEFAULT_PORT);
    let port = if std::env::var("SOTD_WORKER").as_deref() == Ok("1") {
        port
    } else {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("reserve quickplay port");
        let quick_port = listener.local_addr().expect("quickplay address").port();
        drop(listener);
        let addr = SocketAddr::new(env_var("SOTD_BIND_IP", Ipv4Addr::LOCALHOST).into(), port);
        gateway::start(&rt, addr, quick_port).expect("start gateway");
        quick_port
    };
    let min_players: u8 = env_var("SOTD_MIN_PLAYERS", 2);
    let lobby_countdown: f32 = env_var("SOTD_LOBBY_COUNTDOWN", 20.0);
    let mode = GameMode::parse(&std::env::var("SOTD_GAME_MODE").unwrap_or_default());
    let private = std::env::var("SOTD_PRIVATE").as_deref() == Ok("1");
    let zone_speed = env_var("SOTD_ZONE_SPEED", 1.0_f32) * mode.zone_multiplier();
    assert!(!mode.esports() || (zone_speed.is_finite() && zone_speed > 0.), "competitive zone speed must be finite and positive");
    let relay_unlock_at = env_var("SOTD_RELAY_UNLOCK_AT", esports::RELAY_UNLOCK_AT);
    let seed: u64 = std::env::var("SOTD_SEED").ok().and_then(|v| v.parse().ok()).unwrap_or_else(|| {
        SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0x5EED)
    });

    let mut app = App::new();
    if private && mode.esports() {
        app.insert_resource(room_seats::Manifest::load());
    }
    app.add_plugins((
        MinimalPlugins.set(ScheduleRunnerPlugin::run_loop(std::time::Duration::from_secs_f64(1.0 / 60.0))),
        bevy::log::LogPlugin::default(),
        bevy::state::app::StatesPlugin,
        RepliconPlugins,
        RepliconRenetPlugins,
        ProtocolPlugin,
        draft::DraftPlugin,
        sight::plugin(mode),
    ))
    .insert_resource(Time::<Fixed>::from_hz(TICK_HZ))
    .insert_resource(ServerCfg { port, min_players, lobby_countdown, zone_speed, relay_unlock_at, seed, mode, private })
    .insert_resource(TokioRt(rt))
    .insert_resource(caster::CasterPolicy::load(mode))
    .insert_resource(MatchState::default())
    .insert_resource(EsportsRuntime::default())
    .insert_resource(DamageLedger::default())
    .init_resource::<pressure::Pressure>()
    .insert_resource(JoinCounter::default())
    .insert_resource(InputInbox::default())
    .insert_resource(FireInbox::default())
    .insert_resource(SimClock::default())
    .insert_resource(ServerRng(SplitMix64::new(seed ^ 0x5EED_5EED)))
    .add_systems(Startup, setup)
    .add_systems(FixedUpdate, (tick_sim, tick_match).chain())
    .add_systems(PreUpdate, (connect_clients, disconnect_clients))
    .add_observer(on_input)
    .add_observer(on_join)
    .add_observer(on_fire)
    .add_observer(on_reload)
    .add_observer(on_pickup)
    .add_observer(on_switch_weapon)
    .add_observer(on_use_medkit)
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
    /// Dev/test override for the competitive objective clock; production default is 120s.
    relay_unlock_at: f32,
    seed: u64,
    mode: GameMode,
    private: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum GameMode {
    Classic,
    Blitz,
    Snipers,
    Esports,
}

const ESPORTS_OBSERVER_SEATS: usize = 4;

fn esports_seat_available(watch_only: bool, competitors: usize, watchers: usize) -> bool {
    if watch_only { watchers < ESPORTS_OBSERVER_SEATS } else { competitors < esports::ESPORTS_PLAYERS }
}

impl GameMode {
    fn parse(value: &str) -> Self {
        match value {
            "blitz" => Self::Blitz,
            "snipers" => Self::Snipers,
            "esports" => Self::Esports,
            _ => Self::Classic,
        }
    }

    fn zone_multiplier(self) -> f32 {
        if self == Self::Blitz { 3.0 } else { 1.0 }
    }

    fn starter(self) -> WeaponKind {
        match self {
            Self::Classic => WeaponKind::Pistol,
            Self::Blitz | Self::Esports => WeaponKind::Rifle,
            Self::Snipers => WeaponKind::Sniper,
        }
    }

    fn esports(self) -> bool {
        self == Self::Esports
    }

    fn connection_cap(self) -> usize {
        if self.esports() { esports::ESPORTS_PLAYERS + ESPORTS_OBSERVER_SEATS } else { MAX_CLIENTS }
    }

    fn weapon_stats(self, weapon: WeaponKind) -> sotd_shared::weapons::WeaponStats {
        weapon.stats_for_mode(self.esports())
    }

    fn roll_loot(self, rng: &mut SplitMix64) -> LootKind {
        let roll = rng.next_f32();
        if roll < 0.4 {
            // Consume the same draw in every mode to preserve other seeded loot.
            let idx = rng.weighted(&WeaponKind::LOOT_WEIGHTS);
            let w = if self == Self::Snipers { WeaponKind::Sniper } else { WeaponKind::ALL[idx] };
            LootKind::Weapon(w, self.weapon_stats(w).mag)
        } else if roll < 0.7 {
            LootKind::Ammo(AMMO_PICKUP)
        } else {
            LootKind::Medkit
        }
    }
}

#[cfg(test)]
mod mode_tests {
    use super::*;

    #[test]
    fn mode_starters_and_zone_speed() {
        for (name, starter, multiplier) in [
            ("classic", WeaponKind::Pistol, 1.0),
            ("", WeaponKind::Pistol, 1.0),
            ("blitz", WeaponKind::Rifle, 3.0),
            ("snipers", WeaponKind::Sniper, 1.0),
            ("esports", WeaponKind::Rifle, 1.0),
        ] {
            let mode = GameMode::parse(name);
            assert_eq!(mode.starter(), starter);
            assert_eq!(mode.zone_multiplier(), multiplier);
        }
    }

    #[test]
    fn only_snipers_changes_weapon_loot_and_preserves_supplies() {
        let mut classic = SplitMix64::new(42);
        let mut blitz = SplitMix64::new(42);
        let mut snipers = SplitMix64::new(42);
        let mut replaced = false;
        for _ in 0..256 {
            let normal = GameMode::Classic.roll_loot(&mut classic);
            assert_eq!(GameMode::Blitz.roll_loot(&mut blitz), normal);
            let expected = match normal {
                LootKind::Weapon(w, _) => {
                    replaced |= w != WeaponKind::Sniper;
                    LootKind::Weapon(WeaponKind::Sniper, WeaponKind::Sniper.stats().mag)
                }
                supply => supply,
            };
            assert_eq!(GameMode::Snipers.roll_loot(&mut snipers), expected);
        }
        assert!(replaced);
    }
}

#[derive(Resource, Default)]
struct JoinCounter(usize);

#[cfg(test)]
mod capacity_tests {
    use super::*;

    #[test]
    fn only_esports_adds_transport_seats() {
        for mode in [GameMode::Classic, GameMode::Blitz, GameMode::Snipers] {
            assert_eq!(mode.connection_cap(), 48);
        }
        assert_eq!(GameMode::Esports.connection_cap(), 52);
    }

    fn join(world: &mut World, client: Entity, watch_only: bool) {
        world.trigger(FromClient {
            client_id: ClientId::Client(client),
            message: JoinLobby { name: "entrant".into(), is_bot: false, watch_only, caster: None, room_claim: None },
        });
        world.flush();
    }

    fn try_seat(world: &mut World, watch_only: bool, expect_admitted: bool) -> Entity {
        let client = world.spawn_empty().id();
        let entity = world.spawn((
            Sim::pending(client), Watcher, PlayerState::Spectating,
            Player { client_id: client.to_bits(), name: "pending".into(), is_bot: false },
        )).id();
        join(world, client, watch_only);
        let sim = world.get::<Sim>(entity).unwrap();
        assert_eq!(sim.joined, expect_admitted);
        assert_eq!(sim.join_index.is_some(), expect_admitted && !watch_only);
        assert_eq!(world.get::<Watcher>(entity).is_some(), watch_only || !expect_admitted);
        let requests: Vec<_> = world.resource_mut::<Messages<DisconnectRequest>>()
            .drain().map(|r| r.client).collect();
        if expect_admitted {
            assert!(requests.is_empty());
        } else {
            assert_eq!(requests, [client]);
            // The transport may not have processed the disconnect before another join arrives.
            join(world, client, !watch_only);
            assert!(!world.get::<Sim>(entity).unwrap().joined);
        }
        entity
    }

    #[test]
    fn esports_role_limits_and_refills_in_either_join_order() {
        for watchers_first in [false, true] {
            let mut world = World::new();
            world.insert_resource(ServerCfg {
                port: 0, min_players: 2, lobby_countdown: 0.0, zone_speed: 1.0,
                relay_unlock_at: 0.0, seed: 0, mode: GameMode::Esports, private: false,
            });
            world.init_resource::<JoinCounter>();
            world.init_resource::<caster::CasterPolicy>();
            world.init_resource::<Messages<DisconnectRequest>>();
            world.add_observer(on_join);
            for watch_only in [watchers_first, !watchers_first] {
                let first = try_seat(&mut world, watch_only, true);
                for _ in 1..if watch_only { 4 } else { 48 } {
                    try_seat(&mut world, watch_only, true);
                }
                try_seat(&mut world, watch_only, false);
                world.despawn(first);
                try_seat(&mut world, watch_only, true);
            }
            assert_eq!(world.query::<&Sim>().iter(&world).filter(|sim| sim.joined).count(), 52);
        }
    }
}

#[derive(Resource, Default)]
struct SimClock {
    now: f32,
}

#[derive(Resource)]
struct ServerRng(SplitMix64);

#[derive(Resource, Default)]
struct MatchState {
    zone: Option<ZoneModel>,
    last_zone_phase: u8,
    match_num: u64,
    last_human_at: Option<f64>,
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
    joined: bool,
    join_refused: bool,
    join_index: Option<usize>,
    private_slot: Option<u8>,
    /// True only for players who were in the lobby when the current match started. This keeps
    /// mid-match joiners (who already know their future squad) out of scoring and placement.
    in_match: bool,
    last_shot: f32,
    accepted_shots: u32,
    reload_end: Option<f32>,
    medkit_ready_at: f32,
    last_damage_at: f32,
    interact_held: bool,
    sprint_held: bool,
    damage_serial: u32,
    channel_started_damage_serial: u32,
    channel_started_shot_at: f32,
}

impl Sim {
    fn pending(client_entity: Entity) -> Self {
        Self {
            client_entity, joined: false, join_refused: false, join_index: None, private_slot: None, in_match: false,
            last_shot: -10.0, accepted_shots: 0, reload_end: None, medkit_ready_at: 0.0, last_damage_at: -1000.0,
            interact_held: false, sprint_held: false, damage_serial: 0,
            channel_started_damage_serial: 0, channel_started_shot_at: -1000.0,
        }
    }
}

type PlayerQ = (
    Entity,
    &'static mut Sim,
    &'static Player,
    &'static mut NetTransform,
    &'static mut Health,
    &'static mut PlayerState,
    &'static mut Loadout,
    &'static mut Kills,
    Option<&'static CarryingCore>,
    Option<&'static PlayerChannel>,
);

fn setup(mut commands: Commands, cfg: Res<ServerCfg>, rt: Res<TokioRt>, channels: Res<RepliconChannels>, mut rng: ResMut<ServerRng>) {
    let server = RenetServer::new(ConnectionConfig::from_channels(channels.server_configs(), channels.client_configs()));
    let current_time = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap();
    // Only the gateway listens externally; all gameplay sockets are internal.
    let public_addr = SocketAddr::new(Ipv4Addr::LOCALHOST.into(), cfg.port);
    let max_clients = cfg.mode.connection_cap();
    let mut ws_config = WebSocketServerConfig::new(public_addr, max_clients);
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
        max_clients,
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
) {
    for (client_entity, network_id) in &new_clients {
        let net_id = network_id.get();
        let mut rng = SplitMix64::new(net_id);
        let pos = lobby_spawn_pos(&mut rng);
        info!("client {net_id} connected pending join");
        commands.spawn((
            Player { client_id: net_id, name: format!("player-{net_id:04x}"), is_bot: false },
            NetTransform { pos, grounded: true, ..default() },
            Health(MAX_HP),
            PlayerState::Spectating,
            Loadout::default(),
            Kills(0),
            Watcher,
            Sim::pending(client_entity),
        ));
    }
}

fn disconnect_clients(
    mut commands: Commands,
    mut removed: RemovedComponents<ConnectedClient>,
    mut inbox: ResMut<InputInbox>,
    players: Query<(Entity, &Sim, &PlayerState, &Player, Option<&PlayerScore>)>,
    mut audit: Option<ResMut<endgame::Endgame>>,
) {
    for client_entity in removed.read() {
        inbox.0.remove(&client_entity);
        for (entity, sim, state, player, score) in &players {
            if sim.client_entity == client_entity {
                if sim.in_match && let Some(audit) = audit.as_mut() {
                    audit.event(|| serde_json::json!({"type":"disconnect", "player":player.client_id.to_string(), "state":state, "score":score}));
                }
                info!("client {} disconnected ({state:?})", player.client_id);
                if *state == PlayerState::Alive {
                    commands.server_trigger(ToClients {
                        targets: SendTargets::All,
                        message: KillFeed { killer: None, victim: player.name.clone(), cause: KillCause::Left, kind: KillFeedKind::Elimination },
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
    endgame::tick(world);
    world.resource_mut::<SimClock>().now += TICK_DT;
    process_fire_events(world);
    apply_inputs(world);
    finish_reloads(world);
    tick_zone(world);
    tick_downed(world);
    tick_esports(world);
    pressure::tick(world);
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
        let esports_mode = world.resource::<ServerCfg>().mode.esports();
        for (entity, mut sim, _player, mut net, _h, state, _l, _k, carrying, channel) in query.iter_mut(world) {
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
                let mut input = input;
                sim.interact_held = input.interact;
                sim.sprint_held = input.sprint && input.move_dir.y > 0.1;
                if esports_mode && carrying.is_some() {
                    input.move_dir *= 1.0 - esports::RELAY_CARRIER_SLOW;
                }
                if esports_mode && *state == PlayerState::Downed {
                    input = scale_movement_input(input, CRAWL_SPEED / WALK_SPEED);
                    input.sprint = false;
                    input.jump = false;
                } else if esports_mode && channel.is_some_and(|channel| channel.kind == PlayerChannelKind::Medkit) {
                    input = scale_movement_input(input, 0.8);
                    input.sprint = false;
                }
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
        PlayerState::Alive | PlayerState::Lobby | PlayerState::Downed => {
            step_player(ms, input, TICK_DT, map);
            false
        }
        _ => false,
    }
}

fn scale_movement_input(mut input: PlayerInput, scale: f32) -> PlayerInput {
    if input.move_dir.length_squared() > 1.0 {
        input.move_dir = input.move_dir.normalize();
    }
    input.move_dir *= scale;
    input
}

fn finish_reloads(world: &mut World) {
    let now = world.resource::<SimClock>().now;
    let mode = world.resource::<ServerCfg>().mode;
    let mut query: QueryState<(&mut Sim, &mut Loadout)> = world.query();
    for (mut sim, mut loadout) in query.iter_mut(world) {
        if !loadout.reloading {
            sim.reload_end = None;
            continue;
        }
        if sim.reload_end.is_none() {
            if let Some(w) = loadout.active_weapon() {
                sim.reload_end = Some(now + mode.weapon_stats(w).reload);
            } else {
                loadout.reloading = false;
                continue;
            }
        }
        if let Some(end) = sim.reload_end {
            if now >= end {
                let slot = loadout.active as usize;
                if let Some(w) = loadout.slots[slot] {
                    let need = mode.weapon_stats(w).mag.saturating_sub(loadout.mags[slot]);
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
    let match_seconds = world.get_resource::<endgame::Endgame>().map(|clock| clock.seconds());
    let mut match_state = world.resource_mut::<MatchState>();
    if match_state.zone.is_none() {
        return;
    }
    let last_phase = match_state.last_zone_phase;
    let zone = match_state.zone.as_mut().unwrap();
    let dt = match_seconds.map_or(TICK_DT * zone_speed, |t| endgame::zone_step(zone.info(), t));
    zone.tick(dt);
    let info_snapshot = zone.info();
    let phase_changed = zone.phase() != last_phase;
    let dps = zone.dps();
    let center = zone.center();
    let radius = zone.radius();
    if phase_changed {
        info!(
            "zone phase {} -> {} (center {:.0},{:.0} r {:.0} -> {:.0})",
            last_phase, info_snapshot.phase, center.x, center.y, radius, info_snapshot.next_radius
        );
        match_state.last_zone_phase = zone.phase();
    }
    drop(match_state);

    let mut zi_q: QueryState<&mut ZoneInfo> = world.query();
    for mut zi in zi_q.iter_mut(world) {
        *zi = info_snapshot;
    }

    // Damage players outside the zone.
    let mut dead: Vec<Entity> = Vec::new();
    let damage_now = world.resource::<SimClock>().now;
    {
        let mut q: QueryState<(Entity, &NetTransform, &mut Health, &PlayerState, Option<&mut Sim>)> = world.query();
        for (e, net, mut health, state, sim) in q.iter_mut(world) {
            if *state != PlayerState::Alive {
                continue;
            }
            if Vec2::new(net.pos.x, net.pos.z).distance(center) > radius {
                health.0 -= dps * TICK_DT;
                if let Some(mut sim) = sim {
                    sim.last_damage_at = damage_now;
                    sim.damage_serial = sim.damage_serial.wrapping_add(1);
                }
                if health.0 <= 0.0 {
                    dead.push(e);
                }
            }
        }
    }
    for e in dead {
        down_or_eliminate(world, e, KillCause::Zone, None);
    }
}

fn down_or_eliminate(
    world: &mut World,
    victim: Entity,
    cause: KillCause,
    killer: Option<(String, WeaponKind, Entity, u64)>,
) -> bool {
    if !world.resource::<ServerCfg>().mode.esports() {
        handle_death(world, victim, cause, killer);
        return true;
    }
    let (state, squad) = world.get_entity(victim).ok().map(|e| (
        e.get::<PlayerState>().copied().unwrap_or(PlayerState::Dead),
        e.get::<Squad>().map(|s| s.0),
    )).unwrap_or((PlayerState::Dead, None));
    if state != PlayerState::Alive {
        if state == PlayerState::Downed {
            handle_death(world, victim, cause, killer);
            return true;
        }
        return false;
    }
    let alive_squadmate = squad.is_some_and(|squad| {
        let mut q: QueryState<(Entity, &PlayerState, &Squad)> = world.query();
        q.iter(world).any(|(entity, state, member_squad)| {
            entity != victim && member_squad.0 == squad && *state == PlayerState::Alive
        })
    });
    if sotd_shared::downed::can_enter_downed(true, squad.is_some(), alive_squadmate) {
        let victim_name = world.get::<Player>(victim).map(|player| player.name.clone()).unwrap_or_default();
        if let Ok(mut entity) = world.get_entity_mut(victim) {
            if let Some(mut state) = entity.get_mut::<PlayerState>() {
                *state = PlayerState::Downed;
            }
            entity.insert(Downed { hp: DOWNED_HP });
            if entity.get::<RevivesUsed>().is_none() {
                entity.insert(RevivesUsed::default());
            }
            entity.remove::<PlayerChannel>();
            if let Some(mut health) = entity.get_mut::<Health>() {
                health.0 = 0.0;
            }
            if let Some(mut shield) = entity.get_mut::<Shield>() {
                shield.0 = 0.0;
            }
        }
        drop_carried_core(world, victim);
        info!("downed {} ({cause:?})", victim_name);
        world.commands().server_trigger(ToClients {
            targets: SendTargets::All,
            message: KillFeed {
                killer: killer.as_ref().map(|killer| killer.0.clone()),
                victim: victim_name,
                cause,
                kind: KillFeedKind::Downed,
            },
        });
        false
    } else {
        handle_death(world, victim, cause, killer);
        true
    }
}

fn drop_carried_core(world: &mut World, player: Entity) {
    let Some(core_id) = world.get::<CarryingCore>(player).map(|carrying| carrying.0) else { return };
    let (pos, squad) = world.get_entity(player).ok().map(|entity| (
        entity.get::<NetTransform>().map(|net| Vec3::new(net.pos.x, 0.0, net.pos.z)).unwrap_or(Vec3::ZERO),
        entity.get::<Squad>().map(|squad| squad.0),
    )).unwrap_or((Vec3::ZERO, None));
    if let Ok(mut entity) = world.get_entity_mut(player) {
        entity.remove::<CarryingCore>();
    }
    let mut q: QueryState<&mut RelayCore> = world.query();
    for mut core in q.iter_mut(world) {
        if core.id == core_id {
            core.state = RelayCoreState::Dropped;
            core.pos = pos;
            core.carrier_client_id = None;
            core.channel = 0.0;
            core.channel_total = 0.0;
            core.channel_squad = None;
            break;
        }
    }
    let now = world.resource::<SimClock>().now;
    if let Some(dropped_at) = world.resource_mut::<EsportsRuntime>().dropped_at.get_mut(core_id as usize) {
        *dropped_at = Some(now);
    }
    trigger_esports(world, EsportsEventKind::RelayDropped, squad, Some(core_id));
}

fn tick_downed(world: &mut World) {
    if !world.resource::<ServerCfg>().mode.esports() {
        return;
    }
    let in_progress = world.query_filtered::<&MatchInfo, ()>().iter(world).next()
        .is_some_and(|info| matches!(info.phase, MatchPhase::InProgress));
    if !in_progress {
        return;
    }
    let (center, radius, dps) = {
        let match_state = world.resource::<MatchState>();
        let Some(zone) = match_state.zone.as_ref() else { return };
        (zone.center(), zone.radius(), zone.dps())
    };
    let mut eliminated = Vec::new();
    {
        let mut q: QueryState<(Entity, &NetTransform, &mut Downed)> = world.query();
        for (entity, net, mut downed) in q.iter_mut(world) {
            let in_zone = Vec2::new(net.pos.x, net.pos.z).distance(center) <= radius;
            let zone_damage = if in_zone { 0.0 } else { dps * TICK_DT };
            let zone_result = sotd_shared::downed::damage_downed_pool(downed.hp, zone_damage);
            downed.hp = zone_result.remaining_hp;
            if zone_result.eliminated {
                eliminated.push((entity, KillCause::Zone));
                continue;
            }
            let bleed_result = sotd_shared::downed::damage_downed_pool(downed.hp, BLEED_OUT_RATE * TICK_DT);
            downed.hp = bleed_result.remaining_hp;
            if bleed_result.eliminated {
                eliminated.push((entity, KillCause::BleedOut));
            }
        }
    }
    for (entity, cause) in eliminated {
        handle_death(world, entity, cause, None);
    }
}


fn credit_esports_elimination(
    world: &mut World,
    victim: Entity,
    victim_client_id: Option<u64>,
    victim_squad: Option<u8>,
    cause: KillCause,
    killer: Option<&(String, WeaponKind, Entity, u64)>,
) {
    if !world.resource::<ServerCfg>().mode.esports() || victim_client_id.is_none() || victim_squad.is_none() {
        return;
    }
    let now = world.resource::<SimClock>().now;
    let records = world.resource::<DamageLedger>().recent(victim, now, esports::DAMAGE_CREDIT_WINDOW);
    if records.is_empty() {
        world.resource_mut::<DamageLedger>().by_victim.remove(&victim);
        return;
    }
    let eliminator = match cause {
        KillCause::Weapon(_) => killer.map(|(_, _, _, client_id)| *client_id),
        KillCause::Zone | KillCause::BleedOut => world
            .resource::<DamageLedger>()
            .latest_attacker(victim, now, if cause == KillCause::Zone { esports::DAMAGE_CREDIT_ZONE_GRACE } else { esports::DAMAGE_CREDIT_WINDOW })
            .map(|record| record.attacker_client_id),
        KillCause::Left | KillCause::Predator => None,
    };
    let Some(eliminator) = eliminator else {
        world.resource_mut::<DamageLedger>().by_victim.remove(&victim);
        return;
    };
    let damage: Vec<(u64, f32)> = records.iter().map(|r| (r.attacker_client_id, r.amount)).collect();
    let credits = esports::elimination_credits(eliminator, &damage, 1.0);
    if credits.is_empty() {
        world.resource_mut::<DamageLedger>().by_victim.remove(&victim);
        return;
    }

    let players = player_snapshots(world);
    for credit in credits {
        let attacker = players.iter().find(|p| p.client_id == credit.client_id).copied();
        if let Some(attacker) = attacker {
            if let Ok(mut ent) = world.get_entity_mut(attacker.entity)
                && let Some(mut score) = ent.get_mut::<PlayerScore>()
            {
                score.elimination_credit = esports::add_score(score.elimination_credit, credit.points);
            }
        }
        let squad = attacker
            .and_then(|p| p.squad)
            .or_else(|| records.iter().find(|r| r.attacker_client_id == credit.client_id).map(|r| r.attacker_squad));
        if let Some(squad) = squad {
            endgame::event(world, || serde_json::json!({"type":"elimination_credit", "squad":squad, "attacker":credit.client_id.to_string(), "victim":victim_client_id.map(|id| id.to_string()), "points":credit.points}));
            add_squad_points(world, squad, credit.points);
        }
    }
    world.resource_mut::<DamageLedger>().by_victim.remove(&victim);
}

/// Drops loot, sets Dead, sends KillFeed + MatchResult. `killer` = (name, weapon).
fn handle_death(world: &mut World, victim: Entity, cause: KillCause, killer: Option<(String, WeaponKind, Entity, u64)>) {
    // Alive count before this death.
    let mut alive_before = 0u8;
    let mut total = 0u8;
    {
        let mut q: QueryState<&PlayerState> = world.query();
        for state in q.iter(world) {
            if matches!(*state, PlayerState::Alive | PlayerState::Downed | PlayerState::Dropping) {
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
    let mut victim_client_id: Option<u64> = None;
    let mut victim_squad: Option<u8> = None;
    let mut kills = 0u16;
    let mut already_dead = false;
    // Mutate victim.
    if let Some(mut e) = world.get_entity_mut(victim).ok() {
        if let Some(state) = e.get::<PlayerState>() {
            already_dead = !matches!(*state, PlayerState::Alive | PlayerState::Downed);
        }
        victim_name = e.get::<Player>().map(|p| p.name.clone()).unwrap_or_default();
        victim_client_id = e.get::<Player>().map(|p| p.client_id);
        victim_squad = e.get::<Squad>().map(|s| s.0);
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
        e.remove::<Downed>();
        e.remove::<PlayerChannel>();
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
        let esports = world.resource::<ServerCfg>().mode.esports();
        let match_time = world.resource::<EsportsRuntime>().match_time;
        for kind in drops {
            if esports {
                power_weapons::spawn_drop(world, kind, pos, match_time);
            } else {
                world.spawn(LootItem { kind, pos });
            }
        }
    }

    info!("eliminated {} ({cause:?})", victim_name);
    let killer_feed = killer.as_ref().map(|k| k.0.clone()).or_else(|| {
        if cause != KillCause::BleedOut {
            return None;
        }
        let now = world.resource::<SimClock>().now;
        let record = world.resource::<DamageLedger>().latest_attacker(victim, now, esports::DAMAGE_CREDIT_WINDOW)?;
        let mut players: QueryState<&Player> = world.query();
        players.iter(world).find(|player| player.client_id == record.attacker_client_id).map(|player| player.name.clone())
    });
    endgame::event(world, || serde_json::json!({"type":"death", "victim":victim_client_id.map(|id| id.to_string()), "squad":victim_squad, "cause":cause, "killer":killer.as_ref().map(|k| k.3.to_string())}));
    credit_esports_elimination(world, victim, victim_client_id, victim_squad, cause, killer.as_ref());
    world.commands().server_trigger(ToClients {
        targets: SendTargets::All,
        message: KillFeed { killer: killer_feed, victim: victim_name, cause, kind: KillFeedKind::Elimination },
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
    if world.resource::<ServerCfg>().private {
        // Approved casters keep a private broadcast alive (e.g. an all-bot
        // exhibition), but never enter Lobby or contribute to min_players.
        let has_human = world.query::<(&Sim, &Player)>()
            .iter(world).any(|(sim, player)| sim.joined && !player.is_bot && (sim.join_index.is_some() || sim.private_slot.is_some()));
        let now = world.resource::<Time<Real>>().elapsed_secs_f64();
        if has_human {
            world.resource_mut::<MatchState>().last_human_at = Some(now);
        } else {
            let deadline = world.resource::<MatchState>().last_human_at.map_or(90.0, |t| t + 15.0);
            if now >= deadline {
                info!("private match expired without humans");
                world.write_message(AppExit::Success);
                return;
            }
            // Bots alone must neither begin nor finish a countdown.
            if let MatchPhase::Lobby { countdown, min_players } = phase {
                if countdown.is_some() {
                    set_match_phase(world, MatchPhase::Lobby { countdown: None, min_players });
                }
                return;
            }
        }
    }
    match phase {
        MatchPhase::Lobby { countdown, min_players } => lobby_tick(world, countdown, min_players),
        MatchPhase::InProgress => in_progress_tick(world),
        MatchPhase::Drafting => draft::tick(world),
        MatchPhase::Intermission { winner, restart_in } => series::intermission(world, winner, restart_in),
        MatchPhase::Ended { winner, restart_in } => ended_tick(world, winner, restart_in),
    }
}

fn set_match_phase(world: &mut World, phase: MatchPhase) {
    let mut mi: QueryState<&mut MatchInfo> = world.query();
    for mut m in mi.iter_mut(world) {
        m.phase = phase.clone();
    }
}

fn lobby_tick(world: &mut World, countdown: Option<f32>, mut min_players: u8) {
    let lobby_count = {
        let mut q: QueryState<&PlayerState> = world.query();
        q.iter(world).filter(|s| **s == PlayerState::Lobby).count() as u8
    };
    // Standard private matches retain their no-show grace. A locked esports
    // field must wait for its reserved competitors, not start on partial trios.
    let cfg = world.resource::<ServerCfg>();
    if cfg.private && !cfg.mode.esports() && world.resource::<Time<Real>>().elapsed_secs_f64() >= 45.0 {
        min_players = min_players.min(lobby_count);
    }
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
                    if world.resource::<ServerCfg>().mode.esports() {
                        draft::begin(world);
                    } else {
                        start_match(world);
                    }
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
            if matches!(*state, PlayerState::Alive | PlayerState::Downed | PlayerState::Dropping) {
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
    if world.resource::<ServerCfg>().mode.esports() {
        // Recount only after all fixed-tick damage sources, including PvE.
        refresh_squad_lifecycle(world);
        if let Some(winner_squad) = endgame::resolve(world) {
            let winner = winner_squad.map(|squad| format!("squad-{:02}", squad + 1));
            info!("match ended, winner: {winner:?}");
            if let Some(squad) = winner_squad {
                trigger_esports(world, EsportsEventKind::ChampionCrown, Some(squad), None);
            }
            endgame::finish(world, winner_squad);
            series::finish(world, winner, winner_squad);
        }
        return;
    }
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
    if world.resource::<ServerCfg>().private {
        info!("private match complete");
        world.write_message(AppExit::Success);
        return;
    }
    info!("resetting to lobby");
    if world.resource::<ServerCfg>().mode.esports() { series::clear(world); }
    reset_to_lobby(world);
}

fn reset_to_lobby(world: &mut World) {
    // Despawn loot.
    let loot_entities: Vec<Entity> = {
        let mut q: QueryState<Entity, With<LootItem>> = world.query_filtered();
        q.iter(world).collect()
    };
    for e in loot_entities {
        let _ = world.get_entity_mut(e).map(|e| e.despawn());
    }
    let objective_entities: Vec<Entity> = {
        let mut q: QueryState<Entity, Or<(With<RelayCore>, With<RelayPort>, With<EsportsInfo>)>> = world.query_filtered();
        q.iter(world).collect()
    };
    for e in objective_entities {
        let _ = world.get_entity_mut(e).map(|e| e.despawn());
    }
    world.resource_mut::<EsportsRuntime>().clear_after_match();
    world.resource_mut::<DamageLedger>().by_victim.clear();
    world.resource_mut::<MatchState>().zone = None;
    // Reset players.
    let seed = world.resource::<ServerCfg>().seed;
    let mut rng = SplitMix64::new(seed.wrapping_add(7));
    let mut q: QueryState<(Entity, &mut NetTransform, &mut Health, &mut PlayerState, &mut Loadout), Without<Watcher>> = world.query_filtered();
    let mut reset_entities = Vec::new();
    for (entity, mut net, mut health, mut state, mut loadout) in q.iter_mut(world) {
        *state = PlayerState::Lobby;
        *health = Health(MAX_HP);
        *loadout = Loadout::default();
        net.pos = lobby_spawn_pos(&mut rng);
        net.vel_y = 0.0;
        net.grounded = true;
        reset_entities.push(entity);
    }
    if world.resource::<ServerCfg>().mode.esports() {
        for entity in reset_entities {
            if let Ok(mut ent) = world.get_entity_mut(entity) {
                ent.remove::<CarryingCore>();
                if let Some(mut sim) = ent.get_mut::<Sim>() {
                    sim.in_match = false;
                    sim.last_shot = -10.0;
                    sim.reload_end = None;
                    sim.medkit_ready_at = 0.0;
                    sim.last_damage_at = -1000.0;
                }
                if let Some(mut shield) = ent.get_mut::<Shield>() {
                    shield.0 = ESPORTS_START_SHIELD;
                } else {
                    ent.insert(Shield(ESPORTS_START_SHIELD));
                }
                if let Some(mut score) = ent.get_mut::<PlayerScore>() {
                    *score = PlayerScore::default();
                } else {
                    ent.insert(PlayerScore::default());
                }
            }
        }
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


fn landmark_or_anchor(map: &WorldMap, name: &str, arena: esports::FinalArena) -> Vec2 {
    map.landmarks.iter().find(|l| l.name == name).map(|l| l.pos).unwrap_or(arena.center())
}

/// Deterministic nearest-free search around an objective point. Unlike `find_open_spot` this
/// consumes no RNG and scans outward in fixed ring/angle order, so object placement cannot depend
/// on Bevy entity/query iteration order.
fn open_spot_near(map: &WorldMap, desired: Vec2, max_radius: f32, accept: impl Fn(Vec2) -> bool) -> Vec2 {
    if accept(desired) && is_position_free(map, desired, 0.0) {
        return desired;
    }
    let rings = (max_radius.max(0.5) * 2.0).ceil() as usize;
    for ring in 1..=rings {
        let radius = ring as f32 * 0.5;
        let steps = (12 + ring * 4).min(40);
        for step in 0..steps {
            let angle = step as f32 * std::f32::consts::TAU / steps as f32 + ring as f32 * 0.37;
            let candidate = desired + Vec2::new(angle.cos(), angle.sin()) * radius;
            if candidate.distance(desired) <= max_radius + 0.001
                && accept(candidate)
                && is_position_free(map, candidate, 0.0)
            {
                return candidate;
            }
        }
    }
    desired
}

/// Vault cores sit just beside the solid centerpiece of each landmark: close enough to read as
/// the vault, but reachable on foot. The small scan only repairs collisions from seeded jitter.
fn relay_vault_spot(map: &WorldMap, anchor: Vec2, arena: esports::FinalArena) -> Vec2 {
    let (offset, scan_radius) = match arena {
        // East edge of the temple platform (the center itself is a solid plinth).
        esports::FinalArena::Forest => (Vec2::new(17.0, 0.0), 4.0),
        // The radome array has an open court inside its fence gates.
        esports::FinalArena::Snow => (Vec2::ZERO, 6.0),
        // Just east of the lowest pyramid step.
        esports::FinalArena::Desert => (Vec2::new(24.0, 0.0), 4.0),
        // South of the bunker entrance, inside the sandbag gate lane.
        esports::FinalArena::Wasteland => (Vec2::new(0.0, -16.0), 4.0),
        esports::FinalArena::Loop => (Vec2::new(8.0, 0.0), 4.0),
    };
    open_spot_near(map, anchor + offset, scan_radius, |_| true)
}

/// Deposit ports ring Crown Spire at about 21m. Cardinal directions prefer the open bridge/road
/// lanes; the collision scan is bounded so the final radius remains in the requested 18-24m band.
fn relay_port_spot(map: &WorldMap, index: usize) -> Vec2 {
    let angle = index as f32 * std::f32::consts::FRAC_PI_2;
    let desired = Vec2::new(angle.cos(), angle.sin()) * 21.0;
    open_spot_near(map, desired, 3.5, |p| (18.0..=24.0).contains(&p.length()))
}

#[cfg(test)]
mod esports_helper_tests {
    use super::*;

    #[test]
    fn esports_weapon_stats_come_only_from_competitive_table() {
        for weapon in WeaponKind::ALL {
            let competitive = GameMode::Esports.weapon_stats(weapon);
            let expected = weapon.esports_stats();
            assert_eq!(competitive.damage, expected.damage);
            assert_eq!(competitive.fire_interval, expected.fire_interval);
            assert_eq!(competitive.mag, expected.mag);
            assert_eq!(competitive.reload, expected.reload);

            let classic = GameMode::Classic.weapon_stats(weapon);
            let standard = weapon.stats();
            assert_eq!(classic.damage, standard.damage);
            assert_eq!(classic.fire_interval, standard.fire_interval);
            assert_eq!(classic.mag, standard.mag);
            assert_eq!(classic.reload, standard.reload);
        }
    }

    #[test]
    fn objective_spots_are_collision_free_deterministic_and_in_bounds() {
        let homes = [
            (esports::FinalArena::Forest, "Sunken Doric Temple"),
            (esports::FinalArena::Snow, "Arctic Radome Array"),
            (esports::FinalArena::Desert, "Great Pyramid"),
            (esports::FinalArena::Wasteland, "Sector-4 Fallout Bunker"),
        ];
        for seed in [0, 1, 42, 0x5EED] {
            let map = WorldMap::generate(seed);
            for (arena, landmark) in homes {
                let anchor = landmark_or_anchor(&map, landmark, arena);
                let spot = relay_vault_spot(&map, anchor, arena);
                assert_eq!(spot, relay_vault_spot(&map, anchor, arena), "vault scan not deterministic");
                assert!(spot.distance(anchor) <= 30.0, "seed {seed}: {landmark} vault too far from anchor");
                assert!(is_position_free(&map, spot, 0.0), "seed {seed}: {landmark} vault blocked at {spot:?}");
            }
            for id in 0..esports::RELAY_COUNT {
                let spot = relay_port_spot(&map, id);
                assert_eq!(spot, relay_port_spot(&map, id), "port scan not deterministic");
                assert!((18.0..=24.0).contains(&spot.length()), "seed {seed}: port {id} radius {} out of range", spot.length());
                assert!(is_position_free(&map, spot, 0.0), "seed {seed}: port {id} blocked at {spot:?}");
            }
        }
    }

    #[test]
    fn tribute_gate_repairs_are_close_collision_free_and_deterministic() {
        for seed in [0, 1, 42, 0x5EED] {
            let map = WorldMap::generate(seed);
            for squad in 0..esports::ESPORTS_SQUADS {
                for member in 0..esports::ESPORTS_SQUAD_SIZE {
                    let gate = esports::gate_position(squad, member);
                    let spot = open_spot_near(&map, gate, 5.0, |_| true);
                    assert_eq!(spot, open_spot_near(&map, gate, 5.0, |_| true), "gate scan not deterministic");
                    assert!(spot.distance(gate) <= 5.001, "seed {seed}: gate {squad}/{member} moved {}", spot.distance(gate));
                    assert!(is_position_free(&map, spot, 0.0), "seed {seed}: gate {squad}/{member} blocked at {spot:?}");
                }
            }
        }
    }

    #[test]
    fn damage_ledger_applies_windows_and_latest_attacker_deterministically() {
        let mut world = World::new();
        let victim = world.spawn_empty().id();
        let mut ledger = DamageLedger::default();
        ledger.record(
            victim,
            DamageRecord { attacker_client_id: 7, attacker_squad: 2, amount: 30.0, at: 10.0 },
            esports::DAMAGE_CREDIT_WINDOW,
        );
        ledger.record(
            victim,
            DamageRecord { attacker_client_id: 9, attacker_squad: 3, amount: 20.0, at: 15.0 },
            esports::DAMAGE_CREDIT_WINDOW,
        );

        let recent = ledger.recent(victim, 22.0, esports::DAMAGE_CREDIT_WINDOW);
        assert_eq!(recent.len(), 2, "inclusive 12s window keeps both entries");
        assert_eq!(ledger.latest_attacker(victim, 22.0, esports::DAMAGE_CREDIT_WINDOW).unwrap().attacker_client_id, 9);
        let recent = ledger.recent(victim, 22.001, esports::DAMAGE_CREDIT_WINDOW);
        assert_eq!(recent.len(), 1);
        assert_eq!(recent[0].attacker_client_id, 9);

        ledger.record(
            victim,
            DamageRecord { attacker_client_id: 11, attacker_squad: 4, amount: 5.0, at: 30.0 },
            esports::DAMAGE_CREDIT_WINDOW,
        );
        let recent = ledger.recent(victim, 30.0, esports::DAMAGE_CREDIT_WINDOW);
        assert_eq!(recent.iter().map(|r| r.attacker_client_id).collect::<Vec<_>>(), vec![11], "recording also prunes entries older than the window");
    }
}

fn spawn_esports_entities(world: &mut World, arena: esports::FinalArena, center: Vec2) {
    // Remove any entities left by an interrupted previous competitive match before spawning fresh ones.
    for entity in {
        let mut q: QueryState<Entity, Or<(With<RelayCore>, With<RelayPort>, With<EsportsInfo>)>> = world.query_filtered();
        q.iter(world).collect::<Vec<_>>()
    } {
        if let Ok(e) = world.get_entity_mut(entity) {
            e.despawn();
        }
    }

    world.spawn(EsportsInfo {
        final_arena: arena.index() as u8,
        final_arena_name: arena.display_name().to_string(),
        final_center: center,
        match_time: 0.0,
        relays_unlocked: false,
        beacon_active: false,
        beacon_pos: Vec3::new(center.x, 0.0, center.y),
        beacon_progress: 0.0,
        beacon_progress_squad: None,
        beacon_claimed_by: None,
        squad_scores: vec![0.0; esports::SQUAD_COUNT],
        squad_alive: vec![0; esports::SQUAD_COUNT],
        squad_placements: vec![0; esports::SQUAD_COUNT],
    });

    let homes = [
        (esports::FinalArena::Forest, "Sunken Doric Temple"),
        (esports::FinalArena::Snow, "Arctic Radome Array"),
        (esports::FinalArena::Desert, "Great Pyramid"),
        (esports::FinalArena::Wasteland, "Sector-4 Fallout Bunker"),
    ];
    let mut positions = Vec::new();
    let mut port_positions = Vec::new();
    {
        let map = world.resource::<WorldMap>();
        for (home_arena, landmark) in homes {
            let anchor = landmark_or_anchor(map, landmark, home_arena);
            let spot = relay_vault_spot(map, anchor, home_arena);
            positions.push(Vec3::new(spot.x, 0.0, spot.y));
        }
        for id in 0..esports::RELAY_COUNT {
            let spot = relay_port_spot(map, id);
            port_positions.push(Vec3::new(spot.x, 0.0, spot.y));
        }
    }
    for (id, pos) in positions.into_iter().enumerate() {
        world.spawn(RelayCore {
            id: id as u8,
            state: RelayCoreState::Vault,
            home_pos: pos,
            pos,
            carrier_client_id: None,
            extractor_squad: None,
            channel: 0.0,
            channel_total: 0.0,
            channel_squad: None,
        });
    }
    for (id, pos) in port_positions.into_iter().enumerate() {
        world.spawn(RelayPort { id: id as u8, pos });
    }

    trigger_esports(world, EsportsEventKind::FinalArena, None, None);
}

fn add_squad_points(world: &mut World, squad: u8, points: f32) {
    if !points.is_finite() || points == 0.0 {
        return;
    }
    let mut updated = None;
    let mut q: QueryState<&mut EsportsInfo> = world.query();
    for mut info in q.iter_mut(world) {
        if let Some(score) = info.squad_scores.get_mut(squad as usize) {
            *score = esports::add_score(*score, points);
            updated = Some(*score);
        }
    }
    if let Some(total) = updated {
        endgame::event(world, || serde_json::json!({"type":"score", "squad":squad, "points":points, "total":total}));
    }
}

fn add_player_objective_points(world: &mut World, player: Entity, points: f32) {
    if let Ok(mut ent) = world.get_entity_mut(player)
        && let Some(mut score) = ent.get_mut::<PlayerScore>()
    {
        score.objective_points = esports::add_score(score.objective_points, points);
    }
}

fn start_match(world: &mut World) {
    let seed = world.resource::<ServerCfg>().seed;
    let mode = world.resource::<ServerCfg>().mode;
    let match_num = {
        let mut match_state = world.resource_mut::<MatchState>();
        match_state.match_num += 1;
        match_state.match_num
    };
    let zone_seed = seed ^ match_num.wrapping_mul(0x9E37_79B9);
    let final_arena = mode.esports().then(|| esports::final_arena_for_seed(zone_seed));
    // Prefer the actual generated landmark (including its seeded jitter) and fall back to the
    // canonical arena anchor when a map does not contain that landmark.
    let final_center = final_arena.map(|arena| {
        let map = world.resource::<WorldMap>();
        landmark_or_anchor(map, arena.display_name(), arena)
    });
    let zone = if let Some(center) = final_center {
        ZoneModel::Esports(ZoneState::new_esports(zone_seed, center))
    } else {
        ZoneModel::Standard(ZoneState::new(zone_seed))
    };
    let zinfo = zone.info();
    {
        let mut match_state = world.resource_mut::<MatchState>();
        match_state.zone = Some(zone);
        match_state.last_zone_phase = 0;
    }
    if let (Some(arena), Some(center)) = (final_arena, final_center) {
        world.resource_mut::<EsportsRuntime>().reset_for_match(arena, center);
        endgame::begin(world, seed, zone_seed, match_num, arena);
    }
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
    if let (Some(arena), Some(center)) = (final_arena, final_center) {
        spawn_esports_entities(world, arena, center);
    }
    if mode.esports() {
        power_weapons::spawn_pads(world);
    }

    // Reset and drop players.
    let world_mode = world.resource::<ServerCfg>().mode;
    let starter = world_mode.starter();
    let mut total = 0u8;
    let mut spawn_spots: Vec<(Entity, Vec2, Option<esports::SquadAssignment>)> = Vec::new();
    let mut starting_squad_counts = [0u8; esports::SQUAD_COUNT];
    if world_mode.esports() {
        let entrants = draft::launches(world);
        let map = world.resource::<WorldMap>();
        for (e, assignment, gate) in entrants {
            total += 1;
            if let Some(count) = starting_squad_counts.get_mut(assignment.squad as usize) {
                *count = count.saturating_add(1);
            }
            // Gate anchors are design geometry, not generation-aware spawn spots. Repair the
            // small fraction that intersect a seeded obstacle in a deterministic outward scan;
            // the trio keeps its public gate/member ordering and stays within a few metres.
            let spot = open_spot_near(map, esports::gate_position(gate as usize, assignment.member as usize), 5.0, |_| true);
            spawn_spots.push((e, spot, Some(assignment)));
        }
        let mut runtime = world.resource_mut::<EsportsRuntime>();
        for squad in 0..esports::SQUAD_COUNT {
            runtime.participating[squad] = starting_squad_counts[squad] > 0;
        }
        runtime.alive = starting_squad_counts;
    } else {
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
            spawn_spots.push((e, spot, None));
        }
    }
    let match_started_at = world.resource::<SimClock>().now;
    for (e, spot, assignment) in spawn_spots {
        if let Ok(mut ent) = world.get_entity_mut(e) {
            if let Some(mut net) = ent.get_mut::<NetTransform>() {
                net.pos = Vec3::new(spot.x, DROP_HEIGHT, spot.y);
                net.vel_y = 0.0;
                net.grounded = false;
            }
            if let Some(mut health) = ent.get_mut::<Health>() {
                *health = Health(MAX_HP);
            }
            if let Some(assignment) = assignment {
                ent.insert((Squad(assignment.squad), Shield(ESPORTS_START_SHIELD), PlayerScore::default()));
                ent.remove::<CarryingCore>();
                if let Some(mut sim) = ent.get_mut::<Sim>() {
                    sim.in_match = true;
                    sim.last_shot = match_started_at - 10.0;
                    sim.accepted_shots = 0;
                    sim.reload_end = None;
                    sim.medkit_ready_at = match_started_at;
                    // Treat match start as the beginning of the no-damage grace window; otherwise
                    // the starting 25-point shield would begin charging immediately on drop.
                    sim.last_damage_at = match_started_at;
                }
            }
            if let Some(mut lo) = ent.get_mut::<Loadout>() {
                *lo = Loadout {
                    slots: [Some(starter), None],
                    mags: [world_mode.weapon_stats(starter).mag, 0],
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
    endgame::record_roster(world);
}

fn spawn_loot(world: &mut World) {
    let mode = world.resource::<ServerCfg>().mode;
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
            let kind = mode.roll_loot(&mut rng);
            items.push((kind, Vec3::new(spot.x, 0.0, spot.y)));
        }
    }
    for (kind, pos) in items {
        world.spawn(LootItem { kind, pos });
    }
}


// ---------- esports objective simulation ----------

#[derive(Clone, Copy)]
struct PlayerSnap {
    entity: Entity,
    client_id: u64,
    squad: Option<u8>,
    pos: Vec3,
    state: PlayerState,
    in_match: bool,
    carrying: Option<u8>,
    last_damage_at: f32,
}

#[derive(Clone, Copy)]
struct ActionPlayer {
    entity: Entity,
    client_id: u64,
    state: PlayerState,
    pos: Vec3,
    squad: Option<u8>,
    interact_held: bool,
    sprint_held: bool,
    last_shot: f32,
    damage_serial: u32,
    channel_damage_serial: u32,
    channel_shot_at: f32,
    channel: Option<PlayerChannel>,
    revives_used: u8,
}

fn player_snapshots(world: &mut World) -> Vec<PlayerSnap> {
    let mut q: QueryState<(Entity, &Sim, &Player, &NetTransform, &PlayerState, Option<&Squad>, Option<&CarryingCore>)> = world.query();
    let mut out: Vec<_> = q
        .iter(world)
        .map(|(entity, sim, player, net, state, squad, carrying)| PlayerSnap {
            entity,
            client_id: player.client_id,
            squad: squad.map(|s| s.0),
            pos: net.pos,
            state: *state,
            in_match: sim.in_match,
            carrying: carrying.map(|c| c.0),
            last_damage_at: sim.last_damage_at,
        })
        .collect();
    out.sort_by_key(|p| p.client_id);
    out
}

fn trigger_esports(world: &mut World, kind: EsportsEventKind, squad: Option<u8>, relay: Option<u8>) {
    endgame::event(world, || serde_json::json!({"type":"objective", "kind":kind, "squad":squad, "relay":relay}));
    info!("esports event: {kind:?} squad={squad:?} relay={relay:?}");
    world.commands().server_trigger(ToClients {
        targets: SendTargets::All,
        message: EsportsEvent { kind, squad, relay },
    });
}

fn refresh_squad_lifecycle(world: &mut World) {
    if !world.resource::<ServerCfg>().mode.esports() {
        return;
    }
    let players = player_snapshots(world);
    let mut counts = [0u8; esports::SQUAD_COUNT];
    for player in &players {
        if player.in_match
            && let Some(squad) = player.squad
            && matches!(player.state, PlayerState::Alive | PlayerState::Downed | PlayerState::Dropping)
            && let Some(count) = counts.get_mut(squad as usize)
        {
            *count = count.saturating_add(1);
        }
    }

    let mut eliminated = Vec::new();
    {
        let mut runtime = world.resource_mut::<EsportsRuntime>();
        let mut newly_out = Vec::new();
        for squad in 0..esports::SQUAD_COUNT {
            if !runtime.participating[squad] || runtime.placement_awarded[squad] {
                continue;
            }
            let was_alive = runtime.alive[squad] > 0;
            let is_alive = counts[squad] > 0;
            if was_alive && !is_alive {
                newly_out.push(squad);
            }
        }
        // Deaths are often processed as a batch (zone ticks and multi-pellet weapons). Keep
        // placements unique and deterministic in that case: ascending squad ids fill the batch
        // from the worse placement downward, while the common single-elimination case remains
        // exactly `remaining squads + 1`.
        let remaining = (0..esports::SQUAD_COUNT).filter(|&other| runtime.participating[other] && counts[other] > 0).count();
        for (offset, squad) in newly_out.iter().copied().enumerate() {
            let placement = (remaining + newly_out.len() - offset).min(u8::MAX as usize) as u8;
            runtime.placement_awarded[squad] = true;
            runtime.placements[squad] = placement;
            eliminated.push((squad as u8, placement));
        }
        runtime.alive = counts;
    }

    for (squad, placement) in eliminated {
        add_squad_points(world, squad, esports::placement_points(placement) as f32);
        send_squad_result(world, squad, placement);
    }

    let runtime = world.resource::<EsportsRuntime>();
    let alive = runtime.alive;
    let placements = runtime.placements;
    let mut q: QueryState<&mut EsportsInfo> = world.query();
    for mut info in q.iter_mut(world) {
        info.squad_alive = alive.to_vec();
        info.squad_placements = placements.to_vec();
    }
}

fn send_squad_result(world: &mut World, squad: u8, placement: u8) {
    let score = {
        let mut q: QueryState<&EsportsInfo> = world.query();
        q.iter(world).next().and_then(|info| info.squad_scores.get(squad as usize).copied()).unwrap_or(0.0)
    };
    let mut q: QueryState<(&Sim, &Squad, &PlayerScore)> = world.query();
    endgame::event(world, || serde_json::json!({"type":"placement", "squad":squad, "placement":placement, "score":score}));
    let mut recipients: Vec<(Entity, PlayerScore)> = q
        .iter(world)
        .filter(|(sim, sq, _)| sim.in_match && sq.0 == squad)
        .map(|(sim, _, score)| (sim.client_entity, *score))
        .collect();
    recipients.sort_by_key(|(entity, _)| entity.index());
    for (client_entity, player_score) in recipients {
        world.commands().server_trigger(ToClients {
            targets: SendTargets::Single(ClientId::Client(client_entity)),
            message: EsportsMatchResult {
                squad,
                placement,
                match_score: score,
                elimination_credit: player_score.elimination_credit,
                objective_points: player_score.objective_points,
            },
        });
    }
}

fn tick_shields(world: &mut World) {
    let now = world.resource::<SimClock>().now;
    let mut q: QueryState<(&mut Shield, &Sim, &PlayerState)> = world.query();
    for (mut shield, sim, state) in q.iter_mut(world) {
        if *state != PlayerState::Alive {
            continue;
        }
        if now - sim.last_damage_at >= ESPORTS_SHIELD_DELAY && shield.0 < ESPORTS_MAX_SHIELD {
            shield.0 = (shield.0 + ESPORTS_SHIELD_RATE * TICK_DT).min(ESPORTS_MAX_SHIELD);
        }
    }
}

/// Elimination credit is scoped to the victim's current effective-health cycle. Once a victim is
/// back at the full 100 HP + 50 shield pool, older damage no longer contributes to a later death.
fn expire_full_health_damage(world: &mut World) {
    let mut full: Vec<Entity> = Vec::new();
    {
        let mut q: QueryState<(Entity, &Health, &Shield)> = world.query();
        for (entity, health, shield) in q.iter(world) {
            if health.0 >= MAX_HP - 0.001 && shield.0 >= ESPORTS_MAX_SHIELD - 0.001 {
                full.push(entity);
            }
        }
    }
    if full.is_empty() {
        return;
    }
    let mut ledger = world.resource_mut::<DamageLedger>();
    for victim in full {
        ledger.by_victim.remove(&victim);
    }
}

fn update_carried_and_dropped_cores(world: &mut World) {
    let now = world.resource::<SimClock>().now;
    let players = player_snapshots(world);
    let zone = world.query::<&ZoneInfo>().iter(world).next().copied();
    let mut outside_since = world.resource::<EsportsRuntime>().outside_since;
    let mut relocate = Vec::new();
    let mut drops = Vec::new();
    let mut resets = Vec::new();
    {
        let dropped_at = world.resource::<EsportsRuntime>().dropped_at;
        let mut q: QueryState<(Entity, &mut RelayCore)> = world.query();
        for (entity, mut core) in q.iter_mut(world) {
            if core.state == RelayCoreState::Carried {
                let carrier = core.carrier_client_id.and_then(|id| players.iter().find(|p| p.client_id == id));
                if let Some(carrier) = carrier.filter(|p| p.state == PlayerState::Alive && p.in_match && p.carrying == Some(core.id)) {
                    core.pos = carrier.pos + Vec3::Y * 0.9;
                } else {
                    let squad = carrier.and_then(|p| p.squad).or(core.extractor_squad);
                    let ground_pos = carrier.map(|p| Vec3::new(p.pos.x, 0.0, p.pos.z)).unwrap_or(Vec3::new(core.pos.x, 0.0, core.pos.z));
                    drops.push((core.id, squad, carrier.filter(|p| p.carrying == Some(core.id)).map(|p| p.entity)));
                    core.pos = ground_pos;
                    core.state = RelayCoreState::Dropped;
                    core.carrier_client_id = None;
                    core.channel = 0.0;
                    core.channel_total = 0.0;
                    core.channel_squad = None;
                }
            } else if core.state == RelayCoreState::Dropped
                && dropped_at.get(core.id as usize).copied().flatten().is_some_and(|at| now - at >= esports::RELAY_RESET_AFTER)
            {
                resets.push(core.id);
                core.state = RelayCoreState::Vault;
                core.pos = core.home_pos;
                // The extraction point and steal attribution last for the whole match.
                core.channel = 0.0;
                core.channel_total = 0.0;
                core.channel_squad = None;
            }
            let since = &mut outside_since[core.id as usize];
            if core.state == RelayCoreState::Dropped
                && let Some(zone) = zone
                && core.pos.xz().distance(zone.center) > zone.radius
            {
                if now - *since.get_or_insert(now) >= 5.0 {
                    relocate.push((entity, core.id, core.pos.xz(), zone));
                }
            } else {
                *since = None;
            }
        }
    }
    for (entity, id, pos, zone) in relocate {
        // Search inward from the nearest safe edge first, then around the center. Never
        // accept open_spot_near's unverified fallback if the circle has no walkable ground.
        let map = world.resource::<WorldMap>();
        let edge = zone.center + (pos - zone.center).normalize_or_zero() * (zone.radius - 1.0).max(0.0);
        let inside = |p: Vec2| p.distance(zone.center) <= zone.radius;
        let spot = [(edge, zone.radius.min(16.0)), (zone.center, zone.radius)].into_iter()
            .map(|(start, radius)| open_spot_near(map, start, radius, inside))
            .find(|&p| inside(p) && is_position_free(map, p, 0.0));
        if let Some(p) = spot {
            world.get_mut::<RelayCore>(entity).unwrap().pos = Vec3::new(p.x, 0.0, p.y);
            outside_since[id as usize] = None;
            world.resource_mut::<EsportsRuntime>().channels.retain(|c| c.relay != id);
        }
    }
    world.resource_mut::<EsportsRuntime>().outside_since = outside_since;
    if !drops.is_empty() || !resets.is_empty() {
        let mut runtime = world.resource_mut::<EsportsRuntime>();
        for (id, _, _) in &drops {
            if let Some(slot) = runtime.dropped_at.get_mut(*id as usize) {
                *slot = Some(now);
            }
        }
        for id in &resets {
            if let Some(slot) = runtime.dropped_at.get_mut(*id as usize) {
                *slot = None;
            }
        }
    }
    for (id, squad, entity) in drops {
        if let Some(entity) = entity
            && let Ok(mut ent) = world.get_entity_mut(entity)
        {
            ent.remove::<CarryingCore>();
        }
        trigger_esports(world, EsportsEventKind::RelayDropped, squad, Some(id));
    }
}

fn update_relay_channels(world: &mut World) {
    let players = player_snapshots(world);
    let relays: Vec<(Entity, RelayCore)> = {
        let mut q: QueryState<(Entity, &RelayCore)> = world.query();
        let mut out: Vec<_> = q.iter(world).map(|(e, c)| (e, *c)).collect();
        out.sort_by_key(|(_, c)| c.id);
        out
    };
    let ports: Vec<RelayPort> = {
        let mut q: QueryState<&RelayPort> = world.query();
        let mut out: Vec<_> = q.iter(world).copied().collect();
        out.sort_by_key(|p| p.id);
        out
    };
    let relays_unlocked = world.resource::<EsportsRuntime>().relays_unlocked;
    let channels = std::mem::take(&mut world.resource_mut::<EsportsRuntime>().channels);
    let mut active = Vec::new();
    let mut complete = Vec::new();
    for mut channel in channels {
        channel.progress += TICK_DT;
        let Some(player) = players.iter().find(|p| p.entity == channel.player).copied() else { continue };
        if !player.in_match || player.squad != Some(channel.squad) || player.state != PlayerState::Alive || player.last_damage_at > channel.last_damage_at {
            continue;
        }
        let Some((_, core)) = relays.iter().find(|(_, c)| c.id == channel.relay) else { continue };
        let valid = match channel.kind {
            ChannelKind::Extract(start_state) => {
                relays_unlocked
                    && core.state == start_state
                    && player.carrying.is_none()
                    && player.pos.distance(if core.state == RelayCoreState::Vault { core.home_pos } else { core.pos }) <= PICKUP_RANGE + 0.7
            }
            ChannelKind::Handoff { donor, donor_damage_at } => {
                core.state == RelayCoreState::Carried
                    && player.carrying.is_none()
                    && players.iter().any(|p| p.entity == donor && p.in_match && p.state == PlayerState::Alive
                        && p.squad == player.squad && core.carrier_client_id == Some(p.client_id) && p.carrying == Some(core.id)
                        && p.last_damage_at <= donor_damage_at && p.pos.distance(player.pos) <= PICKUP_RANGE + 0.5)
            }
            ChannelKind::Deposit => {
                core.state == RelayCoreState::Carried
                    && player.carrying == Some(core.id)
                    && core.carrier_client_id == Some(player.client_id)
                    && ports.iter().any(|port| player.pos.distance(port.pos) <= PICKUP_RANGE + 0.7)
            }
            ChannelKind::Revive | ChannelKind::Heal => false,
        };
        if !valid {
            continue;
        }
        // Avoid a whole extra fixed tick when repeated f32 additions round just below 2s/4s.
        if channel.progress + 0.00001 >= channel.total {
            complete.push((channel, player));
        } else {
            active.push(channel);
        }
    }
    world.resource_mut::<EsportsRuntime>().channels = active.clone();

    // Mirror channel progress onto relay entities for HUD/broadcast progress bars.
    let mut progress_by_relay: Vec<(u8, f32, f32, u8)> = active.iter().map(|c| (c.relay, c.progress, c.total, c.squad)).collect();
    progress_by_relay.sort_by_key(|(id, _, _, _)| *id);
    {
        let mut q: QueryState<&mut RelayCore> = world.query();
        for mut core in q.iter_mut(world) {
            if let Some((_, progress, total, squad)) = progress_by_relay.iter().find(|(id, _, _, _)| *id == core.id) {
                core.channel = *progress;
                core.channel_total = *total;
                core.channel_squad = Some(*squad);
            } else {
                core.channel = 0.0;
                core.channel_total = 0.0;
                core.channel_squad = None;
            }
        }
    }

    for (channel, player) in complete {
        complete_relay_channel(world, channel, player, &relays, &ports);
    }
}

fn complete_relay_channel(
    world: &mut World,
    channel: esports_mode::RelayChannel,
    player: PlayerSnap,
    relays: &[(Entity, RelayCore)],
    ports: &[RelayPort],
) {
    let Some((relay_entity, _)) = relays.iter().find(|(_, c)| c.id == channel.relay).copied() else { return };
    match channel.kind {
        ChannelKind::Extract(_) | ChannelKind::Handoff { .. } => {
            let first_extract = {
                let Some(mut core) = world.get_mut::<RelayCore>(relay_entity) else { return };
                let first_extract = core.extractor_squad.is_none();
                if first_extract {
                    core.extractor_squad = Some(channel.squad);
                }
                core.state = RelayCoreState::Carried;
                core.carrier_client_id = Some(player.client_id);
                core.pos = player.pos + Vec3::Y * 0.9;
                core.channel = 0.0;
                core.channel_total = 0.0;
                core.channel_squad = None;
                first_extract
            };
            if let ChannelKind::Handoff { donor, .. } = channel.kind {
                world.entity_mut(donor).remove::<CarryingCore>();
            }
            world.entity_mut(player.entity).insert(CarryingCore(channel.relay));
            {
                let mut runtime = world.resource_mut::<EsportsRuntime>();
                runtime.dropped_at[channel.relay as usize] = None;
                runtime.outside_since[channel.relay as usize] = None;
            }
            if first_extract {
                add_squad_points(world, channel.squad, esports::relay_extract_points() as f32);
                add_player_objective_points(world, player.entity, esports::relay_extract_points() as f32);
            }
            trigger_esports(world, EsportsEventKind::RelayExtracted, Some(channel.squad), Some(channel.relay));
        }
        ChannelKind::Deposit => {
            let port_pos = ports
                .iter()
                .min_by(|a, b| {
                    a.pos.distance(player.pos).partial_cmp(&b.pos.distance(player.pos)).unwrap_or(std::cmp::Ordering::Equal)
                })
                .map(|p| p.pos)
                .unwrap_or(player.pos);
            let mut stolen = false;
            if let Ok(mut ent) = world.get_entity_mut(relay_entity)
                && let Some(mut core) = ent.get_mut::<RelayCore>()
            {
                stolen = core.extractor_squad.is_some_and(|s| s != channel.squad);
                core.state = RelayCoreState::Deposited;
                core.pos = port_pos;
                core.carrier_client_id = None;
                core.channel = 0.0;
                core.channel_total = 0.0;
                core.channel_squad = None;
            }
            if let Ok(mut ent) = world.get_entity_mut(player.entity) {
                ent.remove::<CarryingCore>();
            }
            let points = esports::relay_deposit_points() as f32 + if stolen { esports::relay_steal_bonus() as f32 } else { 0.0 };
            add_squad_points(world, channel.squad, points);
            add_player_objective_points(world, player.entity, points);
            // Deposit reward: instant shield recharge for nearby squadmates.
            let mut q: QueryState<(&Squad, &NetTransform, &PlayerState, &mut Shield)> = world.query();
            for (sq, net, state, mut shield) in q.iter_mut(world) {
                if sq.0 == channel.squad && *state == PlayerState::Alive && net.pos.distance(port_pos) <= 20.0 {
                    shield.0 = ESPORTS_MAX_SHIELD;
                }
            }
            trigger_esports(world, if stolen { EsportsEventKind::RelayStolen } else { EsportsEventKind::RelayDeposited }, Some(channel.squad), Some(channel.relay));
        }
        ChannelKind::Revive | ChannelKind::Heal => return,
    }
}

fn update_player_channels(world: &mut World) {
    let now = world.resource::<SimClock>().now;
    let relay_busy: Vec<Entity> = world.resource::<EsportsRuntime>().channels.iter().map(|channel| channel.player).collect();
    let mut players: Vec<ActionPlayer> = {
        let mut q: QueryState<(
            Entity,
            &Player,
            &PlayerState,
            &NetTransform,
            Option<&Squad>,
            &Sim,
            Option<&PlayerChannel>,
            Option<&RevivesUsed>,
        )> = world.query();
        q.iter(world).map(|(entity, player, state, net, squad, sim, channel, revives)| ActionPlayer {
            entity,
            client_id: player.client_id,
            state: *state,
            pos: net.pos,
            squad: squad.map(|squad| squad.0),
            interact_held: sim.interact_held,
            sprint_held: sim.sprint_held,
            last_shot: sim.last_shot,
            damage_serial: sim.damage_serial,
            channel_damage_serial: sim.channel_started_damage_serial,
            channel_shot_at: sim.channel_started_shot_at,
            channel: channel.copied(),
            revives_used: revives.map(|revives| revives.0).unwrap_or(0),
        }).collect()
    };
    players.sort_by_key(|player| player.client_id);

    let mut reserved_targets: Vec<u64> = players.iter().filter_map(|player| {
        player.channel.filter(|channel| channel.kind == PlayerChannelKind::Revive).and_then(|channel| channel.target_client_id)
    }).collect();
    reserved_targets.sort_unstable();
    reserved_targets.dedup();
    let mut revived_targets = Vec::new();

    for player in &players {
        let Some(mut channel) = player.channel else { continue };
        if player.state != PlayerState::Alive {
            if let Ok(mut entity) = world.get_entity_mut(player.entity) {
                entity.remove::<PlayerChannel>();
            }
            continue;
        }
        let server_kind = match channel.kind {
            PlayerChannelKind::Revive => ChannelKind::Revive,
            PlayerChannelKind::Medkit => ChannelKind::Heal,
        };
        if server_kind == ChannelKind::Revive {
            let target = channel.target_client_id.and_then(|client_id| players.iter().find(|target| target.client_id == client_id));
            let valid = player.interact_held
                && player.last_shot <= player.channel_shot_at + 0.001
                && target.is_some_and(|target| {
                target.state == PlayerState::Downed
                    && player.squad.is_some()
                    && player.squad == target.squad
                    && player.pos.distance(target.pos) <= PICKUP_RANGE + 0.5
            });
            if !valid {
                if let Ok(mut entity) = world.get_entity_mut(player.entity) {
                    entity.remove::<PlayerChannel>();
                }
                continue;
            }
            channel.progress = (channel.progress + TICK_DT).min(channel.total);
            if channel.progress >= channel.total {
                if let Some(target) = target {
                    if let Ok(mut entity) = world.get_entity_mut(target.entity) {
                        if let Some(mut state) = entity.get_mut::<PlayerState>() {
                            *state = PlayerState::Alive;
                        }
                        if let Some(mut health) = entity.get_mut::<Health>() {
                            health.0 = REVIVE_HP;
                        }
                        if let Some(mut shield) = entity.get_mut::<Shield>() {
                            shield.0 = 0.0;
                        }
                        if let Some(mut sim) = entity.get_mut::<Sim>() {
                            sim.last_damage_at = now;
                        }
                        entity.remove::<Downed>();
                        entity.insert(RevivesUsed(target.revives_used.saturating_add(1)));
                    }
                    revived_targets.push(target.client_id);
                    info!("revived client {} from squadmate {}", target.client_id, player.client_id);
                }
                if let Ok(mut entity) = world.get_entity_mut(player.entity) {
                    entity.remove::<PlayerChannel>();
                }
            } else if let Ok(mut entity) = world.get_entity_mut(player.entity) {
                entity.insert(channel);
            }
        } else {
            let cancelled = sotd_shared::downed::heal_channel_cancelled(
                player.damage_serial != player.channel_damage_serial,
                player.last_shot > player.channel_shot_at + 0.001,
                player.sprint_held,
            );
            if cancelled {
                if let Ok(mut entity) = world.get_entity_mut(player.entity) {
                    entity.remove::<PlayerChannel>();
                }
                continue;
            }
            let previous = channel.progress;
            channel.progress = (channel.progress + TICK_DT).min(channel.total);
            let healing = MEDKIT_HEAL * (channel.progress - previous) / channel.total.max(0.001);
            if let Ok(mut entity) = world.get_entity_mut(player.entity) {
                if let Some(mut health) = entity.get_mut::<Health>() {
                    health.0 = (health.0 + healing).min(MAX_HP);
                }
                if channel.progress >= channel.total {
                    entity.remove::<PlayerChannel>();
                } else {
                    entity.insert(channel);
                }
            }
        }
    }

    for player in &players {
        if player.state != PlayerState::Alive
            || !player.interact_held
            || player.channel.is_some()
            || player.squad.is_none()
            || relay_busy.contains(&player.entity)
        {
            continue;
        }
        let target = players.iter()
            .filter(|target| {
                target.state == PlayerState::Downed
                    && target.squad == player.squad
                    && !reserved_targets.contains(&target.client_id)
                    && !revived_targets.contains(&target.client_id)
                    && player.pos.distance(target.pos) <= PICKUP_RANGE + 0.5
            })
            .min_by(|a, b| player.pos.distance(a.pos).total_cmp(&player.pos.distance(b.pos)));
        let Some(target) = target else { continue };
        let total = sotd_shared::downed::revive_channel_seconds(target.revives_used);
        if let Ok(mut entity) = world.get_entity_mut(player.entity) {
            entity.insert(PlayerChannel {
                kind: PlayerChannelKind::Revive,
                progress: 0.0,
                total,
                target_client_id: Some(target.client_id),
            });
            if let Some(mut sim) = entity.get_mut::<Sim>() {
                sim.channel_started_shot_at = sim.last_shot;
            }
        }
        reserved_targets.push(target.client_id);
        info!("revive channel started: client {} -> {} ({total:.0}s)", player.client_id, target.client_id);
    }
}

fn update_beacon(world: &mut World) {
    let Some(zone) = world.resource::<MatchState>().zone.as_ref() else { return };
    let zone_phase = zone.phase();
    if zone_phase < esports::BEACON_PHASE {
        return;
    }
    let beacon_xz = {
        let runtime = world.resource::<EsportsRuntime>();
        if runtime.final_arena.is_none() {
            return;
        }
        // Use the generated landmark position selected at match start, not the canonical
        // unjittered anchor; this is the same center the esports zone is biased toward.
        runtime.final_center
    };
    let beacon_pos = Vec3::new(beacon_xz.x, 0.0, beacon_xz.y);
    let players = player_snapshots(world);
    let mut present = [0u8; esports::SQUAD_COUNT];
    for player in players.iter().filter(|p| p.state == PlayerState::Alive) {
        if let Some(squad) = player.squad
            && player.pos.distance(beacon_pos) <= endgame::BEACON_RADIUS
        {
            present[squad as usize] = present[squad as usize].saturating_add(1);
        }
    }
    let controlling: Vec<u8> = (0..esports::SQUAD_COUNT as u8).filter(|s| present[*s as usize] > 0).collect();
    let mut claim = None;
    let mut progress_squad = None;
    let mut progress = 0.0;
    {
        let mut runtime = world.resource_mut::<EsportsRuntime>();
        if !runtime.beacon_announced {
            runtime.beacon_announced = true;
            claim = Some((None, EsportsEventKind::BeaconActive));
        }
        if controlling.len() == 1 && runtime.beacon_claimed.is_none() {
            let squad = controlling[0];
            let next = (runtime.beacon_progress(squad) + TICK_DT).min(esports::BEACON_CONTROL_TARGET);
            runtime.beacon_progress[squad as usize] = next;
            progress_squad = Some(squad);
            progress = next;
            if next >= esports::BEACON_CONTROL_TARGET {
                runtime.beacon_claimed = Some(squad);
                claim = Some((Some(squad), EsportsEventKind::BeaconClaimed));
            }
        }
    }
    if matches!(claim, Some((None, EsportsEventKind::BeaconActive))) {
        trigger_esports(world, EsportsEventKind::BeaconActive, None, None);
    }
    if let Some((Some(squad), EsportsEventKind::BeaconClaimed)) = claim {
        add_squad_points(world, squad, esports::beacon_points() as f32);
        trigger_esports(world, EsportsEventKind::BeaconClaimed, Some(squad), None);
    }

    let claimed = world.resource::<EsportsRuntime>().beacon_claimed;
    let mut q: QueryState<&mut EsportsInfo> = world.query();
    for mut info in q.iter_mut(world) {
        info.beacon_active = true;
        info.beacon_pos = beacon_pos;
        info.beacon_progress = progress;
        info.beacon_progress_squad = progress_squad;
        info.beacon_claimed_by = claimed;
    }
}

fn tick_esports(world: &mut World) {
    if !world.resource::<ServerCfg>().mode.esports() {
        return;
    }
    let in_progress = world
        .query_filtered::<&MatchInfo, ()>()
        .iter(world)
        .next()
        .map(|m| matches!(m.phase, MatchPhase::InProgress))
        .unwrap_or(false);
    if !in_progress {
        return;
    }

    let mut unlock = false;
    let relay_unlock_at = world.resource::<ServerCfg>().relay_unlock_at;
    {
        let mut runtime = world.resource_mut::<EsportsRuntime>();
        runtime.match_time += TICK_DT;
        if !runtime.relays_unlocked && runtime.match_time >= relay_unlock_at {
            runtime.relays_unlocked = true;
            unlock = true;
        }
    }
    if unlock {
        trigger_esports(world, EsportsEventKind::RelaysUnlocked, None, None);
    }

    tick_shields(world);
    expire_full_health_damage(world);
    update_carried_and_dropped_cores(world);
    update_relay_channels(world);
    update_player_channels(world);
    update_beacon(world);
    let match_time = world.resource::<endgame::Endgame>().seconds() as f32;
    let relays_unlocked = world.resource::<EsportsRuntime>().relays_unlocked;
    let mut q: QueryState<&mut EsportsInfo> = world.query();
    for mut info in q.iter_mut(world) {
        info.match_time = match_time;
        info.relays_unlocked = relays_unlocked;
    }
    power_weapons::tick(world, match_time);
}

// ---------- client events ----------

fn client_player_entity(world: &mut World, client_id: ClientId) -> Option<Entity> {
    let ClientId::Client(client_entity) = client_id else { return None };
    let mut q: QueryState<(Entity, &Sim)> = world.query();
    q.iter(world).find(|(_, sim)| sim.client_entity == client_entity).map(|(e, _)| e)
}

fn on_join(
    trigger: On<FromClient<JoinLobby>>,
    mut commands: Commands,
    cfg: Res<ServerCfg>,
    caster_policy: Res<caster::CasterPolicy>,
    manifest: Option<Res<room_seats::Manifest>>,
    match_info: Query<&MatchInfo>,
    mut join_counter: ResMut<JoinCounter>,
    mut players: Query<(Entity, &mut Sim, &mut Player, &mut PlayerState)>,
) {
    let ClientId::Client(client_entity) = trigger.client_id else { return };
    let lobby_open = matches!(match_info.single().map(|m| &m.phase), Ok(MatchPhase::Lobby { .. }));
    // The public squad hint at join time is based on the currently joined non-watcher roster.
    // Match start re-enumerates the same deterministic order and compacts holes left by leavers.
    let (competitors, watchers) = players.iter()
        .filter(|(_, sim, _, _)| sim.joined)
        .map(|(_, sim, _, _)| sim.join_index.is_some())
        .fold((0, 0), |(c, w), competitor| if competitor { (c + 1, w) } else { (c, w + 1) });
    let assignment = manifest.as_ref().and_then(|m| m.authorize(&trigger.message));
    let reserved = assignment.map(|r| r.slot);
    let reservation_ok = !(cfg.private && cfg.mode.esports()) || reserved.is_some_and(|slot|
        !players.iter().any(|(_,sim,_,_)| sim.private_slot == Some(slot)));
    for (entity, mut sim, mut player, mut state) in &mut players {
        if sim.client_entity != client_entity || sim.joined || sim.join_refused {
            continue;
        }
        if !reservation_ok || !caster_policy.allows(cfg.mode, &trigger.message) {
            sim.join_refused = true;
            commands.write_message(DisconnectRequest { client: client_entity });
            return;
        }
        if cfg.mode.esports() && !esports_seat_available(trigger.message.watch_only, competitors, watchers) {
            let role = if trigger.message.watch_only { "observer" } else { "competitor" };
            info!("refusing client {}: esports {role} seats full", player.client_id);
            sim.join_refused = true; // Ignore additional join requests until transport disconnects.
            commands.write_message(DisconnectRequest { client: client_entity });
            return;
        }
        sim.joined = true;
        sim.private_slot = reserved;
        let name: String = assignment.map_or(&trigger.message.name, |r| &r.name).chars()
            .filter(|c| !c.is_control())
            .skip_while(|c| c.is_whitespace())
            .take(24)
            .collect();
        let name = name.trim_end();
        player.name = if name.is_empty() { "Survivor" } else { name }.to_owned();
        player.is_bot = trigger.message.is_bot;
        if trigger.message.watch_only {
            info!("client {} joined watch-only", player.client_id);
            continue;
        }
        if sim.join_index.is_none() {
            sim.join_index = Some(join_counter.0);
            join_counter.0 = join_counter.0.saturating_add(1);
        }
        if cfg.mode.esports() {
            let squad = esports::squad_for_join_index(reserved.map_or(competitors, usize::from));
            commands.entity(entity).insert((Squad(squad), Shield(ESPORTS_START_SHIELD), PlayerScore::default()));
        }
        commands.entity(entity).remove::<Watcher>();
        if lobby_open {
            *state = PlayerState::Lobby;
        }
        info!("client {} joined", player.client_id);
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
    let (weapon, shooter_pos, shooter_net_id, shooter_squad) = {
        let ent = world.entity(shooter);
        let state = ent.get::<PlayerState>().copied().unwrap_or_default();
        if state != PlayerState::Alive {
            return;
        }
        let loadout = ent.get::<Loadout>().copied().unwrap_or_default();
        let sim = ent.get::<Sim>().unwrap();
        let Some(weapon) = loadout.active_weapon() else { return };
        let stats = world.resource::<ServerCfg>().mode.weapon_stats(weapon);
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
        (weapon, pos, ent.get::<Player>().map(|p| p.client_id).unwrap_or(0), ent.get::<Squad>().map(|s| s.0))
    };

    let esports_mode = world.resource::<ServerCfg>().mode.esports();
    let profile = if esports_mode { sotd_shared::esports_ballistics::base_profile(weapon) } else { None };
    let mut shot_ordinal = 0;
    // Consume ammo and advance the shooter's pattern only after validation.
    if let Ok(mut ent) = world.get_entity_mut(shooter) {
        if let Some(mut lo) = ent.get_mut::<Loadout>() {
            let slot = lo.active as usize;
            lo.mags[slot] = lo.mags[slot].saturating_sub(1);
        }
        if let Some(mut sim) = ent.get_mut::<Sim>() {
            sim.last_shot = now;
            if esports_mode {
                shot_ordinal = sim.accepted_shots;
                sim.accepted_shots = sim.accepted_shots.wrapping_add(1);
            }
        }
    }

    let stats = world.resource::<ServerCfg>().mode.weapon_stats(weapon);
    let dir_n = fire.dir.normalize_or_zero();
    pressure::gunshot(world, shooter, shooter_pos.xz(), weapon);
    if esports_mode && weapon == WeaponKind::RocketLauncher {
        power_weapons::launch_rocket(
            world,
            shooter,
            shooter_net_id,
            shooter_squad,
            shooter_pos + Vec3::Y * MUZZLE_HEIGHT,
            dir_n,
        );
        return;
    }

    // Snapshot other players for raycasts.
    let targets: Vec<(Entity, Vec3)> = {
        let mut q: QueryState<(Entity, &NetTransform, &PlayerState, Option<&Squad>)> = world.query();
        q.iter(world)
            .filter(|(e, _, s, squad)| {
                *e != shooter
                    && (**s == PlayerState::Alive || (esports_mode && **s == PlayerState::Downed))
                    && !(esports_mode && shooter_squad.is_some() && squad.is_some_and(|sq| Some(sq.0) == shooter_squad))
            })
            .map(|(e, n, _, _)| (e, n.pos))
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
        for pellet in 0..stats.pellets {
            let dir = if esports_mode && weapon == WeaponKind::HeavyShotgun {
                power_weapons::heavy_pellet_dir(base_dir, stats.spread, pellet as usize)
            } else if let Some(p) = profile {
                p.direction(base_dir, stats.spread, shot_ordinal, pellet)
            } else if stats.spread > 0.0 {
                jitter_dir(&mut rng.0, base_dir, stats.spread)
            } else {
                base_dir
            };
            let limit = raycast_world(map, muzzle, dir, stats.range).map(|h| h.dist).unwrap_or(stats.range);
            let hits = shot_hits(weapon, muzzle, dir, limit, targets.iter().copied());
            let end = hits[1].or(hits[0]).map_or(limit, |(_, d, _)| d);
            tracers.push(muzzle + dir * end);
            for (e, distance, head) in hits.into_iter().flatten() {
                let damage = if esports_mode && weapon == WeaponKind::HeavyShotgun {
                    stats.damage * power_weapons::heavy_damage_scale(distance)
                } else if let Some(p) = profile {
                    p.damage(stats.damage, distance, head)
                } else {
                    stats.damage * if head { weapon.headshot_multiplier() } else { 1.0 }
                };
                pellet_hits.push((e, head, damage));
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
        let damage_amount = *dmg;
        // Credit only effective health/shield removal. Overkill and damage beyond the remaining
        // pool must not distort the proportional elimination ledger.
        let mut effective_damage = damage_amount;
        let mut died = false;
        if let Ok(mut ent) = world.get_entity_mut(*e) {
            if esports_mode {
                effective_damage = 0.0;
                let downed_state = ent.get::<PlayerState>().is_some_and(|state| *state == PlayerState::Downed);
                if downed_state {
                    if let Some(mut downed) = ent.get_mut::<Downed>() {
                        let result = sotd_shared::downed::damage_downed_pool(downed.hp, damage_amount);
                        downed.hp = result.remaining_hp;
                        effective_damage = result.applied;
                        died = result.eliminated;
                    }
                } else {
                    let mut remaining = damage_amount;
                    if let Some(mut shield) = ent.get_mut::<Shield>() {
                        let absorbed = shield.0.max(0.0).min(remaining);
                        shield.0 -= absorbed;
                        remaining -= absorbed;
                        effective_damage += absorbed;
                    }
                    if let Some(mut health) = ent.get_mut::<Health>() {
                        let hp_loss = remaining.min(health.0.max(0.0));
                        health.0 -= remaining;
                        effective_damage += hp_loss;
                        if health.0 <= 0.0 {
                            died = true;
                        }
                    }
                }
                if effective_damage > 0.0
                    && let Some(mut sim) = ent.get_mut::<Sim>()
                {
                    sim.last_damage_at = now;
                    sim.damage_serial = sim.damage_serial.wrapping_add(1);
                }
            } else if let Some(mut health) = ent.get_mut::<Health>() {
                health.0 -= damage_amount;
                if health.0 <= 0.0 {
                    died = true;
                }
            }
        }
        if esports_mode && effective_damage > 0.0 {
            pressure::pvp(world, shooter, *e, effective_damage);
            world.resource_mut::<DamageLedger>().record(
                *e,
                DamageRecord {
                    attacker_client_id: shooter_net_id,
                    attacker_squad: shooter_squad.unwrap_or(0),
                    amount: effective_damage,
                    at: now,
                },
                esports::DAMAGE_CREDIT_WINDOW,
            );
            if let Ok(mut shooter_ent) = world.get_entity_mut(shooter)
                && let Some(mut score) = shooter_ent.get_mut::<PlayerScore>()
            {
                score.damage_dealt += effective_damage;
            }
        }
        if died {
            killed.push(*e);
        }
    }

    let mut eliminated = Vec::new();
    let killer_name = world.entity(shooter).get::<Player>().map(|p| p.name.clone()).unwrap_or_default();
    for victim in killed {
        let cause = KillCause::Weapon(weapon);
        let was_downed = world.get::<PlayerState>(victim).is_some_and(|state| *state == PlayerState::Downed);
        let died = if was_downed {
            handle_death(world, victim, cause, Some((killer_name.clone(), weapon, shooter, shooter_net_id)));
            true
        } else {
            down_or_eliminate(world, victim, cause, Some((killer_name.clone(), weapon, shooter, shooter_net_id)))
        };
        if died {
            eliminated.push(victim);
        }
    }
    if !eliminated.is_empty() {
        if let Ok(mut ent) = world.get_entity_mut(shooter) {
            if let Some(mut k) = ent.get_mut::<Kills>() {
                k.0 += eliminated.len() as u16;
            }
        }
    }
    sight::send_shot(world, shooter_squad, &pellet_hits, ShotFired {
        shooter_client_id: shooter_net_id, weapon, from: muzzle, to: tracers.first().copied().unwrap_or(aim_point), hit: any_hit,
    });
    if any_hit {
        world.commands().server_trigger(ToClients {
            targets: SendTargets::Single(ClientId::Client(client_entity)),
            message: HitMarker { headshot: any_head, killed: !eliminated.is_empty() },
        });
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

fn on_reload(trigger: On<FromClient<Reload>>, cfg: Res<ServerCfg>, mut players: Query<(&Sim, &PlayerState, &mut Loadout)>) {
    let ClientId::Client(client_entity) = trigger.client_id else { return };
    for (sim, state, mut loadout) in &mut players {
        if sim.client_entity != client_entity || *state == PlayerState::Downed {
            continue;
        }
        let Some(weapon) = loadout.active_weapon() else { continue };
        let slot = loadout.active as usize;
        if matches!(weapon, WeaponKind::RailSniper | WeaponKind::RocketLauncher) {
            continue;
        }
        if !loadout.reloading && loadout.mags[slot] < cfg.mode.weapon_stats(weapon).mag && loadout.reserve > 0 {
            loadout.reloading = true;
        }
    }
}

fn on_pickup(
    trigger: On<FromClient<Pickup>>,
    mut commands: Commands,
    cfg: Res<ServerCfg>,
    mut runtime: ResMut<EsportsRuntime>,
    relays: Query<&RelayCore>,
    ports: Query<&RelayPort>,
    mut players: Query<(
        Entity,
        &Sim,
        &NetTransform,
        &PlayerState,
        &mut Loadout,
        Option<&Squad>,
        Option<&CarryingCore>,
        Option<&PlayerChannel>,
    )>,
    carriers: Query<(Entity, &Player, &Sim, &PlayerState, &Squad, &NetTransform, &CarryingCore)>,
    mut pads: Query<&mut PowerPad>,
    loot: Query<(Entity, &LootItem, Option<&power_weapons::PowerPickup>)>,
) {
    let ClientId::Client(client_entity) = trigger.client_id else { return };
    for (entity, sim, net, state, mut loadout, squad, carrying, player_channel) in &mut players {
        if sim.client_entity != client_entity || *state != PlayerState::Alive {
            continue;
        }
        if player_channel.is_some() {
            return;
        }
        // Crownfall objectives share the interact key and take priority over floor loot.
        if cfg.mode.esports() && sim.in_match
            && let Some(squad) = squad.map(|s| s.0)
            && !runtime.channels.iter().any(|c| c.player == entity)
        {
            if let Some(carried) = carrying.map(|c| c.0) {
                if !runtime.channels.iter().any(|c| c.relay == carried)
                    && ports.iter().any(|port| port.pos.distance(net.pos) <= PICKUP_RANGE + 0.5)
                {
                    runtime.channels.push(esports_mode::RelayChannel {
                        player: entity,
                        squad,
                        relay: carried,
                        kind: ChannelKind::Deposit,
                        progress: 0.0,
                        total: esports::RELAY_DEPOSIT_CHANNEL,
                        last_damage_at: sim.last_damage_at,
                    });
                    return;
                }
            } else {
                // The recipient initiates a handoff. Pin the actual donor (not the core's
                // last replicated position) so either player's movement or damage cancels it.
                let donor = carriers.iter().filter_map(|(e, p, donor_sim, state, sq, donor_net, core)| {
                    let distance = donor_net.pos.distance(net.pos);
                    (*state == PlayerState::Alive && donor_sim.in_match && sq.0 == squad
                        && distance <= PICKUP_RANGE + 0.5 && !runtime.channels.iter().any(|c| c.relay == core.0)
                        && relays.iter().any(|r| r.id == core.0 && r.state == RelayCoreState::Carried
                            && r.carrier_client_id == Some(p.client_id)))
                        .then_some((distance, core.0, e, donor_sim.last_damage_at))
                }).min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
                if let Some((_, relay, donor, donor_damage_at)) = donor {
                    runtime.channels.push(esports_mode::RelayChannel {
                        player: entity, squad, relay,
                        kind: ChannelKind::Handoff { donor, donor_damage_at },
                        progress: 0.0, total: esports::RELAY_HANDOFF_CHANNEL, last_damage_at: sim.last_damage_at,
                    });
                    return;
                }
                let mut candidate = None;
                for core in &relays {
                    if !matches!(core.state, RelayCoreState::Vault | RelayCoreState::Dropped) {
                        continue;
                    }
                    if core.state == RelayCoreState::Vault && !runtime.relays_unlocked {
                        continue;
                    }
                    if runtime.channels.iter().any(|c| c.relay == core.id) {
                        continue;
                    }
                    let pos = if core.state == RelayCoreState::Vault { core.home_pos } else { core.pos };
                    let distance = pos.distance(net.pos);
                    if distance <= PICKUP_RANGE + 0.5 && candidate.as_ref().map(|(_, best, _, _)| distance < *best).unwrap_or(true) {
                        let total = if core.state == RelayCoreState::Vault { esports::RELAY_EXTRACT_CHANNEL } else { esports::RELAY_HANDOFF_CHANNEL };
                        candidate = Some((core.id, distance, total, core.state));
                    }
                }
                if let Some((relay, _, total, state)) = candidate {
                    runtime.channels.push(esports_mode::RelayChannel {
                        player: entity,
                        squad,
                        relay,
                        kind: ChannelKind::Extract(state),
                        progress: 0.0,
                        total,
                        last_damage_at: sim.last_damage_at,
                    });
                    return;
                }
            }
        }
        let mut best: Option<(Entity, LootItem, Option<power_weapons::PowerPickup>, f32)> = None;
        for (e, item, power_pickup) in &loot {
            let d = item.pos.distance(net.pos);
            if d <= PICKUP_RANGE && best.as_ref().map(|(_, _, _, bd)| d < *bd).unwrap_or(true) {
                best = Some((e, *item, power_pickup.copied(), d));
            }
        }
        let Some((loot_e, item, power_pickup, _)) = best else { return };
        if cfg.mode.esports()
            && let Some(power_pickup) = power_pickup
            && let Some(mut pad) = pads.iter_mut().find(|pad| pad.id == power_pickup.pad_id)
        {
            power_weapons::begin_cooldown(&mut pad, runtime.match_time);
            info!("power weapon picked up: {}", pad.kind.name());
        }
        match item.kind {
            LootKind::Weapon(w, mag) => {
                let empty = (0..2).find(|s| loadout.slots[*s].is_none());
                if let Some(slot) = empty {
                    loadout.slots[slot] = Some(w);
                    loadout.mags[slot] = mag;
                } else {
                    let slot = loadout.active as usize;
                    if let Some(old) = loadout.slots[slot] {
                        let old_item = LootKind::Weapon(old, loadout.mags[slot]);
                        if cfg.mode.esports() {
                            power_weapons::mark_drop(&mut commands, old_item, net.pos, runtime.match_time);
                        } else {
                            commands.spawn(LootItem { kind: old_item, pos: net.pos });
                        }
                    }
                    loadout.slots[slot] = Some(w);
                    loadout.mags[slot] = mag;
                }
            }
            LootKind::Ammo(n) => loadout.reserve = loadout.reserve.saturating_add(n),
            LootKind::Medkit => {
                if cfg.mode.esports() && loadout.medkits >= 2 {
                    return;
                }
                loadout.medkits = loadout.medkits.saturating_add(1);
            }
        }
        commands.entity(loot_e).despawn();
        return;
    }
}

fn on_switch_weapon(trigger: On<FromClient<SwitchWeapon>>, mut players: Query<(&Sim, &PlayerState, &mut Loadout)>) {
    let ClientId::Client(client_entity) = trigger.client_id else { return };
    for (sim, state, mut loadout) in &mut players {
        if sim.client_entity == client_entity && *state != PlayerState::Downed {
            let slot = trigger.message.0;
            if slot < 2 && loadout.slots[slot as usize].is_some() {
                loadout.active = slot;
                loadout.reloading = false;
            }
        }
    }
}

fn on_use_medkit(
    trigger: On<FromClient<UseMedkit>>,
    mut commands: Commands,
    cfg: Res<ServerCfg>,
    clock: Res<SimClock>,
    runtime: Res<EsportsRuntime>,
    mut players: Query<(Entity, &mut Sim, &PlayerState, &mut Health, &mut Loadout, Option<&PlayerChannel>)>,
) {
    let ClientId::Client(client_entity) = trigger.client_id else { return };
    for (entity, mut sim, state, mut health, mut loadout, channel) in &mut players {
        if sim.client_entity != client_entity || *state != PlayerState::Alive {
            continue;
        }
        if loadout.medkits > 0 && clock.now >= sim.medkit_ready_at && health.0 < MAX_HP {
            if cfg.mode.esports() {
                if channel.is_some() || runtime.channels.iter().any(|channel| channel.player == entity) {
                    return;
                }
                loadout.medkits -= 1;
                sim.medkit_ready_at = clock.now + MEDKIT_COOLDOWN;
                sim.channel_started_damage_serial = sim.damage_serial;
                sim.channel_started_shot_at = sim.last_shot;
                commands.entity(entity).insert(PlayerChannel {
                    kind: PlayerChannelKind::Medkit,
                    progress: 0.0,
                    total: HEAL_CHANNEL_SECONDS,
                    target_client_id: None,
                });
                return;
            }
            loadout.medkits -= 1;
            health.0 = (health.0 + MEDKIT_HEAL).min(MAX_HP);
            sim.medkit_ready_at = clock.now + MEDKIT_COOLDOWN;
        }
    }
}
