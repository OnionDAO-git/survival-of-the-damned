//! Over-the-shoulder camera rig for the single `MainCamera`; watched players
//! (broadcast/dead/spectator follows) get a high overhead view instead.

use bevy::{camera::PerspectiveProjection, prelude::*};
use sotd_shared::{
    consts::EYE_HEIGHT,
    map::WorldMap,
    movement::{look_dir, yaw_right},
    protocol::{Loadout, NetTransform, Player, PlayerState, ZoneInfo},
    weapons::WeaponKind,
};

use super::{NetSystems, sim};
use crate::common::{BroadcastCamera, BroadcastCameraMode, ClientConfig, LocalPlayer, LocalView, MainCamera, SpectateTarget};

const SHOULDER_OFFSET: f32 = 0.55;
const SNIPER_SHOULDER_OFFSET: f32 = 0.22;
const DIST: f32 = 3.6;
const AIM_DIST: f32 = 1.65;
const RIFLE_AIM_DIST: f32 = 1.35;
const SNIPER_AIM_DIST: f32 = 0.55;
const DROP_DIST: f32 = 8.0;
const FOV: f32 = 70.0;
const AIM_FOV: f32 = 48.0;
const RIFLE_AIM_FOV: f32 = 38.0;
const SNIPER_AIM_FOV: f32 = 22.0;
const DROP_FOV: f32 = 80.0;
const DROP_PITCH_BIAS: f32 = -0.45;
const SMOOTH: f32 = 12.0;
const COLLISION_PAD: f32 = 0.25;
const MIN_DIST: f32 = 0.4;
const WATCH_DIST: f32 = 12.0;
const WATCH_PITCH: f32 = -0.96;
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
    shoulder_offset: f32,
    orbit_angle: f32,
    watch: Option<WatchPose>,
}

