//! Player and loot visuals, attached as children of the net-driven entities.

use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use sotd_shared::protocol::{Loadout, LootItem, LootKind, Player, PlayerState};
use sotd_shared::weapons::WeaponKind;

use super::kit::{RenderKit, weapon_index};

#[path = "armory.rs"]
mod armory;

/// On the player entity: handles to our visual children.
#[derive(Component)]
pub struct PlayerVisuals {
    body: Entity,
    parachute: Entity,
    held: Option<(WeaponKind, Entity)>,
}

#[derive(Component, Default)]
pub struct Stride {
    last: Option<Vec2>,
    phase: f32,
    amount: f32,
}

#[derive(Component)]
pub struct Leg {
    body: Entity,
    rest: Quat,
    side: f32,
    knee: bool,
}

/// Hovering, spinning part of a loot visual.
#[derive(Component)]
pub struct LootSpin {
    phase: f32,
}

pub fn on_player_added(add: On<Add<Player>>, mut commands: Commands, players: Query<&Player>, kit: Res<RenderKit>, server: Res<AssetServer>) {
    let e = add.event().entity;
    let Ok(player) = players.get(e) else { return };
    let id = super::roster::IDS[(player.client_id % super::roster::IDS.len() as u64) as usize];
    let mesh = |m: &Handle<Mesh>| Mesh3d(m.clone());
    let body = commands
        .spawn((
            Name::new(id),
            WorldAssetRoot(server.load(GltfAssetLabel::Scene(0).from_asset(format!("survivors/{id}.glb")))),
            Stride::default(),
            ChildOf(e),
        ))
        .id();
    // Parachute: dome canopy + 4 lines, shown only while Dropping.
    let parachute = commands
        .spawn((Name::new("Parachute"), Transform::default(), Visibility::Hidden, ChildOf(e)))
        .with_children(|p| {
            p.spawn((
                mesh(&kit.dome),
                MeshMaterial3d(kit.parachute.clone()),
                Transform::from_xyz(0.0, 4.2, 0.0).with_scale(Vec3::new(2.4, 1.0, 2.4)),
            ));
            for (x, z) in [(1.0f32, 1.0f32), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
                let top = Vec3::new(x * 1.6, 4.25, z * 1.6);
                let bottom = Vec3::new(x * 0.2, 1.45, z * 0.15);
                let mid = (top + bottom) * 0.5;
                let len = top.distance(bottom);
                p.spawn((
                    mesh(&kit.cube),
                    MeshMaterial3d(kit.rope.clone()),
                    Transform::from_translation(mid)
                        .with_rotation(Quat::from_rotation_arc(Vec3::Y, (top - bottom).normalize()))
                        .with_scale(Vec3::new(0.025, len, 0.025)),
                    NotShadowCaster,
                ));
            }
        })
        .id();
    commands.entity(e).insert(PlayerVisuals { body, parachute, held: None });
}

/// Follow the smoothed horizontal displacement; never modify the net-driven parent.
pub fn animate_survivors(
    time: Res<Time>,
    players: Query<(&Transform, &PlayerState), With<Player>>,
    mut bodies: Query<(&ChildOf, &mut Stride, &mut Transform), Without<Player>>,
) {
    let dt = time.delta_secs().max(0.0001);
    for (parent, mut stride, mut body) in &mut bodies {
        let Ok((player, state)) = players.get(parent.parent()) else { continue };
        let pos = player.translation.xz();
        let distance = stride.last.replace(pos).map_or(0.0, |last| pos.distance(last));
        let speed = distance / dt;
        let running = matches!(state, PlayerState::Alive | PlayerState::Lobby) && speed < 15.0;
        let target = if running { (speed / 5.0).min(1.0) } else { 0.0 };
        if target == 0.0 && stride.amount == 0.0 {
            continue;
        }
        stride.amount = target + (stride.amount - target) * (-14.0 * dt).exp();
        if stride.amount < 0.001 {
            stride.amount = 0.0;
        }
        if running {
            stride.phase = (stride.phase + distance * 2.2) % std::f32::consts::TAU;
        }
        let sway = stride.phase.sin();
        body.translation.y = 0.045 * sway.abs() * stride.amount;
        body.rotation = Quat::from_rotation_z(0.025 * sway * stride.amount);
    }
}

