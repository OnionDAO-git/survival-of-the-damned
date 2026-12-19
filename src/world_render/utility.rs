use super::*;
use sotd_shared::utility::TacticalPad;

pub(super) fn render_pads(mut commands: Commands, kit: Res<RenderKit>, pads: Query<(Entity, &TacticalPad), Changed<TacticalPad>>) {
    for (entity, pad) in &pads {
        commands.entity(entity).insert((
            Mesh3d(kit.annulus.clone()),
            MeshMaterial3d(if pad.ready {
                kit.port_light.clone()
            } else {
                kit.gunmetal.clone()
            }),
            Transform::from_xyz(pad.pos.x, 0.06, pad.pos.y).with_scale(Vec3::splat(1.2)),
        ));
    }
}
