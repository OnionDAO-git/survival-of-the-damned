use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use sotd_shared::power::PowerPadState;
use sotd_shared::protocol::{PowerPad, PowerProjectile};

use super::kit::RenderKit;

#[derive(Clone, Copy)]
enum PadPart {
    Ring,
    Column,
    Crystal,
}

#[derive(Component)]
pub(super) struct PadVisual {
    source: Entity,
    state: PowerPadState,
    phase: f32,
    base_scale: Vec3,
    part: PadPart,
}

pub fn on_pad_added(
    add: On<Add<PowerPad>>,
    mut commands: Commands,
    pads: Query<&PowerPad>,
    kit: Res<RenderKit>,
) {
    let entity = add.event().entity;
    let Ok(pad) = pads.get(entity) else { return };
    commands
        .entity(entity)
        .insert_if_new((Transform::default(), Visibility::Inherited));
    let root = commands
        .spawn((
            Name::new("PowerPadVisual"),
            Transform::default(),
            Visibility::Inherited,
            ChildOf(entity),
        ))
        .id();
    let pos = Vec3::new(pad.pos.x, 0.0, pad.pos.z);
    spawn_part(
        &mut commands,
        &kit,
        root,
        entity,
        pad.state,
        PadPart::Ring,
        kit.annulus.clone(),
        Vec3::new(pos.x, 0.055, pos.z),
        Vec3::new(1.65, 1.0, 1.65),
        (entity.index_u32() as f32 * 1.618).fract() * std::f32::consts::TAU,
    );
    spawn_part(
        &mut commands,
        &kit,
        root,
        entity,
        pad.state,
        PadPart::Column,
        kit.cylinder.clone(),
        Vec3::new(pos.x, 0.12, pos.z),
        Vec3::new(0.07, 0.9, 0.07),
        0.0,
    );
    spawn_part(
        &mut commands,
        &kit,
        root,
        entity,
        pad.state,
        PadPart::Crystal,
        kit.crystal.clone(),
        Vec3::new(pos.x, 1.18, pos.z),
        Vec3::splat(0.42),
        0.0,
    );
}

fn spawn_part(
    commands: &mut Commands,
    kit: &RenderKit,
    root: Entity,
    source: Entity,
    state: PowerPadState,
    part: PadPart,
    mesh: Handle<Mesh>,
    translation: Vec3,
    scale: Vec3,
    phase: f32,
) {
    commands.spawn((
        Name::new("PowerPadPart"),
        PadVisual {
            source,
            state,
            phase,
            base_scale: scale,
            part,
        },
        Mesh3d(mesh),
        MeshMaterial3d(pad_material(kit, state, part)),
        Transform::from_translation(translation).with_scale(scale),
        NotShadowCaster,
        NotShadowReceiver,
        ChildOf(root),
    ));
}

fn pad_material(kit: &RenderKit, state: PowerPadState, part: PadPart) -> Handle<StandardMaterial> {
    let index = match state {
        PowerPadState::Announced => 1,
        PowerPadState::Available => 2,
        PowerPadState::Waiting | PowerPadState::Cooldown | PowerPadState::Exhausted => 0,
    };
    match part {
        PadPart::Ring => kit.beacon_ring[index].clone(),
        PadPart::Column => kit.beacon_column[index].clone(),
        PadPart::Crystal => kit.beacon_crystal[index].clone(),
    }
}

pub fn update_pad_visuals(
    time: Res<Time>,
    kit: Res<RenderKit>,
    pads: Query<&PowerPad>,
    mut visuals: Query<(
        &mut PadVisual,
        &mut Transform,
        &mut MeshMaterial3d<StandardMaterial>,
    )>,
) {
    let now = time.elapsed_secs();
    for (mut visual, mut transform, mut material) in &mut visuals {
        let Ok(pad) = pads.get(visual.source) else {
            continue;
        };
        if visual.state != pad.state {
            visual.state = pad.state;
            material.0 = pad_material(&kit, pad.state, visual.part);
        }
        let pulse = match pad.state {
            PowerPadState::Announced => 0.15,
            PowerPadState::Available => 0.08,
            _ => 0.0,
        };
        let wave = 1.0 + pulse * (now * 4.0 + visual.phase).sin();
        transform.scale = visual.base_scale
            * if matches!(visual.part, PadPart::Crystal | PadPart::Ring) {
                wave
            } else {
                1.0
            };
    }
}

pub fn on_projectile_added(
    add: On<Add<PowerProjectile>>,
    mut commands: Commands,
    projectiles: Query<&PowerProjectile>,
    kit: Res<RenderKit>,
) {
    let entity = add.event().entity;
    let Ok(projectile) = projectiles.get(entity) else {
        return;
    };
    commands.entity(entity).insert((
        Transform::from_translation(projectile.pos),
        Visibility::Inherited,
    ));
    commands.spawn((
        Name::new("RocketVisual"),
        Mesh3d(kit.sphere.clone()),
        MeshMaterial3d(kit.beacon_crystal[1].clone()),
        Transform::from_scale(Vec3::splat(0.24)),
        NotShadowCaster,
        NotShadowReceiver,
        ChildOf(entity),
    ));
}

pub fn update_projectiles(mut projectiles: Query<(&PowerProjectile, &mut Transform)>) {
    for (projectile, mut transform) in &mut projectiles {
        transform.translation = projectile.pos;
    }
}
