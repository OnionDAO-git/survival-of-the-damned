use std::f32::consts::{PI, TAU};

use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use sotd_shared::pressure::{Eclipse, HUNT_SPEED, Predator, SAMPLE};

use super::{kit::RenderKit, palette::Atmos};

const PREDATOR_BASE_Y: f32 = 0.60;
const PREDATOR_BASE_SCALE: Vec3 = Vec3::new(0.68, 0.50, 1.45);
const PREDATOR_SPINE_SCALE: Vec3 = Vec3::new(0.27, 0.92, 0.19);
const PREDATOR_SPINE_BASE_Y: f32 = 0.91;
const PREDATOR_SNAP_DIST_SQ: f32 = 256.0;
const POS_EPSILON_SQ: f32 = 1e-6;

/// Smoothstep-eased periodic wave in `[0.0, 1.0]` with zero velocity and acceleration at extrema.
#[inline]
fn ease_wave01(theta: f32) -> f32 {
    let u = 0.5 - 0.5 * theta.cos();
    u * u * (3.0 - 2.0 * u)
}

/// Smoothstep-eased periodic wave in `[-1.0, 1.0]` for organic prowling and breathing curves.
#[inline]
fn ease_signed(theta: f32) -> f32 {
    ease_wave01(theta) * 2.0 - 1.0
}

#[inline]
fn exp_damp(rate: f32, dt: f32) -> f32 {
    1.0 - (-rate * dt.clamp(0.0, 0.25)).exp()
}

/// Shortest signed angular delta in `[-PI, PI]` from `from` to `to`.
#[inline]
fn shortest_angle_diff(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(TAU) - PI
}

/// Yaw angle that aligns local `-Z` (the predator's eyes/face) with horizontal vector `dir`.
#[inline]
fn yaw_from_xz(dir: Vec2) -> f32 {
    (-dir.x).atan2(-dir.y)
}

#[derive(Component)]
pub(super) struct PredatorAnim {
    pos_xz: Vec2,
    target_xz: Vec2,
    vel_xz: Vec2,
    yaw: f32,
    has_facing: bool,
    since_update: f32,
    move_blend: f32,
    turn_bank: f32,
    gait_phase: f32,
    breath_phase: f32,
}

impl PredatorAnim {
    fn new(pos: Vec2, phase: f32) -> Self {
        Self {
            pos_xz: pos,
            target_xz: pos,
            vel_xz: Vec2::ZERO,
            yaw: 0.0,
            has_facing: false,
            since_update: SAMPLE,
            move_blend: 0.0,
            turn_bank: 0.0,
            gait_phase: phase,
            breath_phase: phase,
        }
    }
}

#[derive(Component)]
pub(super) struct PredatorSpine {
    phase: f32,
    base_y: f32,
    base_scale: Vec3,
}

/// Apply to this frame's biome target, never to the previous frame's lighting.
pub(super) fn shade(target: &mut Atmos, phase: Eclipse, darkness: &mut f32, dt: f32) {
    let amount = match phase {
        Eclipse::Day => 0.,
        Eclipse::Warning => 0.24,
        Eclipse::Night => 0.70,
    };
    if amount == 0.0 && *darkness <= 1e-5 {
        *darkness = 0.0;
        return;
    }
    let dt = dt.max(0.0);
    if dt > 0.0 {
        *darkness += (amount - *darkness) * (1. - (-dt * 0.32).exp()); // ~96% within ten seconds
        if (amount - *darkness).abs() <= 1e-5 {
            *darkness = amount;
        }
    }
    let d = *darkness;
    target.sun_lux *= 1. - d;
    target.ambient_brightness *= 1. - 0.7 * d;
    target.fog *= Vec3::ONE - Vec3::new(0.85, 0.67, 0.35) * d;
}