/// Bind each bone once as its GLB appears. Deferred inserts join the animation next frame.
#[allow(clippy::type_complexity)]
pub fn animate_legs(
    mut commands: Commands,
    named: Query<(Entity, &Name, &Transform), (Added<Name>, Without<Leg>)>,
    parents: Query<&ChildOf>,
    strides: Query<&Stride>,
    mut legs: Query<(&Leg, &mut Transform)>,
) {
    for (entity, name, transform) in &named {
        let (side, knee) = match name.as_str() {
            "mixamorig:LeftUpLeg" => (1.0, false),
            "mixamorig:RightUpLeg" => (-1.0, false),
            "mixamorig:LeftLeg" => (1.0, true),
            "mixamorig:RightLeg" => (-1.0, true),
            _ => continue,
        };
        if let Some(body) = parents.iter_ancestors::<ChildOf>(entity).find(|&ancestor| strides.contains(ancestor)) {
            commands.entity(entity).insert(Leg { body, rest: transform.rotation, side, knee });
        }
    }

    for (leg, mut transform) in &mut legs {
        let Ok(stride) = strides.get(leg.body) else { continue };
        // Fold the trailing shin as the thigh swings forward, then extend for footfall.
        let angle = if leg.knee {
            -0.72 * (leg.side * stride.phase.cos()).max(0.0)
        } else {
            0.48 * leg.side * stride.phase.sin()
        };
        let rotation = leg.rest * Quat::from_rotation_x(angle * stride.amount);
        if transform.rotation != rotation {
            transform.rotation = rotation;
        }
    }
}

#[allow(clippy::type_complexity)]
pub fn update_held_weapons(
    mut commands: Commands,
    kit: Res<RenderKit>,
    mut players: Query<(&Loadout, &mut PlayerVisuals), Or<(Changed<Loadout>, Added<PlayerVisuals>)>>,
) {
    for (loadout, mut visuals) in &mut players {
        let active = loadout.active_weapon();
        if visuals.held.map(|(kind, _)| kind) == active {
            continue;
        }
        if let Some((_, old)) = visuals.held.take() {
            commands.entity(old).despawn();
        }
        if let Some(kind) = active {
            let grip = Transform::from_xyz(0.20, 1.19, -0.35);
            let weapon = armory::spawn(&mut commands, &kit, visuals.body, kind, grip);
            visuals.held = Some((kind, weapon));
        }
    }
}

#[allow(clippy::type_complexity)]
pub fn update_parachutes(players: Query<(&PlayerState, &PlayerVisuals), Or<(Changed<PlayerState>, Added<PlayerVisuals>)>>, mut vis: Query<&mut Visibility>) {
    for (state, v) in &players {
        if let Ok(mut vis) = vis.get_mut(v.parachute) {
            vis.set_if_neq(if *state == PlayerState::Dropping { Visibility::Inherited } else { Visibility::Hidden });
        }
    }
}

pub fn on_loot_added(add: On<Add<LootItem>>, mut commands: Commands, loot: Query<&LootItem>, kit: Res<RenderKit>) {
    let e = add.event().entity;
    let Ok(item) = loot.get(e) else { return };
    let mesh = |m: &Handle<Mesh>| Mesh3d(m.clone());
    let glow = match item.kind {
        LootKind::Weapon(w, _) => kit.glow_weapon[weapon_index(w)].clone(),
        LootKind::Ammo(_) => kit.glow_ammo.clone(),
        LootKind::Medkit => kit.glow_medkit.clone(),
    };
    commands.spawn((
        mesh(&kit.glow_quad),
        MeshMaterial3d(glow),
        Transform::from_xyz(0.0, 0.03, 0.0).with_scale(Vec3::splat(0.9)),
        NotShadowCaster,
        ChildOf(e),
    ));
    let phase = (e.index_u32() as f32 * 1.618).fract() * std::f32::consts::TAU;
    let spin = commands.spawn((Name::new("LootSpin"), LootSpin { phase }, Transform::from_xyz(0.0, 0.6, 0.0), Visibility::default(), ChildOf(e))).id();
    let mut part = |m: &Handle<Mesh>, mat: Handle<StandardMaterial>, tr: Transform| {
        commands.spawn((mesh(m), MeshMaterial3d(mat), tr, ChildOf(spin)));
    };
    match item.kind {
        LootKind::Weapon(w, _) => {
            let display = Transform::from_xyz(0.0, 0.0, 0.17)
                .with_rotation(Quat::from_rotation_z(0.8))
                .with_scale(Vec3::splat(1.25));
            armory::spawn(&mut commands, &kit, spin, w, display);
        }
        LootKind::Ammo(_) => {
            part(&kit.cube, kit.ammo.clone(), Transform::from_scale(Vec3::new(0.32, 0.22, 0.22)));
        }
        LootKind::Medkit => {
            part(&kit.cube, kit.medkit.clone(), Transform::from_scale(Vec3::new(0.46, 0.32, 0.3)));
            part(&kit.cube, kit.medkit_cross.clone(), Transform::from_scale(Vec3::new(0.26, 0.07, 0.32)));
            part(&kit.cube, kit.medkit_cross.clone(), Transform::from_scale(Vec3::new(0.07, 0.24, 0.32)));
        }
    }
}

pub fn animate_loot(time: Res<Time>, mut spins: Query<(&LootSpin, &mut Transform)>) {
    let t = time.elapsed_secs();
    for (s, mut tr) in &mut spins {
        tr.translation.y = 0.6 + (t * 2.0 + s.phase).sin() * 0.08;
        tr.rotation = Quat::from_rotation_y(t * 1.4 + s.phase);
    }
}
