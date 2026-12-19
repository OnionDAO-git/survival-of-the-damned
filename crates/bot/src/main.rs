//! Headless bot client for Survival of the Damned: dev/test tool and lobby filler.
//!
//! `sotd-bot --count N --server ws://127.0.0.1:5001`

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
    weapons::WeaponKind,
};
use ws_client::NativeWsClientSocket;

fn main() {
    let mut count = 1usize;
    let mut server = "ws://127.0.0.1:5001".to_string();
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
            _ => i += 1,
        }
    }
    println!("sotd-bot: spawning {count} bots -> {server}");

    let mut handles = Vec::new();
    for idx in 0..count {
        let url = server.clone();
        handles.push(std::thread::spawn(move || run_bot(&url, idx)));
    }
    for h in handles {
        let _ = h.join();
    }
}

fn run_bot(server_url: &str, idx: usize) {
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
    })
    .insert_resource(BotNetSetup { server_url: server_url.to_string(), client_id, runtime })
    .add_systems(Startup, connect)
    .add_systems(FixedUpdate, bot_tick)
    .run();
}

#[derive(Resource)]
struct BotNetSetup {
    server_url: String,
    client_id: u64,
    runtime: tokio::runtime::Runtime,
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

    // Ensure the map exists once the seed is known.
    if world.get_resource::<WorldMap>().is_none() {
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
    let mut q: QueryState<(&Player, &NetTransform, &PlayerState, &Loadout, &Health)> = world.query();
    let me = q
        .iter(world)
        .find(|(p, _, _, _, _)| p.client_id == my_id)
        .map(|(_, net, state, loadout, health)| (net.pos, net.yaw, net.pitch, *state, *loadout, health.0));
    let Some((pos, yaw, pitch, state, loadout, hp)) = me else { return };

    if !world.resource::<BotState>().name_sent {
        if world.resource::<RenetClient>().is_connected() {
            world.resource_mut::<BotState>().name_sent = true;
            let name = format!("Bot {:02}", world.resource::<BotState>().idx + 1);
            world.commands().client_trigger(SetName(name));
        }
    }

    // Snapshots of others + loot + zone.
    let others: Vec<(u64, Vec3)> = {
        let mut q: QueryState<(&Player, &NetTransform, &PlayerState)> = world.query();
        q.iter(world)
            .filter(|(p, _, s)| p.client_id != my_id && matches!(**s, PlayerState::Alive | PlayerState::Dropping))
            .map(|(p, n, _)| (p.client_id, n.pos))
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

    let now = world.resource::<BotState>().clock;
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
        PlayerState::Alive => {
            // Acquire nearest visible enemy within 60m.
            let eye = pos + Vec3::Y * EYE_HEIGHT;
            let mut target: Option<(Vec3, f32)> = None;
            for (_, opos) in &others {
                let d = opos.distance(pos);
                if d > 60.0 {
                    continue;
                }
                let chest = *opos + Vec3::Y * 1.2;
                let dir = (chest - eye).normalize_or_zero();
                let clear = raycast_world(map, eye, dir, d).is_none();
                if clear && target.as_ref().map(|(_, td)| d < *td).unwrap_or(true) {
                    target = Some((chest, d));
                }
            }

            if let Some((aim, dist)) = target {
                let dir = (aim - eye).normalize_or_zero();
                new_yaw = dir_yaw(dir);
                new_pitch = dir.y.asin();
                // Shoot if we can.
                let slot = loadout.active as usize;
                if let Some(w) = loadout.active_weapon() {
                    let stats = w.stats();
                    let mag = loadout.mags[slot];
                    if mag == 0 && !loadout.reloading {
                        want_reload = true;
                    } else if mag > 0 && !loadout.reloading && now - world.resource::<BotState>().last_fire >= stats.fire_interval * 1.3 && dist <= stats.range {
                        fire_cmd = Some(Fire { origin: eye, dir });
                        world.resource_mut::<BotState>().last_fire = now;
                    }
                }
                // Strafe sideways while engaging.
                move_dir = Vec2::new(world.resource::<BotState>().strafe.signum(), 0.3);
                if world.resource_mut::<BotState>().rng.chance(0.005) {
                    world.resource_mut::<BotState>().strafe *= -1.0;
                }
            } else {
                // Move: stay inside zone, hunt loot.
                let zone_center = zone.map(|z| z.center).unwrap_or(Vec2::ZERO);
                let zone_radius = zone.map(|z| z.radius).unwrap_or(430.0);
                let near_loot = loot.iter().min_by(|a, b| a.distance(pos).partial_cmp(&b.distance(pos)).unwrap_or(std::cmp::Ordering::Equal)).copied();
                let target_xz = if xz.distance(zone_center) > zone_radius * 0.85 {
                    zone_center
                } else if let Some(l) = near_loot {
                    if l.distance(pos) < 60.0 { Vec2::new(l.x, l.z) } else { zone_center }
                } else {
                    zone_center
                };
                new_yaw = yaw_toward(xz, target_xz);
                new_pitch = 0.0;
                move_dir = Vec2::new(0.0, 1.0);
                sprint = true;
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

            // Pickup.
            if now - world.resource::<BotState>().last_pickup_try > 0.5 {
                if loot.iter().any(|l| l.distance(pos) < PICKUP_RANGE * 0.9) {
                    want_pickup = true;
                    world.resource_mut::<BotState>().last_pickup_try = now;
                }
            }
            // Medkit.
            if hp < 55.0 && loadout.medkits > 0 && now - world.resource::<BotState>().last_medkit_try > 4.5 {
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
    let input = PlayerInput { seq, move_dir, yaw: new_yaw, pitch: new_pitch, sprint, jump };
    let connected = world.resource::<RenetClient>().is_connected();
    if !connected {
        return;
    }
    world.commands().client_trigger(input);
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
    // Switch to slot 0 by default; if it is empty but slot 1 has a weapon, switch.
    if matches!(state, PlayerState::Alive) && loadout.slots[0].is_none() && loadout.slots[1].is_some() && loadout.active != 1 {
        world.commands().client_trigger(SwitchWeapon(1));
    } else if matches!(state, PlayerState::Alive) && loadout.slots[0].is_some() && loadout.active != 0 {
        world.commands().client_trigger(SwitchWeapon(0));
    }
    let _ = WeaponKind::Pistol; // silence unused in some cfgs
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
