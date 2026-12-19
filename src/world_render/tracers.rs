//! Bullet tracers, muzzle flashes and impact sparks for `ShotFired` events.
//!
//! All meshes and materials are reused directly from [`RenderKit`] (zero per-shot asset
//! allocations), and finished FX entities are parked in a bounded dormant pool to avoid
//! constant ECS spawn/despawn churn during sustained firefights.

use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use sotd_shared::protocol::ShotFired;
use sotd_shared::weapons::WeaponKind;

use super::kit::RenderKit;

const TRACER_LIFE: f32 = 0.1;
const TRACER_WIDTH: f32 = 0.045;
const RAIL_TRACER_LIFE: f32 = 0.26;
const RAIL_TRACER_WIDTH: f32 = 0.09;
const MAX_POOL_BEAMS: usize = 48;
const MAX_POOL_ORBS: usize = 96;
const SCALE_EPS: f32 = 1e-4;

#[derive(Clone, Copy, PartialEq, Eq)]
enum FxShape {
    /// Unit cube stretched along Z (bullet & rail tracers).
    Beam,
    /// Unit sphere (muzzle flashes, impact sparks, rocket blasts).
    Orb,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FxCurve {
    /// Shrink cross-section smoothly to zero while keeping full beam length.
    Tracer,
    /// Quick muzzle/spark pop followed by smooth ease-out to near-zero (no abrupt pop-out).
    Flash,
    /// Rapid shockwave expansion followed by smooth dissipation for rocket detonations.
    Blast,
}

/// Short-lived pooled shot effect driven by [`update_fx`].
#[derive(Component, Clone, Copy)]
pub struct Fx {
    age: f32,
    life: f32,
    base: Vec3,
    shape: FxShape,
    curve: FxCurve,
    active: bool,
}

impl Fx {
    #[inline]
    fn new(life: f32, base: Vec3, shape: FxShape, curve: FxCurve) -> Self {
        Self { age: 0.0, life, base, shape, curve, active: true }
    }

