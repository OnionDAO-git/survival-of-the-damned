use super::{kit::RenderKit, palette::Atmos};
use bevy::prelude::*;
use sotd_shared::pressure::{Eclipse, Predator};

/// Apply to this frame's biome target, never to the previous frame's lighting.
pub(super) fn shade(target: &mut Atmos, phase: Eclipse, darkness: &mut f32, dt: f32) {
    let amount = match phase {
        Eclipse::Day => 0.,
        Eclipse::Warning => 0.24,
        Eclipse::Night => 0.70,
    };
    *darkness += (amount - *darkness) * (1. - (-dt * 0.32).exp()); // ~96% within ten seconds
    let d = *darkness;
    target.sun_lux *= 1. - d;
    target.ambient_brightness *= 1. - 0.7 * d;
    target.fog *= Vec3::ONE - Vec3::new(0.85, 0.67, 0.35) * d;
}

pub(super) fn render_predators(
    mut commands: Commands,
    kit: Res<RenderKit>,
    time: Res<Time>,
    mut q: Query<(Entity, &Predator, Option<&mut Transform>, Has<Mesh3d>)>,
) {
    for (entity, p, tf, built) in &mut q {
        let pos = Vec3::new(p.0.x, 0.60, p.0.y);
        if !built {
            // A low, dark body, dorsal spikes, and two lit eyes. Reuse existing meshes.
            commands
                .entity(entity)
                .insert((
                    Name::new("Eclipse predator"),
                    Mesh3d(kit.sphere.clone()),
                    MeshMaterial3d(kit.gunmetal.clone()),
                    Transform::from_translation(pos).with_scale(Vec3::new(0.68, 0.50, 1.45)),
                ))
                .with_children(|body| {
                    for x in [-0.48, 0.48] {
                        body.spawn((
                            Mesh3d(kit.sphere.clone()),
                            MeshMaterial3d(kit.spark_hit.clone()),
                            Transform::from_xyz(x, 0.38, -0.78).with_scale(Vec3::splat(0.16)),
                        ));
                    }
                    for z in [-0.25, 0.22, 0.61] {
                        body.spawn((
                            Mesh3d(kit.crystal.clone()),
                            MeshMaterial3d(kit.relay_crystal[2].clone()),
                            Transform::from_xyz(0., 0.91, z).with_scale(Vec3::new(0.27, 0.92, 0.19)),
                        ));
                    }
                });
        } else if let Some(mut tf) = tf {
            let dir = pos - tf.translation;
            if dir.length_squared() > 0.001 {
                tf.look_to(dir, Vec3::Y);
                tf.translation += dir * (1. - (-time.delta_secs() * 8.).exp());
            }
        }
    }
}