#[allow(clippy::type_complexity)]
pub(super) fn render_predators(
    mut commands: Commands,
    kit: Res<RenderKit>,
    time: Res<Time>,
    mut q: Query<
        (
            Entity,
            Ref<Predator>,
            Option<&mut Transform>,
            Option<&mut PredatorAnim>,
            Has<Mesh3d>,
        ),
        Without<PredatorSpine>,
    >,
    mut spines: Query<(&mut PredatorSpine, &mut Transform), Without<Predator>>,
) {
    let dt = time.delta_secs();
    let step_dt = dt.clamp(0.0, 0.25);
    let vel_blend = exp_damp(12.0, step_dt);
    let yaw_blend = exp_damp(9.0, step_dt);
    let gait_blend = exp_damp(8.0, step_dt);

    for (entity, p, tf, anim, built) in &mut q {
        if !built {
            let pos = Vec3::new(p.0.x, PREDATOR_BASE_Y, p.0.y);
            let phase = (entity.index_u32() as f32 * 1.618).fract() * TAU;
            // A low, dark body, dorsal spikes, and two lit eyes. Reuse existing meshes.
            commands
                .entity(entity)
                .insert((
                    Name::new("Eclipse predator"),
                    PredatorAnim::new(p.0, phase),
                    Mesh3d(kit.sphere.clone()),
                    MeshMaterial3d(kit.gunmetal.clone()),
                    Transform::from_translation(pos).with_scale(PREDATOR_BASE_SCALE),
                ))
                .with_children(|body| {
                    for x in [-0.48, 0.48] {
                        body.spawn((
                            Mesh3d(kit.sphere.clone()),
                            MeshMaterial3d(kit.spark_hit.clone()),
                            Transform::from_xyz(x, 0.38, -0.78).with_scale(Vec3::splat(0.16)),
                            NotShadowCaster,
                            NotShadowReceiver,
                        ));
                    }
                    for (idx, z) in [-0.25, 0.22, 0.61].into_iter().enumerate() {
                        body.spawn((
                            PredatorSpine {
                                phase: (phase - idx as f32 * 0.75).rem_euclid(TAU),
                                base_y: PREDATOR_SPINE_BASE_Y,
                                base_scale: PREDATOR_SPINE_SCALE,
                            },
                            Mesh3d(kit.crystal.clone()),
                            MeshMaterial3d(kit.relay_crystal[2].clone()),
                            Transform::from_xyz(0., PREDATOR_SPINE_BASE_Y, z)
                                .with_scale(PREDATOR_SPINE_SCALE),
                            NotShadowCaster,
                        ));
                    }
                });
            continue;
        }

        let (Some(mut tf), Some(mut anim)) = (tf, anim) else {
            continue;
        };

        if p.is_changed() && p.0.distance_squared(anim.target_xz) > POS_EPSILON_SQ {
            if p.0.distance_squared(anim.pos_xz) > PREDATOR_SNAP_DIST_SQ {
                anim.pos_xz = p.0;
                anim.vel_xz = Vec2::ZERO;
                anim.since_update = SAMPLE;
            } else {
                anim.since_update = 0.0;
            }
            anim.target_xz = p.0;
        }

        if dt <= 0.0 {
            continue;
        }

        // Pace velocity across the 2 Hz server sample interval so movement glides steadily
        // instead of lurching and braking on every snapshot.
        anim.since_update = (anim.since_update + step_dt).min(SAMPLE * 2.0);
        let to_target = anim.target_xz - anim.pos_xz;
        let dist_sq = to_target.length_squared();
        let desired_vel = if dist_sq > POS_EPSILON_SQ {
            let dist = dist_sq.sqrt();
            let time_left = (SAMPLE - anim.since_update).max(0.12);
            let pace = (dist / time_left).min(HUNT_SPEED * 1.45);
            (to_target / dist) * pace
        } else {
            Vec2::ZERO
        };

        anim.vel_xz = anim.vel_xz.lerp(desired_vel, vel_blend);
        if dist_sq <= POS_EPSILON_SQ && anim.vel_xz.length_squared() < 1e-4 {
            anim.pos_xz = anim.target_xz;
            anim.vel_xz = Vec2::ZERO;
        } else {
            let vel = anim.vel_xz;
            anim.pos_xz += vel * step_dt;
            if (anim.target_xz - anim.pos_xz).dot(to_target) < 0.0 && anim.since_update >= SAMPLE {
                anim.pos_xz = anim.target_xz;
                anim.vel_xz *= 0.25;
            }
        }

        let speed = anim.vel_xz.length();
        let move_target = (speed / HUNT_SPEED).clamp(0.0, 1.0);
        anim.move_blend += (move_target - anim.move_blend) * gait_blend;

        let facing_dir = if speed > 0.25 {
            Some(anim.vel_xz)
        } else if dist_sq > 0.01 {
            Some(to_target)
        } else {
            None
        };

        if let Some(dir) = facing_dir {
            let target_yaw = yaw_from_xz(dir);
            if !anim.has_facing {
                anim.yaw = target_yaw.rem_euclid(TAU);
                anim.has_facing = true;
                anim.turn_bank = 0.0;
            } else {
                let diff = shortest_angle_diff(anim.yaw, target_yaw);
                anim.yaw = (anim.yaw + diff * yaw_blend).rem_euclid(TAU);
                let target_bank = (diff * 0.35 * anim.move_blend).clamp(-0.26, 0.26);
                anim.turn_bank += (target_bank - anim.turn_bank) * gait_blend;
            }
        } else {
            anim.turn_bank += (0.0 - anim.turn_bank) * gait_blend;
        }

        anim.breath_phase = (anim.breath_phase + step_dt * 2.4).rem_euclid(TAU);
        anim.gait_phase = (anim.gait_phase + step_dt * (1.6 + 6.4 * anim.move_blend)).rem_euclid(TAU);

        let breath = ease_signed(anim.breath_phase);
        let lope = ease_signed((anim.gait_phase * 2.0).rem_euclid(TAU)) * anim.move_blend;
        let stride_sin = anim.gait_phase.sin() * anim.move_blend;
        let stride_cos = anim.gait_phase.cos() * anim.move_blend;

        let y = PREDATOR_BASE_Y + 0.075 * lope + 0.022 * (1.0 - anim.move_blend) * breath;
        tf.translation = Vec3::new(anim.pos_xz.x, y, anim.pos_xz.y);

        let sway = 0.08 * stride_sin;
        let pitch = -0.07 * anim.move_blend + 0.055 * lope;
        let roll = anim.turn_bank + 0.065 * stride_cos;
        tf.rotation = Quat::from_rotation_y(anim.yaw + sway)
            * Quat::from_rotation_x(pitch)
            * Quat::from_rotation_z(roll);

        tf.scale = Vec3::new(
            PREDATOR_BASE_SCALE.x * (1.0 + 0.035 * breath - 0.04 * lope),
            PREDATOR_BASE_SCALE.y * (1.0 + 0.055 * breath + 0.06 * lope),
            PREDATOR_BASE_SCALE.z * (1.0 - 0.025 * breath + 0.07 * lope),
        );
    }

    if dt <= 0.0 {
        return;
    }

    for (mut spine, mut s_tf) in &mut spines {
        spine.phase = (spine.phase + step_dt * 3.0).rem_euclid(TAU);
        let wave = ease_wave01(spine.phase);
        s_tf.translation.y = spine.base_y + 0.03 * wave;
        s_tf.scale = Vec3::new(
            spine.base_scale.x * (0.95 + 0.10 * wave),
            spine.base_scale.y * (0.92 + 0.16 * wave),
            spine.base_scale.z * (0.95 + 0.10 * wave),
        );
    }
}
