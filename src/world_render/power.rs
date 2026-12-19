use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::light::{NotShadowCaster, NotShadowReceiver};
use sotd_shared::power::{PadState, PowerPad, ROCKET_SPEED, RocketPos};

use super::*;

const PAD_BASE_SCALE: f32 = 1.7;
const PAD_PULSE_AMP: f32 = 0.24;
const PAD_HOLO_BASE_Y: f32 = 0.70;
const POS_EPSILON_SQ: f32 = 1e-6;
const ROCKET_SNAP_DIST_SQ: f32 = 225.0;
const ROCKET_MAX_EXTRAPOLATE_SECS: f32 = 0.12;

#[inline]
fn ease_wave01(theta: f32) -> f32 {
    let u = 0.5 - 0.5 * theta.cos();
    u * u * (3.0 - 2.0 * u)
}

#[inline]
fn ease_signed(theta: f32) -> f32 {
    ease_wave01(theta) * 2.0 - 1.0
}

#[inline]
fn exp_damp(rate: f32, dt: f32) -> f32 {
    1.0 - (-rate * dt.clamp(0.0, 0.25)).exp()
}

fn pad_material(kit: &RenderKit, state: PadState) -> &Handle<StandardMaterial> {
    match state {
        PadState::Available => &kit.port_light,
        PadState::Announced => &kit.muzzle,
        _ => &kit.gunmetal,
    }
}

#[derive(Component)]
pub(super) struct Hologram(Entity);

#[derive(Component)]
pub(super) struct PadHologram;

#[derive(Component)]
pub(super) struct PadAnim {
    state: PadState,
    scale: f32,
    pulse_phase: f32,
    holo_angle: f32,
    holo_bob_phase: f32,
    holo_scale: f32,
}

impl PadAnim {
    fn new(entity: Entity, state: PadState) -> Self {
        let phase = (entity.index_u32() as f32 * 1.618).fract() * TAU;
        Self {
            state,
            scale: PAD_BASE_SCALE,
            pulse_phase: 0.0,
            holo_angle: (0.6 + phase).rem_euclid(TAU),
            holo_bob_phase: (FRAC_PI_2 + phase).rem_euclid(TAU),
            holo_scale: 1.0,
        }
    }
}

#[derive(Component)]
pub(super) struct RocketMotion {
    target: Vec3,
    velocity: Vec3,
    dir: Option<Vec3>,
    since_update: f32,
    pulse_phase: f32,
}

impl RocketMotion {
    fn new(pos: Vec3) -> Self {
        Self {
            target: pos,
            velocity: Vec3::ZERO,
            dir: None,
            since_update: 0.0,
            pulse_phase: FRAC_PI_2,
        }
    }
}

