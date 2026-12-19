//! Player and loot visuals, attached as children of the net-driven entities.

use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use sotd_shared::protocol::{LootItem, LootKind, Player, PlayerState};

use super::kit::{RenderKit, weapon_index};
use super::palette::player_hue_bucket;
use crate::common::LocalPlayer;

/// On the player entity: handles to our visual children.
#[derive(Component)]
pub struct PlayerVisuals {
    body: Entity,
    parachute: Entity,
}

/// Hovering, spinning part of a loot visual.
#[derive(Component)]
pub struct LootSpin {
    phase: f32,
}

pub fn on_player_added(add: On<Add<Player>>, mut commands: Commands, players: Query<(&Player, Has<LocalPlayer>)>, kit: Res<RenderKit>) {
    let e = add.event().entity;
    let Ok((player, local)) = players.get(e) else { return };
    let body_mat = if local { kit.player_local.clone() } else { kit.player_hues[player_hue_bucket(player.client_id) as usize].clone() };
    let mesh = |m: &Handle<Mesh>| Mesh3d(m.clone());
    let body = commands
        .spawn((
            Name::new("PlayerBody"),
            mesh(&kit.capsule),
            MeshMaterial3d(body_mat),
            Transform::from_xyz(0.0, 0.675, 0.0),
            ChildOf(e),
        ))
        .id();
    // Head, visor, gun (pointing -Z at the right hand), backpack.
    commands.spawn((
        mesh(&kit.sphere),
        MeshMaterial3d(kit.player_skin.clone()),
        Transform::from_xyz(0.0, 1.56, 0.0).with_scale(Vec3::splat(0.21)),
        ChildOf(e),
    ));
    commands.spawn((
        mesh(&kit.cube),
        MeshMaterial3d(kit.player_visor.clone()),
        Transform::from_xyz(0.0, 1.58, -0.16).with_scale(Vec3::new(0.3, 0.08, 0.12)),
        NotShadowCaster,
        ChildOf(e),
    ));
    commands.spawn((
        mesh(&kit.cube),
        MeshMaterial3d(kit.player_dark.clone()),
        Transform::from_xyz(0.3, 1.2, -0.38).with_scale(Vec3::new(0.08, 0.11, 0.6)),
        ChildOf(e),
    ));
    commands.spawn((
        mesh(&kit.cube),
        MeshMaterial3d(kit.backpack.clone()),
        Transform::from_xyz(0.0, 1.0, 0.3).with_scale(Vec3::new(0.42, 0.52, 0.22)),
        ChildOf(e),
    ));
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
    commands.entity(e).insert(PlayerVisuals { body, parachute });
}

/// The net plugin may tag `LocalPlayer` after `Player` arrives: swap to the local color.
pub fn on_local_added(add: On<Add<LocalPlayer>>, visuals: Query<&PlayerVisuals>, mut commands: Commands, kit: Res<RenderKit>) {
    if let Ok(v) = visuals.get(add.event().entity) {
        commands.entity(v.body).insert(MeshMaterial3d(kit.player_local.clone()));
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
            let mat = kit.weapon[weapon_index(w)].clone();
            let len = match w {
                sotd_shared::weapons::WeaponKind::Pistol => 0.4,
                sotd_shared::weapons::WeaponKind::Smg => 0.6,
                sotd_shared::weapons::WeaponKind::Shotgun => 0.85,
                sotd_shared::weapons::WeaponKind::Rifle => 0.9,
                sotd_shared::weapons::WeaponKind::Sniper => 1.15,
            };
            part(&kit.cube, mat, Transform::from_scale(Vec3::new(0.12, 0.16, len)));
            part(&kit.cube, kit.player_dark.clone(), Transform::from_xyz(0.0, -0.14, len * 0.15).with_scale(Vec3::new(0.1, 0.2, 0.1)));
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
