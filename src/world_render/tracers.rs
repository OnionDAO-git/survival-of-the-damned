//! Bullet tracers, muzzle flashes and impact sparks for `ShotFired` events.

use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use sotd_shared::protocol::ShotFired;

use super::kit::RenderKit;

/// Short-lived effect that shrinks (on X/Y, keeping Z length) to nothing over `life`.
#[derive(Component)]
pub struct Fx {
    age: f32,
    life: f32,
    base: Vec3,
    /// Shrink only the cross-section (tracers) vs uniformly (flashes/sparks).
    cross_only: bool,
}

const TRACER_LIFE: f32 = 0.1;
const TRACER_WIDTH: f32 = 0.045;

pub fn on_shot(shot: On<ShotFired>, mut commands: Commands, kit: Res<RenderKit>) {
    let s = *shot.event();
    let d = s.to - s.from;
    let len = d.length();
    if len > 0.05 {
        let dir = d / len;
        commands.spawn((
            Name::new("Tracer"),
            Mesh3d(kit.cube.clone()),
            MeshMaterial3d(kit.tracer.clone()),
            Transform::from_translation(s.from + d * 0.5)
                .with_rotation(Quat::from_rotation_arc(Vec3::Z, dir))
                .with_scale(Vec3::new(TRACER_WIDTH, TRACER_WIDTH, len)),
            Fx { age: 0.0, life: TRACER_LIFE, base: Vec3::new(TRACER_WIDTH, TRACER_WIDTH, len), cross_only: true },
            NotShadowCaster,
            NotShadowReceiver,
        ));
    }
    let fx = |life: f32, r: f32| (Transform::from_scale(Vec3::splat(r)), Fx { age: 0.0, life, base: Vec3::splat(r), cross_only: false }, NotShadowCaster, NotShadowReceiver);
    let (tr, f, a, b) = fx(0.05, 0.13);
    commands.spawn((Mesh3d(kit.sphere.clone()), MeshMaterial3d(kit.muzzle.clone()), tr.with_translation(s.from), f, a, b));
    let (tr, f, a, b) = fx(0.1, if s.hit { 0.16 } else { 0.09 });
    let mat = if s.hit { kit.spark_hit.clone() } else { kit.spark.clone() };
    commands.spawn((Mesh3d(kit.sphere.clone()), MeshMaterial3d(mat), tr.with_translation(s.to), f, a, b));
}

pub fn update_fx(mut commands: Commands, time: Res<Time>, mut fx: Query<(Entity, &mut Fx, &mut Transform)>) {
    let dt = time.delta_secs();
    for (e, mut f, mut tr) in &mut fx {
        f.age += dt;
        if f.age >= f.life {
            commands.entity(e).despawn();
            continue;
        }
        let k = 1.0 - f.age / f.life;
        tr.scale = if f.cross_only { Vec3::new(f.base.x * k, f.base.y * k, f.base.z) } else { f.base * (0.4 + 0.6 * k) };
    }
}