impl Default for Rig {
    fn default() -> Self {
        Self { dist: DIST, fov: FOV, shoulder_offset: SHOULDER_OFFSET, orbit_angle: 0.0, watch: None }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct WatchPose {
    target: Entity,
    feet: Vec3,
    yaw: f32,
}

fn wrap_yaw(angle: f32) -> f32 {
    angle.sin().atan2(angle.cos())
}

fn smooth_watch(previous: Option<WatchPose>, goal: Option<WatchPose>, dt: f32) -> Option<WatchPose> {
    let mut pose = goal?;
    if let Some(prev) = previous
        && prev.target == pose.target
        && prev.feet.distance(pose.feet) <= 12.0
    {
        pose.feet = prev.feet.lerp(pose.feet, 1.0 - (-8.0 * dt).exp());
        let step = wrap_yaw(pose.yaw - prev.yaw) * (1.0 - (-3.0 * dt).exp());
        let limit = 1.8 * dt;
        pose.yaw = prev.yaw + step.clamp(-limit, limit);
    }
    pose.yaw = wrap_yaw(pose.yaw);
    Some(pose)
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
    Follow { feet: Vec3, yaw: f32, pitch: f32, dropping: bool, watching: Option<Entity>, weapon: Option<WeaponKind> },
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
    local: Query<(&Transform, &PlayerState, Option<&Loadout>), (With<LocalPlayer>, Without<MainCamera>)>,
    players: Query<(&Transform, &NetTransform, &PlayerState, Option<&Loadout>), (With<Player>, Without<MainCamera>)>,
    zones: Query<&ZoneInfo>,
    mut camera: Query<(&mut Transform, &mut Projection), With<MainCamera>>,
) {
    let Ok((mut cam_transform, mut projection)) = camera.single_mut() else { return };
    let dt = time.delta_secs();

    let target_mode = |target: Entity| match players.get(target) {
        Ok((t, net, state, loadout)) => {
            let (yaw, _, _) = t.rotation.to_euler(EulerRot::YXZ);
            Mode::Follow {
                feet: t.translation,
                yaw,
                pitch: net.pitch,
                dropping: *state == PlayerState::Dropping,
                watching: Some(target),
                weapon: loadout.and_then(Loadout::active_weapon),
            }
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
            Ok((t, PlayerState::Alive, loadout)) => Mode::Follow {
                feet: t.translation,
                yaw: view.yaw,
                pitch: view.pitch,
                dropping: false,
                watching: None,
                weapon: loadout.and_then(Loadout::active_weapon),
            },
            Ok((t, PlayerState::Downed, loadout)) => Mode::Follow {
                feet: t.translation,
                yaw: view.yaw,
                pitch: view.pitch,
                dropping: false,
                watching: None,
                weapon: loadout.and_then(Loadout::active_weapon),
            },
            Ok((t, PlayerState::Dropping, loadout)) => Mode::Follow {
                feet: t.translation,
                yaw: view.yaw,
                pitch: view.pitch,
                dropping: true,
                watching: None,
                weapon: loadout.and_then(Loadout::active_weapon),
            },
            Ok((_, PlayerState::Dead | PlayerState::Spectating, _)) => spectate.0.map(&target_mode).unwrap_or(Mode::Orbit),
            Ok((_, PlayerState::Lobby, _)) | Err(_) => Mode::Orbit,
        }
    };

    let goal = match mode {
        Mode::Follow { watching: Some(target), feet, yaw, .. } => Some(WatchPose { target, feet, yaw }),
        _ => None,
    };
    rig.watch = smooth_watch(rig.watch, goal, dt);

    let first_person = view.first_person && matches!(mode, Mode::Follow { watching: None, dropping: false, .. });
    let (target_dist, target_fov, target_shoulder) = match mode {
        Mode::Follow { watching: Some(_), .. } => (WATCH_DIST, FOV, SHOULDER_OFFSET),
        Mode::Follow { dropping: true, .. } => (DROP_DIST, DROP_FOV, SHOULDER_OFFSET),
        Mode::Follow { weapon, .. } if view.aiming => {
            let aim_fov = match weapon {
                Some(WeaponKind::Sniper | WeaponKind::RailSniper) => SNIPER_AIM_FOV,
                Some(WeaponKind::Rifle) => RIFLE_AIM_FOV,
                Some(WeaponKind::Pistol | WeaponKind::Smg | WeaponKind::Shotgun | WeaponKind::HeavyShotgun | WeaponKind::RocketLauncher) | None => AIM_FOV,
            };
            if first_person {
                (0.0, aim_fov, 0.0)
            } else {
                match weapon {
                    Some(WeaponKind::Sniper | WeaponKind::RailSniper) => (SNIPER_AIM_DIST, SNIPER_AIM_FOV, SNIPER_SHOULDER_OFFSET),
                    Some(WeaponKind::Rifle) => (RIFLE_AIM_DIST, RIFLE_AIM_FOV, SHOULDER_OFFSET),
                    Some(WeaponKind::Pistol | WeaponKind::Smg | WeaponKind::Shotgun | WeaponKind::HeavyShotgun | WeaponKind::RocketLauncher) | None => (AIM_DIST, AIM_FOV, SHOULDER_OFFSET),
                }
            }
        }
        Mode::Follow { .. } if first_person => (0.0, 80.0, 0.0),
        Mode::Overview { .. } => (DIST, OVERVIEW_FOV, SHOULDER_OFFSET),
        _ => (DIST, FOV, SHOULDER_OFFSET),
    };
    let k = 1.0 - (-SMOOTH * dt).exp();
    rig.dist += (target_dist - rig.dist) * k;
    rig.fov += (target_fov - rig.fov) * k;
    rig.shoulder_offset += (target_shoulder - rig.shoulder_offset) * k;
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
        Mode::Follow { feet, yaw, pitch, dropping, .. } => {
            let (feet, yaw, pitch, shoulder, height) = if let Some(pose) = rig.watch {
                (pose.feet, pose.yaw, WATCH_PITCH, 0.0, 0.95)
            } else if dropping {
                (feet, yaw, (pitch + DROP_PITCH_BIAS).clamp(-1.4, 0.4), 0.0, EYE_HEIGHT)
            } else {
                (feet, yaw, pitch, rig.shoulder_offset * view.shoulder, EYE_HEIGHT)
            };
            let look = look_dir(yaw, pitch);
            let pivot = feet + Vec3::Y * height + yaw_right(yaw) * shoulder;
            let back = -look;
            let mut dist = rig.dist;
            if dist > 0.02 {
                if let Some((hit, _)) = sim::raycast_world(map.as_deref(), pivot, back, dist) {
                    dist = (hit - COLLISION_PAD).max(MIN_DIST).min(dist);
                }
            } else {
                dist = 0.0;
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    fn pose(yaw: f32) -> WatchPose {
        WatchPose { target: Entity::PLACEHOLDER, feet: Vec3::ZERO, yaw }
    }

    #[test]
    fn watch_wraps_across_pi_on_the_short_arc() {
        let next = smooth_watch(Some(pose(PI - 0.01)), Some(pose(-PI + 0.09)), 0.1).unwrap();
        let expected = -PI - 0.01 + 0.1 * (1.0 - (-0.3_f32).exp());
        assert!((next.yaw - expected).abs() < 1e-6);
    }

    #[test]
    fn watch_limits_turns_in_both_directions_and_eases_position() {
        let goal = WatchPose { feet: Vec3::X * 12.0, ..pose(2.5) };
        let next = smooth_watch(Some(pose(0.0)), Some(goal), 0.1).unwrap();
        assert!((next.yaw - 0.18).abs() < 1e-6);
        assert!((next.feet.x - 12.0 * (1.0 - (-0.8_f32).exp())).abs() < 1e-5);
        let reversed = smooth_watch(Some(next), Some(pose(-2.5)), 0.1).unwrap();
        assert!(reversed.yaw.abs() < 1e-6);
        assert!(reversed.feet.x > 0.0 && reversed.feet.x < next.feet.x);
    }

    #[test]
    fn watch_snaps_on_switch_or_teleport_and_resets_outside_follow() {
        let prev = Some(pose(1.0));
        let other = Some(WatchPose { target: Entity::from_raw_u32(1).unwrap(), ..pose(0.0) });
        let far = Some(WatchPose { feet: Vec3::Y * 12.01, ..pose(0.0) });
        assert_eq!(smooth_watch(prev, other, 0.01), other);
        assert_eq!(smooth_watch(prev, far, 0.01), far);
        let reset = smooth_watch(prev, None, 0.01);
        assert_eq!(reset, None);
        assert_eq!(smooth_watch(reset, Some(pose(0.0)), 0.01), Some(pose(0.0)));
    }
}
