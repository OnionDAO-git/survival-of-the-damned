//! Over-the-shoulder camera rig for the single `MainCamera`.

use bevy::{camera::PerspectiveProjection, prelude::*};
use sotd_shared::{
    consts::EYE_HEIGHT,
    map::WorldMap,
    movement::{look_dir, yaw_right},
    protocol::{NetTransform, Player, PlayerState, ZoneInfo},
};

use super::{NetSystems, sim};
use crate::common::{BroadcastCamera, BroadcastCameraMode, ClientConfig, LocalPlayer, LocalView, MainCamera, SpectateTarget};

const SHOULDER_OFFSET: f32 = 0.55;
const DIST: f32 = 3.6;
const AIM_DIST: f32 = 1.7;
const DROP_DIST: f32 = 8.0;
const FOV: f32 = 70.0;
const AIM_FOV: f32 = 50.0;
const DROP_FOV: f32 = 80.0;
const DROP_PITCH_BIAS: f32 = -0.45;
const SMOOTH: f32 = 12.0;
const COLLISION_PAD: f32 = 0.25;
const MIN_DIST: f32 = 0.4;
const ORBIT_RADIUS: f32 = 55.0;
const ORBIT_HEIGHT: f32 = 28.0;
const ORBIT_SPEED: f32 = 0.08;
const OVERVIEW_FOV: f32 = 78.0;
const OVERVIEW_MARGIN: f32 = 1.12;
const DEFAULT_FAR: f32 = 1000.0;

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Rig>()
        .add_systems(Startup, spawn_camera)
        .add_systems(PostUpdate, camera_rig.in_set(NetSystems::Camera));
}

#[derive(Resource)]
struct Rig {
    dist: f32,
    fov: f32,
    orbit_angle: f32,
}

impl Default for Rig {
    fn default() -> Self {
        Self { dist: DIST, fov: FOV, orbit_angle: 0.0 }
    }
}

fn spawn_camera(mut commands: Commands) {
    commands.spawn((
        Name::new("MainCamera"),
        Camera3d::default(),
        MainCamera,
        Projection::Perspective(PerspectiveProjection { fov: FOV.to_radians(), ..default() }),
        Transform::from_xyz(ORBIT_RADIUS, ORBIT_HEIGHT, 0.0).looking_at(Vec3::new(0.0, 4.0, 0.0), Vec3::Y),
    ));
}

enum Mode {
    Orbit,
    Follow { feet: Vec3, yaw: f32, pitch: f32, dropping: bool },
    Free { pos: Vec3, yaw: f32, pitch: f32 },
    Overview { center: Vec2, radius: f32 },
}

