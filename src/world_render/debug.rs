//! Native dev tooling (not compiled for wasm).
//!
//! `SOTD_RENDER_DEBUG_CAM=1` spawns an angled overview camera (and deactivates other main
//! cameras) looking at `SOTD_RENDER_DEBUG_AT=x,z` from `SOTD_RENDER_DEBUG_H` meters up and
//! `SOTD_RENDER_DEBUG_D` meters back, at compass yaw `SOTD_RENDER_DEBUG_YAW` degrees
//! (0 = camera south of the target looking north). If nobody inserted a `WorldMap`, one is
//! generated from `SOTD_RENDER_DEBUG_SEED` (default 1).
//! `SOTD_RENDER_DEBUG_PROPS=1` additionally spawns a zone, a few players (one parachuting),
//! a row of every loot kind and periodic shots around the target.
//! `SOTD_RENDER_DEBUG_OBJECTIVES=1` spawns a compact Crownfall relay/beacon scene covering
//! every core and beacon state (native render verification only).

use bevy::prelude::*;
use sotd_shared::map::WorldMap;
use sotd_shared::protocol::{EsportsInfo, LootItem, LootKind, Player, PlayerState, RelayCore, RelayCoreState, RelayPort, ShotFired, ZoneInfo};
use sotd_shared::weapons::WeaponKind;

use crate::common::{LocalPlayer, MainCamera};

#[derive(Component)]
pub struct DebugCam;

#[derive(Resource, Clone, Copy)]
struct DebugCfg {
    at: Vec2,
    props: bool,
    objectives: bool,
    seed: u64,
}

fn env_f32(k: &str, d: f32) -> f32 {
    std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d)
}

pub fn plugin(app: &mut App) {
    if !std::env::var("SOTD_RENDER_DEBUG_CAM").is_ok_and(|v| v != "0" && !v.is_empty()) {
        return;
    }
    let at = std::env::var("SOTD_RENDER_DEBUG_AT")
        .ok()
        .and_then(|v| {
            let (x, z) = v.split_once(',')?;
            Some(Vec2::new(x.trim().parse().ok()?, z.trim().parse().ok()?))
        })
        .unwrap_or(Vec2::ZERO);
    let cfg = DebugCfg {
        at,
        props: std::env::var("SOTD_RENDER_DEBUG_PROPS").is_ok_and(|v| v != "0"),
        objectives: std::env::var("SOTD_RENDER_DEBUG_OBJECTIVES").is_ok_and(|v| v != "0"),
        seed: std::env::var("SOTD_RENDER_DEBUG_SEED").ok().and_then(|v| v.parse().ok()).unwrap_or(1),
    };
    app.insert_resource(cfg).add_systems(Startup, spawn_cam).add_systems(Update, (deactivate_others, ensure_map, props_shots));
}

fn spawn_cam(mut commands: Commands, cfg: Res<DebugCfg>) {
    let (h, d, yaw) = (env_f32("SOTD_RENDER_DEBUG_H", 60.0), env_f32("SOTD_RENDER_DEBUG_D", 80.0), env_f32("SOTD_RENDER_DEBUG_YAW", 0.0).to_radians());
    let target = cfg.at.extend(0.0).xzy();
    let back = Vec3::new(-yaw.sin(), 0.0, yaw.cos()) * d;
    commands.spawn((Name::new("RenderDebugCam"), DebugCam, MainCamera, Camera3d::default(), Transform::from_translation(target + back + Vec3::Y * h).looking_at(target, Vec3::Y)));
    if cfg.objectives {
        spawn_objective_props(&mut commands, cfg.at);
    }
    if cfg.props {
        let c = cfg.at;
        commands.spawn(ZoneInfo { center: c + Vec2::new(-30.0, -40.0), radius: 70.0, next_center: c + Vec2::new(-10.0, -20.0), next_radius: 35.0, ..default() });
        let p = |dx: f32, dz: f32, y: f32| Transform::from_xyz(c.x + dx, y, c.y + dz);
        commands.spawn((Player { client_id: 1, name: "Local".into(), is_bot: false }, LocalPlayer, PlayerState::Alive, p(0.0, 0.0, 0.0), Visibility::default()));
        commands.spawn((Player { client_id: 77, name: "Remote".into(), is_bot: true }, PlayerState::Alive, p(4.0, -6.0, 0.0).with_rotation(Quat::from_rotation_y(2.5)), Visibility::default()));
        commands.spawn((Player { client_id: 1234, name: "Faller".into(), is_bot: true }, PlayerState::Dropping, p(-5.0, -8.0, 9.0), Visibility::default()));
        let full = |w: WeaponKind| LootKind::Weapon(w, w.stats().mag);
        let kinds = [
            full(WeaponKind::Pistol),
            full(WeaponKind::Smg),
            full(WeaponKind::Shotgun),
            full(WeaponKind::Rifle),
            full(WeaponKind::Sniper),
            LootKind::Ammo(30),
            LootKind::Medkit,
        ];
        for (i, kind) in kinds.into_iter().enumerate() {
            let t = p(-4.5 + i as f32 * 1.5, 4.0, 0.0);
            commands.spawn((LootItem { kind, pos: t.translation }, t, Visibility::default()));
        }
    }
}