    #[inline]
    fn eval_scale(&self) -> Vec3 {
        let t = (self.age / self.life.max(1e-5)).clamp(0.0, 1.0);
        match self.curve {
            FxCurve::Tracer => {
                let k = 1.0 - t;
                // Stay legible early, then taper smoothly to zero so there is no pop at expiry.
                let w = k * (0.35 + 0.65 * k);
                Vec3::new(self.base.x * w, self.base.y * w, self.base.z)
            }
            FxCurve::Flash => {
                let s = if t < 0.18 {
                    let u = t / 0.18;
                    0.85 + 0.27 * u * (2.0 - u)
                } else {
                    let k = 1.0 - (t - 0.18) / 0.82;
                    0.04 + 1.08 * k * k
                };
                self.base * s
            }
            FxCurve::Blast => {
                let s = if t < 0.25 {
                    let u = t / 0.25;
                    let inv = 1.0 - u;
                    0.35 + 0.73 * (1.0 - inv * inv * inv)
                } else {
                    let k = 1.0 - (t - 0.25) / 0.75;
                    0.06 + 1.02 * k * k
                };
                self.base * s
            }
        }
    }
}

#[allow(clippy::type_complexity)]
fn acquire_fx(
    commands: &mut Commands,
    pool: &mut Query<(Entity, &mut Fx, &mut Transform, &mut Visibility, &mut MeshMaterial3d<StandardMaterial>)>,
    mesh: &Handle<Mesh>,
    material: &Handle<StandardMaterial>,
    transform: Transform,
    spec: Fx,
) {
    let mut exact = None;
    let mut fallback = None;
    for (entity, fx, _, _, mat) in pool.iter() {
        if !fx.active && fx.shape == spec.shape {
            if mat.0 == *material {
                exact = Some(entity);
                break;
            }
            if fallback.is_none() {
                fallback = Some(entity);
            }
        }
    }
    if let Some(entity) = exact.or(fallback)
        && let Ok((_, mut fx, mut tr, mut vis, mut mat)) = pool.get_mut(entity)
    {
        *fx = spec;
        *tr = transform;
        vis.set_if_neq(Visibility::Inherited);
        if mat.0 != *material {
            mat.0 = material.clone();
        }
        return;
    }
    commands.spawn((
        Mesh3d(mesh.clone()),
        MeshMaterial3d(material.clone()),
        transform,
        Visibility::Inherited,
        spec,
        NotShadowCaster,
        NotShadowReceiver,
    ));
}

#[allow(clippy::type_complexity)]
pub fn on_shot(
    shot: On<ShotFired>,
    mut commands: Commands,
    kit: Res<RenderKit>,
    mut pool: Query<(Entity, &mut Fx, &mut Transform, &mut Visibility, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    let s = *shot.event();
    if s.weapon == WeaponKind::CompoundBow { return; }
    let d = s.to - s.from;
    let len = d.length();
    let rail = s.weapon == WeaponKind::RailSniper;
    let width = if rail { RAIL_TRACER_WIDTH } else { TRACER_WIDTH };
    if len > 0.05 {
        let dir = d / len;
        let base = Vec3::new(width, width, len);
        let spec = Fx::new(if rail { RAIL_TRACER_LIFE } else { TRACER_LIFE }, base, FxShape::Beam, FxCurve::Tracer);
        let transform = Transform::from_translation(s.from + d * 0.5)
            .with_rotation(Quat::from_rotation_arc(Vec3::Z, dir))
            .with_scale(spec.eval_scale());
        acquire_fx(&mut commands, &mut pool, &kit.cube, &kit.tracer, transform, spec);
    }

    let muzzle = Fx::new(0.05, Vec3::splat(0.13), FxShape::Orb, FxCurve::Flash);
    let muzzle_tr = Transform::from_translation(s.from).with_scale(muzzle.eval_scale());
    acquire_fx(&mut commands, &mut pool, &kit.sphere, &kit.muzzle, muzzle_tr, muzzle);

    let impact = if s.weapon == WeaponKind::RocketLauncher {
        Fx::new(0.24, Vec3::splat(2.2), FxShape::Orb, FxCurve::Blast)
    } else {
        Fx::new(0.1, Vec3::splat(if s.hit { 0.16 } else { 0.09 }), FxShape::Orb, FxCurve::Flash)
    };
    let impact_mat = if s.hit { &kit.spark_hit } else { &kit.spark };
    let impact_tr = Transform::from_translation(s.to).with_scale(impact.eval_scale());
    acquire_fx(&mut commands, &mut pool, &kit.sphere, impact_mat, impact_tr, impact);
}

pub fn update_fx(
    mut commands: Commands,
    time: Res<Time>,
    mut fx: Query<(Entity, &mut Fx, &mut Transform, &mut Visibility)>,
) {
    let dt = time.delta_secs();
    let mut keep_beams = MAX_POOL_BEAMS;
    let mut keep_orbs = MAX_POOL_ORBS;

    for (e, mut f, mut tr, mut vis) in &mut fx {
        if !f.active {
            let quota = match f.shape {
                FxShape::Beam => &mut keep_beams,
                FxShape::Orb => &mut keep_orbs,
            };
            if *quota > 0 {
                *quota -= 1;
            } else {
                commands.entity(e).despawn();
            }
            continue;
        }
        if dt <= 0.0 {
            continue;
        }
        f.age += dt;
        if f.age >= f.life {
            let quota = match f.shape {
                FxShape::Beam => &mut keep_beams,
                FxShape::Orb => &mut keep_orbs,
            };
            if *quota > 0 {
                *quota -= 1;
                f.active = false;
                vis.set_if_neq(Visibility::Hidden);
            } else {
                commands.entity(e).despawn();
            }
            continue;
        }
        let next_scale = f.eval_scale();
        if (tr.scale - next_scale).abs().max_element() > SCALE_EPS {
            tr.scale = next_scale;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fx_curves_are_continuous_and_taper_cleanly() {
        let mut tracer = Fx::new(0.1, Vec3::new(0.05, 0.05, 10.0), FxShape::Beam, FxCurve::Tracer);
        assert_eq!(tracer.eval_scale(), Vec3::new(0.05, 0.05, 10.0));
        tracer.age = 0.05;
        let mid = tracer.eval_scale();
        assert!(mid.x > 0.01 && mid.x < 0.04 && (mid.z - 10.0).abs() < 1e-6);
        tracer.age = 0.1;
        assert_eq!(tracer.eval_scale(), Vec3::new(0.0, 0.0, 10.0));

        let mut flash = Fx::new(0.1, Vec3::splat(1.0), FxShape::Orb, FxCurve::Flash);
        let start = flash.eval_scale().x;
        flash.age = 0.018;
        let peak = flash.eval_scale().x;
        flash.age = 0.1;
        let end = flash.eval_scale().x;
        assert!(peak > start && peak > 1.05 && end < 0.05);

        let mut blast = Fx::new(0.24, Vec3::splat(2.0), FxShape::Orb, FxCurve::Blast);
        let b0 = blast.eval_scale().x;
        blast.age = 0.06;
        let b_peak = blast.eval_scale().x;
        blast.age = 0.24;
        let b_end = blast.eval_scale().x;
        assert!(b0 < 1.0 && b_peak > 2.0 && b_end < 0.2);
    }

    #[test]
    fn pooled_fx_entities_are_reused_without_growing_or_dirtying_dormant() {
        let mut world = World::new();
        world.insert_resource(Assets::<Image>::default());
        world.insert_resource(Assets::<Mesh>::default());
        world.insert_resource(Assets::<StandardMaterial>::default());
        let kit = RenderKit::from_world(&mut world);
        world.insert_resource(kit);
        world.insert_resource(Time::<()>::default());
        world.add_observer(on_shot);

        let mut schedule = Schedule::default();
        schedule.add_systems(update_fx);

        let shot = ShotFired {
            shooter_client_id: 1,
            weapon: WeaponKind::Rifle,
            from: Vec3::ZERO,
            to: Vec3::new(0.0, 0.0, -25.0),
            hit: true,
        };

        // Shot 1 spawns 3 FX entities (1 beam + 2 orbs).
        world.trigger(shot);
        world.flush();
        let count_after_first = world.query::<&Fx>().iter(&world).count();
        assert_eq!(count_after_first, 3);

        // Expire all 3 into the dormant pool.
        world.resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(0.5));
        schedule.run(&mut world);
        assert_eq!(world.query::<&Fx>().iter(&world).count(), 3);
        assert!(world.query::<&Fx>().iter(&world).all(|f| !f.active));

        // Next idle frame must not dirty dormant transforms.
        world.resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(1.0 / 60.0));
        schedule.run(&mut world);
        let tick = world.read_change_tick();
        for tr in world.query::<Ref<Transform>>().iter(&world) {
            assert_ne!(tr.last_changed(), tick, "dormant pooled FX must not dirty Transform");
        }

        // Shot 2 reuses the exact same 3 pooled entities (0 new spawns).
        world.trigger(shot);
        world.flush();
        assert_eq!(world.query::<&Fx>().iter(&world).count(), 3);
        assert!(world.query::<&Fx>().iter(&world).all(|f| f.active));
    }
}