fn camera_rig(
    time: Res<Time>,
    view: Res<LocalView>,
    config: Res<ClientConfig>,
    spectate: Res<SpectateTarget>,
    caster: Res<BroadcastCamera>,
    map: Option<Res<WorldMap>>,
    mut rig: ResMut<Rig>,
    local: Query<(&Transform, &PlayerState), (With<LocalPlayer>, Without<MainCamera>)>,
    players: Query<(&Transform, &NetTransform, &PlayerState), (With<Player>, Without<MainCamera>)>,
    zones: Query<&ZoneInfo>,
    mut camera: Query<(&mut Transform, &mut Projection), With<MainCamera>>,
) {
    let Ok((mut cam_transform, mut projection)) = camera.single_mut() else { return };
    let dt = time.delta_secs();

    let target_mode = |target: Entity| match players.get(target) {
        Ok((t, net, state)) => {
            let (yaw, _, _) = t.rotation.to_euler(EulerRot::YXZ);
            Mode::Follow { feet: t.translation, yaw, pitch: net.pitch, dropping: *state == PlayerState::Dropping }
        }
        Err(_) => Mode::Orbit,
    };
    let mode = if config.broadcast {
        match caster.mode {
            BroadcastCameraMode::Follow => spectate.0.map(&target_mode).unwrap_or(Mode::Orbit),
            BroadcastCameraMode::Free => Mode::Free { pos: caster.pos, yaw: caster.yaw, pitch: caster.pitch },
            BroadcastCameraMode::Overview => zones
                .iter()
                .next()
                .map(|zone| Mode::Overview { center: zone.center, radius: zone.radius })
                .unwrap_or(Mode::Orbit),
        }
    } else {
        match local.single() {
            Ok((t, PlayerState::Alive)) => Mode::Follow { feet: t.translation, yaw: view.yaw, pitch: view.pitch, dropping: false },
            Ok((t, PlayerState::Dropping)) => Mode::Follow { feet: t.translation, yaw: view.yaw, pitch: view.pitch, dropping: true },
            Ok((t, PlayerState::Downed)) => Mode::Follow { feet: t.translation, yaw: view.yaw, pitch: view.pitch, dropping: false },
            Ok((_, PlayerState::Dead | PlayerState::Spectating)) => spectate.0.map(&target_mode).unwrap_or(Mode::Orbit),
            Ok((_, PlayerState::Lobby)) | Err(_) => Mode::Orbit,
        }
    };

    let (target_dist, target_fov) = match mode {
        Mode::Follow { dropping: true, .. } => (DROP_DIST, DROP_FOV),
        Mode::Follow { .. } if view.aiming => (AIM_DIST, AIM_FOV),
        Mode::Overview { .. } => (DIST, OVERVIEW_FOV),
        _ => (DIST, FOV),
    };
    let k = 1.0 - (-SMOOTH * dt).exp();
    rig.dist += (target_dist - rig.dist) * k;
    rig.fov += (target_fov - rig.fov) * k;
    if let Projection::Perspective(p) = &mut *projection {
        let fov = rig.fov.to_radians();
        if (p.fov - fov).abs() > 1e-5 {
            p.fov = fov;
        }
        if config.broadcast && !matches!(mode, Mode::Overview { .. }) && (p.far - DEFAULT_FAR).abs() > 1e-5 {
            p.far = DEFAULT_FAR;
        }
    }

    match mode {
        Mode::Orbit => {
            rig.orbit_angle = (rig.orbit_angle + ORBIT_SPEED * dt).rem_euclid(std::f32::consts::TAU);
            let a = rig.orbit_angle;
            let pos = Vec3::new(a.cos() * ORBIT_RADIUS, ORBIT_HEIGHT, a.sin() * ORBIT_RADIUS);
            *cam_transform = Transform::from_translation(pos).looking_at(Vec3::new(0.0, 4.0, 0.0), Vec3::Y);
        }
        Mode::Follow { feet, yaw, pitch, dropping } => {
            let (pitch, shoulder) = if dropping {
                ((pitch + DROP_PITCH_BIAS).clamp(-1.4, 0.4), 0.0)
            } else {
                (pitch, SHOULDER_OFFSET * view.shoulder)
            };
            let look = look_dir(yaw, pitch);
            let pivot = feet + Vec3::Y * EYE_HEIGHT + yaw_right(yaw) * shoulder;
            let back = -look;
            let mut dist = rig.dist;
            if let Some((hit, _)) = sim::raycast_world(map.as_deref(), pivot, back, dist) {
                dist = (hit - COLLISION_PAD).max(MIN_DIST).min(dist);
            }
            let mut pos = pivot + back * dist;
            pos.y = pos.y.max(0.15);
            *cam_transform = Transform::from_translation(pos).looking_to(look, Vec3::Y);
        }
        Mode::Free { pos, yaw, pitch } => {
            *cam_transform = Transform::from_translation(pos).looking_to(look_dir(yaw, pitch), Vec3::Y);
        }
        Mode::Overview { center, radius } => {
            // Nearly straight down (a small tilt keeps the up vector well-defined), high
            // enough for the current circle to fit the limiting horizontal/vertical fov.
            let pitch = -std::f32::consts::FRAC_PI_2 + 0.025;
            let look = look_dir(0.0, pitch);
            let vertical_half = (rig.fov.to_radians() * 0.5).max(0.1);
            let aspect = if let Projection::Perspective(p) = &*projection { p.aspect_ratio.max(0.1) } else { 1.0 };
            let horizontal_half = (vertical_half.tan() * aspect).atan();
            let half_fov = vertical_half.min(horizontal_half);
            let height = radius.max(8.0) / half_fov.tan() * OVERVIEW_MARGIN;
            if let Projection::Perspective(p) = &mut *projection {
                let edge_dist = (height * height + radius * radius).sqrt() * OVERVIEW_MARGIN;
                let far = edge_dist.max(DEFAULT_FAR);
                if (p.far - far).abs() > 1e-5 {
                    p.far = far;
                }
            }
            let target = Vec3::new(center.x, 0.0, center.y);
            *cam_transform = Transform::from_translation(target - look * height).looking_to(look, Vec3::Y);
        }
    }
}