/// Compact objective scene for visual iteration. Rows are vaults (back), relay states/ports
/// (middle), and inactive/active/claimed beacon examples (front). Multiple `EsportsInfo`
/// entities are intentional here even though production treats it as a singleton.
fn spawn_objective_props(commands: &mut Commands, c: Vec2) {
    let p = |x: f32, z: f32, y: f32| Vec3::new(c.x + x, y, c.y + z);
    let xs = [-10.5, -3.5, 3.5, 10.5];
    let homes = xs.map(|x| p(x, -4.0, 0.0));
    let positions = [
        homes[0],
        p(-3.5, 1.0, 0.9),
        p(3.5, 1.0, 0.0),
        p(10.5, 7.0, 0.0),
    ];
    let states = [RelayCoreState::Vault, RelayCoreState::Carried, RelayCoreState::Dropped, RelayCoreState::Deposited];
    for (id, state) in states.into_iter().enumerate() {
        commands.spawn((
            Name::new(format!("DebugRelayCore{id}")),
            RelayCore {
                id: id as u8,
                state,
                home_pos: homes[id],
                pos: positions[id],
                carrier_client_id: (state == RelayCoreState::Carried).then_some(1),
                extractor_squad: matches!(state, RelayCoreState::Carried | RelayCoreState::Dropped | RelayCoreState::Deposited).then_some(0),
                channel: 0.0,
                channel_total: 0.0,
                channel_squad: None,
            },
        ));
    }
    for (id, x) in xs.into_iter().enumerate() {
        commands.spawn((Name::new(format!("DebugRelayPort{id}")), RelayPort { id: id as u8, pos: p(x, 7.0, 0.0) }));
    }

    let beacon = |x: f32, active: bool, progress: f32, claimed: Option<u8>| EsportsInfo {
        final_arena: 0,
        final_arena_name: "Debug Beacon".into(),
        final_center: Vec2::new(c.x + x, c.y + 17.0),
        match_time: 150.0,
        relays_unlocked: true,
        beacon_active: active,
        beacon_pos: p(x, 17.0, 0.0),
        beacon_progress: progress,
        beacon_progress_squad: (active && claimed.is_none()).then_some(1),
        beacon_claimed_by: claimed,
        squad_scores: vec![0.0; 16],
        squad_alive: vec![3; 16],
        squad_placements: vec![0; 16],
        squad_exposure: vec![sotd_shared::pressure::ExposureLevel::Hidden; 16],
        eclipse_phase: sotd_shared::pressure::EclipsePhase::Clear,
    };
    commands.spawn((Name::new("DebugBeaconInactive"), beacon(-18.0, false, 0.0, None)));
    commands.spawn((Name::new("DebugBeaconActive"), beacon(0.0, true, 10.0, None)));
    commands.spawn((Name::new("DebugBeaconClaimed"), beacon(18.0, true, 20.0, Some(2))));
}

fn deactivate_others(mut cams: Query<&mut Camera, (With<MainCamera>, Without<DebugCam>)>) {
    for mut c in &mut cams {
        if c.is_active {
            c.is_active = false;
        }
    }
}

fn ensure_map(mut commands: Commands, map: Option<Res<WorldMap>>, time: Res<Time>, cfg: Res<DebugCfg>, mut done: Local<bool>) {
    if *done || time.elapsed_secs() < 0.5 {
        return;
    }
    *done = true;
    if map.is_none() {
        info!("render debug: generating WorldMap seed {}", cfg.seed);
        commands.insert_resource(WorldMap::generate(cfg.seed));
    }
}

fn props_shots(mut commands: Commands, time: Res<Time>, cfg: Res<DebugCfg>, mut next: Local<f32>) {
    if !cfg.props || time.elapsed_secs() < *next {
        return;
    }
    *next = time.elapsed_secs() + 0.07;
    let c = cfg.at.extend(0.0).xzy();
    let k = (time.elapsed_secs() * 3.0).sin();
    let from = c + Vec3::new(0.3, 1.5, -0.6);
    let to = c + Vec3::new(4.0 + k, 1.2, -6.0) + Vec3::new(0.0, 0.0, -25.0) * (k * 0.5 + 0.5);
    commands.trigger(ShotFired { shooter_client_id: 1, weapon: WeaponKind::Rifle, from, to, hit: k > 0.3 });
}
