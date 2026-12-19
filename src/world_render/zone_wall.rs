//! The Shattering storm wall (open translucent cylinder) and the next-zone ground marker.

use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use sotd_shared::protocol::ZoneInfo;

use super::kit::RenderKit;

#[derive(Component)]
pub struct ZoneWall;

#[derive(Component)]
pub struct ZoneNext;

const WALL_HEIGHT: f32 = 150.0;
const NEXT_HEIGHT: f32 = 0.7;

pub fn setup_zone(mut commands: Commands, kit: Res<RenderKit>) {
    commands.spawn((
        Name::new("ZoneWall"),
        ZoneWall,
        Mesh3d(kit.tube.clone()),
        MeshMaterial3d(kit.zone_wall.clone()),
        Transform::default(),
        Visibility::Hidden,
        NotShadowCaster,
        NotShadowReceiver,
    ));
    commands.spawn((
        Name::new("ZoneNext"),
        ZoneNext,
        Mesh3d(kit.tube.clone()),
        MeshMaterial3d(kit.zone_next.clone()),
        Transform::default(),
        Visibility::Hidden,
        NotShadowCaster,
        NotShadowReceiver,
    ));
}

#[allow(clippy::type_complexity)]
pub fn update_zone(
    time: Res<Time>,
    zone: Query<&ZoneInfo>,
    mut wall: Query<(&mut Transform, &mut Visibility), (With<ZoneWall>, Without<ZoneNext>)>,
    mut next: Query<(&mut Transform, &mut Visibility), (With<ZoneNext>, Without<ZoneWall>)>,
    kit: Res<RenderKit>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let z = zone.iter().next().copied();
    if let Ok((mut tr, mut vis)) = wall.single_mut() {
        match z {
            Some(z) if z.radius > 0.1 => {
                *tr = Transform::from_xyz(z.center.x, -2.0, z.center.y).with_scale(Vec3::new(z.radius, WALL_HEIGHT, z.radius));
                vis.set_if_neq(Visibility::Inherited);
            }
            _ => {
                vis.set_if_neq(Visibility::Hidden);
            }
        }
    }
    if let Ok((mut tr, mut vis)) = next.single_mut() {
        match z {
            Some(z) if z.next_radius > 0.1 && z.radius > 0.1 && (z.next_radius < z.radius - 0.5 || z.next_center.distance(z.center) > 0.5) => {
                *tr = Transform::from_xyz(z.next_center.x, 0.02, z.next_center.y).with_scale(Vec3::new(z.next_radius, NEXT_HEIGHT, z.next_radius));
                vis.set_if_neq(Visibility::Inherited);
            }
            _ => {
                vis.set_if_neq(Visibility::Hidden);
            }
        }
    }
    // Scroll the storm streaks (single shared material: cheap).
    if z.is_some_and(|z| z.radius > 0.1)
        && let Some(mut m) = mats.get_mut(&kit.zone_wall)
    {
        let t = time.elapsed_secs();
        m.uv_transform = bevy::math::Affine2::from_translation(Vec2::new(t * 0.02, -t * 0.12));
    }
}