#[allow(clippy::type_complexity)]
pub(super) fn pads(
    mut cmds: Commands,
    kit: Res<RenderKit>,
    time: Res<Time>,
    mut pads: Query<
        (
            Entity,
            Ref<PowerPad>,
            Option<&mut Transform>,
            Option<&mut MeshMaterial3d<StandardMaterial>>,
            Option<&Hologram>,
            Option<&mut PadAnim>,
        ),
        Without<PadHologram>,
    >,
    mut holos: Query<(&mut Transform, &mut Visibility), With<PadHologram>>,
) {
    let dt = time.delta_secs();
    let step_dt = dt.clamp(0.0, 0.25);
    let ring_blend = exp_damp(14.0, step_dt);
    let settle_blend = exp_damp(12.0, step_dt);
    let holo_pop_blend = exp_damp(10.0, step_dt);

    for (e, p, tr, mat, holo, anim) in &mut pads {
        let pad_pos = p.pos + Vec3::Y * 0.08;
        let (Some(mut tr), Some(mut mat), Some(holo), Some(mut anim)) = (tr, mat, holo, anim) else {
            let model = holo.map(|h| h.0).unwrap_or_else(|| {
                let model = super::actors::pad_hologram(&mut cmds, &kit, e, p.weapon);
                cmds.entity(e).insert(Hologram(model));
                model
            });
            cmds.entity(model).insert((
                PadHologram,
                if p.state == PadState::Available {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                },
            ));
            cmds.entity(e).insert((
                Name::new("PowerPad"),
                PadAnim::new(e, p.state),
                Mesh3d(kit.annulus.clone()),
                MeshMaterial3d(pad_material(&kit, p.state).clone()),
                Transform::from_translation(pad_pos).with_scale(Vec3::splat(PAD_BASE_SCALE)),
                Visibility::Inherited,
                NotShadowCaster,
                NotShadowReceiver,
            ));
            continue;
        };

        if p.is_changed() {
            if tr.translation.distance_squared(pad_pos) > POS_EPSILON_SQ {
                tr.translation = pad_pos;
            }
            if anim.state != p.state {
                anim.state = p.state;
                mat.0 = pad_material(&kit, p.state).clone();
                if p.state == PadState::Announced {
                    anim.pulse_phase = 0.0;
                } else if p.state == PadState::Available {
                    anim.holo_scale = 0.15;
                }
                if let Ok((_, mut vis)) = holos.get_mut(holo.0) {
                    vis.set_if_neq(if p.state == PadState::Available {
                        Visibility::Inherited
                    } else {
                        Visibility::Hidden
                    });
                }
            }
        }

        if dt <= 0.0 {
            continue;
        }

        if p.state == PadState::Announced {
            anim.pulse_phase = (anim.pulse_phase + step_dt * 4.8).rem_euclid(TAU);
            let target_scale = PAD_BASE_SCALE + PAD_PULSE_AMP * ease_wave01(anim.pulse_phase);
            anim.scale += (target_scale - anim.scale) * ring_blend;
            tr.scale = Vec3::splat(anim.scale);
        } else if (anim.scale - PAD_BASE_SCALE).abs() > 1e-4 {
            anim.scale += (PAD_BASE_SCALE - anim.scale) * settle_blend;
            if (anim.scale - PAD_BASE_SCALE).abs() <= 1e-4 {
                anim.scale = PAD_BASE_SCALE;
            }
            tr.scale = Vec3::splat(anim.scale);
        }

        if p.state == PadState::Available
            && let Ok((mut h_tr, _)) = holos.get_mut(holo.0)
        {
            anim.holo_angle = (anim.holo_angle + step_dt * 1.15).rem_euclid(TAU);
            anim.holo_bob_phase = (anim.holo_bob_phase + step_dt * 2.0).rem_euclid(TAU);
            if (1.0 - anim.holo_scale).abs() > 1e-4 {
                anim.holo_scale += (1.0 - anim.holo_scale) * holo_pop_blend;
                if (1.0 - anim.holo_scale).abs() <= 1e-4 {
                    anim.holo_scale = 1.0;
                }
            }
            h_tr.translation.y = PAD_HOLO_BASE_Y + 0.065 * ease_signed(anim.holo_bob_phase);
            h_tr.rotation = Quat::from_rotation_y(anim.holo_angle)
                * Quat::from_rotation_z(0.08 + 0.035 * anim.holo_bob_phase.sin());
            h_tr.scale = Vec3::splat(anim.holo_scale);
        }
    }
}

#[allow(clippy::type_complexity)]
pub(super) fn rockets(
    mut cmds: Commands,
    kit: Res<RenderKit>,
    time: Res<Time>,
    mut q: Query<(Entity, Ref<RocketPos>, Option<&mut Transform>, Option<&mut RocketMotion>)>,
) {
    let dt = time.delta_secs();
    let step_dt = dt.clamp(0.0, 0.25);
    let follow_alpha = exp_damp(28.0, step_dt);

    for (e, p, tr, motion) in &mut q {
        let (Some(mut tr), Some(mut motion)) = (tr, motion) else {
            cmds.entity(e).insert((
                Name::new("Rocket"),
                RocketMotion::new(p.0),
                Mesh3d(kit.sphere.clone()),
                MeshMaterial3d(kit.muzzle.clone()),
                Transform::from_translation(p.0).with_scale(Vec3::splat(0.25)),
                NotShadowCaster,
                NotShadowReceiver,
            ));
            continue;
        };

        if p.is_changed() {
            let delta = p.0 - motion.target;
            let dist_sq = delta.length_squared();
            if dist_sq > POS_EPSILON_SQ {
                let dir = delta / dist_sq.sqrt();
                motion.velocity = dir * ROCKET_SPEED;
                motion.dir = Some(dir);
                if dist_sq > ROCKET_SNAP_DIST_SQ {
                    tr.translation = p.0;
                }
            }
            motion.target = p.0;
            motion.since_update = 0.0;
        }

        if dt <= 0.0 {
            continue;
        }

        motion.since_update = (motion.since_update + step_dt).min(ROCKET_MAX_EXTRAPOLATE_SECS);
        let desired = motion.target + motion.velocity * motion.since_update;
        let err_sq = tr.translation.distance_squared(desired);
        if err_sq > ROCKET_SNAP_DIST_SQ {
            tr.translation = desired;
        } else if err_sq > 1e-7 {
            tr.translation = tr.translation.lerp(desired, follow_alpha);
        }

        motion.pulse_phase = (motion.pulse_phase + step_dt * 16.0).rem_euclid(TAU);
        let wave = ease_signed(motion.pulse_phase);
        if let Some(dir) = motion.dir {
            tr.rotation = Quat::from_rotation_arc(Vec3::NEG_Z, dir);
            tr.scale = Vec3::new(0.20 + 0.015 * wave, 0.20 + 0.015 * wave, 0.44 + 0.05 * wave);
        } else {
            tr.scale = Vec3::splat(0.25 + 0.02 * wave);
        }
    }
}
