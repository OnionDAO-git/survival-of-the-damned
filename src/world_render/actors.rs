//! Player and loot visuals, attached as children of the net-driven entities.

use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use sotd_shared::protocol::{Loadout, LootItem, LootKind, Player, PlayerState, Squad};
use sotd_shared::weapons::WeaponKind;

use super::kit::{RenderKit, weapon_index};

#[path = "armory.rs"]
mod armory;

/// On the player entity: handles to our visual children.
#[derive(Component)]
pub struct PlayerVisuals {
    body: Entity,
    parachute: Entity,
    downed_marker: Entity,
    held: Option<(WeaponKind, Entity)>,
}

#[derive(Component)]
pub(super) struct DownedMaterial(Handle<StandardMaterial>);

#[derive(Component)]
pub(super) struct DownedMarkerPart;

#[derive(Component, Default)]
pub struct Stride {
    last: Option<Vec2>,
    last_y: Option<f32>,
    last_yaw: Option<f32>,
    phase: f32,
    amount: f32,
    sprint: f32,
    turn_bank: f32,
    airborne: f32,
    land_squash: f32,
    peak_fall: f32,
    idle_time: f32,
}

#[derive(Clone, Copy)]
enum BoneKind {
    Hips,
    Spine,
    Spine1,
    Spine2,
    Head,
    Arm(f32),
    ForeArm(f32),
    UpLeg(f32),
    Leg(f32),
    Foot(f32),
}

#[derive(Component)]
pub struct Leg {
    body: Entity,
    rest: Quat,
    kind: BoneKind,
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
    let downed_marker = commands
        .spawn((Name::new("Squad downed marker"), Transform::from_xyz(0.0, 2.35, 0.0), Visibility::Hidden, ChildOf(e)))
        .with_children(|marker| {
            for scale in [Vec3::new(0.12, 0.72, 0.12), Vec3::new(0.68, 0.12, 0.12), Vec3::new(0.12, 0.12, 0.68)] {
                marker.spawn((DownedMarkerPart, mesh(&kit.cube), MeshMaterial3d(kit.medkit_cross.clone()), Transform::from_scale(scale), NotShadowCaster));
            }
        })
        .id();
    commands.entity(e).insert(PlayerVisuals { body, parachute, downed_marker, held: None });
}

/// Follow the smoothed horizontal displacement; never modify the net-driven parent.
pub fn animate_survivors(
    time: Res<Time>,
    view: Res<crate::common::LocalView>,
    players: Query<(&Transform, &PlayerState, Has<crate::common::LocalPlayer>), With<Player>>,
    mut bodies: Query<(&ChildOf, &mut Stride, &mut Transform, &mut Visibility), Without<Player>>,
) {
    let dt = time.delta_secs().clamp(0.0001, 0.1);
    for (parent, mut stride, mut body, mut vis) in &mut bodies {
        let Ok((player, state, is_local)) = players.get(parent.parent()) else { continue };
        let hide_fp = is_local && view.first_person && *state == PlayerState::Alive;
        vis.set_if_neq(if hide_fp { Visibility::Hidden } else { Visibility::Inherited });
        if *state == PlayerState::Downed {
            stride.last = Some(player.translation.xz());
            stride.last_y = Some(player.translation.y);
            let fwd = player.forward();
            stride.last_yaw = Some((-fwd.x).atan2(-fwd.z));
            stride.amount = 0.0;
            stride.sprint = 0.0;
            stride.turn_bank = 0.0;
            stride.airborne = 0.0;
            body.translation = Vec3::new(0.0, 0.12, 0.0);
            body.rotation = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
            body.scale = Vec3::new(1.0, 0.55, 1.0);
            continue;
        }
        let pos = player.translation.xz();
        let distance = stride.last.replace(pos).map_or(0.0, |last| pos.distance(last));
        let speed = distance / dt;
        let y = player.translation.y;
        let vy = stride.last_y.replace(y).map_or(0.0, |last_y| (y - last_y) / dt);

        let fwd = player.forward();
        let yaw = (-fwd.x).atan2(-fwd.z);
        let dyaw = stride.last_yaw.replace(yaw).map_or(0.0, |last_yaw| {
            let mut d = yaw - last_yaw;
            if d > std::f32::consts::PI {
                d -= std::f32::consts::TAU;
            } else if d < -std::f32::consts::PI {
                d += std::f32::consts::TAU;
            }
            d
        });

        let active = matches!(state, PlayerState::Alive | PlayerState::Lobby);
        let dropping = *state == PlayerState::Dropping;
        let teleported = speed >= 15.0 || vy.abs() >= 30.0;
        let running = active && !teleported;

        // Horizontal locomotion & sprint blend (walk = 5.0, sprint = 8.0).
        let target_amount = if running { (speed / 5.0).clamp(0.0, 1.0) } else { 0.0 };
        let target_sprint = if running { ((speed - 5.2) / 2.6).clamp(0.0, 1.0) } else { 0.0 };
        stride.amount = target_amount + (stride.amount - target_amount) * (-12.0 * dt).exp();
        if stride.amount < 0.0005 {
            stride.amount = 0.0;
        }
        stride.sprint = target_sprint + (stride.sprint - target_sprint) * (-8.0 * dt).exp();
        if stride.sprint < 0.0005 {
            stride.sprint = 0.0;
        }

        // Smooth angular turn bank (-1..1, positive = turning left).
        let target_bank = if running || dropping {
            (dyaw / dt / 4.5).clamp(-1.0, 1.0)
        } else {
            0.0
        };
        stride.turn_bank = target_bank + (stride.turn_bank - target_bank) * (-9.0 * dt).exp();
        if stride.turn_bank.abs() < 0.0005 {
            stride.turn_bank = 0.0;
        }

        // Airborne detection and landing squash impulse.
        if dropping {
            stride.peak_fall = stride.peak_fall.max(4.0);
        } else if running && vy < -0.9 {
            stride.peak_fall = stride.peak_fall.max(-vy);
        } else if teleported {
            stride.peak_fall = 0.0;
        }

        let is_airborne = dropping || (running && vy.abs() > 0.65);
        let target_air = if is_airborne { 1.0 } else { 0.0 };
        let air_rate = if is_airborne { 14.0 } else { 16.0 };
        stride.airborne = target_air + (stride.airborne - target_air) * (-air_rate * dt).exp();
        if stride.airborne < 0.0005 {
            stride.airborne = 0.0;
        }

        if !is_airborne && active && !teleported && stride.peak_fall > 1.2 {
            let impulse = (stride.peak_fall / 7.0).clamp(0.25, 1.0);
            stride.land_squash = stride.land_squash.max(impulse);
            stride.peak_fall = 0.0;
        }
        stride.land_squash *= (-10.0 * dt).exp();
        if stride.land_squash < 0.0005 {
            stride.land_squash = 0.0;
        }

        if running && stride.airborne < 0.6 {
            let phase_scale = 2.15 - 0.25 * stride.sprint;
            stride.phase = (stride.phase + distance * phase_scale) % std::f32::consts::TAU;
        }
        stride.idle_time = (stride.idle_time + dt) % (std::f32::consts::TAU * 100.0);

        // Apply figure-8 hip sway, idle breathing, sprint lean, turn banking, and landing squash.
        let grounded = 1.0 - stride.airborne;
        let move_ground = stride.amount * grounded;
        let idle = (1.0 - stride.amount).clamp(0.0, 1.0) * grounded;

        let sin_p = stride.phase.sin();
        let bob = (0.5 - 0.5 * (2.0 * stride.phase).cos()) * (0.044 + 0.028 * stride.sprint) * move_ground;
        let hip_sway_x = 0.022 * sin_p * (1.0 + 0.25 * stride.sprint) * move_ground;

        let breath = (stride.idle_time * 1.9).sin();
        let idle_y = 0.008 * breath * idle;
        let idle_x = 0.005 * (stride.idle_time * 0.85).sin() * idle;

        body.translation.x = hip_sway_x + idle_x;
        body.translation.y = bob + idle_y - 0.10 * stride.land_squash;
        body.translation.z = 0.0;

        // Character faces -Z in Bevy: negative X rotation pitches forward, positive Z rolls left.
        let pitch = -(0.045 * stride.amount + 0.11 * stride.sprint) * grounded
            - 0.05 * stride.airborne
            - 0.06 * stride.land_squash;
        let roll = 0.026 * sin_p * move_ground
            + 0.14 * stride.turn_bank * (0.25 + 0.75 * stride.amount);
        body.rotation = Quat::from_rotation_z(roll) * Quat::from_rotation_x(pitch);

        let sy = 1.0 - 0.10 * stride.land_squash + 0.03 * stride.airborne;
        let sxz = 1.0 + 0.055 * stride.land_squash - 0.015 * stride.airborne;
        body.scale = Vec3::new(sxz, sy, sxz);
    }
}

pub fn update_squad_downed_markers(
    local: Query<&Squad, With<crate::common::LocalPlayer>>,
    players: Query<(&PlayerState, Option<&Squad>, &PlayerVisuals), With<Player>>,
    mut visibility: Query<&mut Visibility>,
) {
    let local_squad = local.single().ok().copied();
    for (state, squad, visuals) in &players {
        if let Ok(mut marker) = visibility.get_mut(visuals.downed_marker) {
            let shown = *state == PlayerState::Downed && squad.copied() == local_squad && local_squad.is_some();
            marker.set_if_neq(if shown { Visibility::Inherited } else { Visibility::Hidden });
        }
    }
}

pub(super) fn update_downed_materials(
    mut commands: Commands,
    players: Query<(Entity, Ref<PlayerState>), With<Player>>,
    parents: Query<&ChildOf>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    meshes: Query<(Entity, &MeshMaterial3d<StandardMaterial>, Option<&DownedMaterial>), Without<DownedMarkerPart>>,
    new_meshes: Query<(Entity, &MeshMaterial3d<StandardMaterial>, Option<&DownedMaterial>), (Added<MeshMaterial3d<StandardMaterial>>, Without<DownedMarkerPart>)>,
) {
    let states: std::collections::HashMap<Entity, bool> = players.iter().map(|(e, state)| (e, *state == PlayerState::Downed)).collect();
    let changed: Vec<Entity> = players.iter().filter_map(|(e, state)| state.is_changed().then_some(e)).collect();
    let mut updated = std::collections::HashSet::new();
    for player in changed {
        let downed = states.get(&player).copied().unwrap_or(false);
        for (entity, material, original) in &meshes {
            if parents.iter_ancestors::<ChildOf>(entity).any(|ancestor| ancestor == player) {
                set_downed_material(&mut commands, &mut materials, entity, &material.0, original, downed);
                updated.insert(entity);
            }
        }
    }
    for (entity, material, original) in &new_meshes {
        if updated.contains(&entity) {
            continue;
        }
        let owner = parents.iter_ancestors::<ChildOf>(entity).find(|ancestor| states.contains_key(ancestor));
        if let Some(owner) = owner {
            set_downed_material(&mut commands, &mut materials, entity, &material.0, original, states[&owner]);
        }
    }
}

fn set_downed_material(
    commands: &mut Commands,
    materials: &mut Assets<StandardMaterial>,
    entity: Entity,
    current: &Handle<StandardMaterial>,
    original: Option<&DownedMaterial>,
    downed: bool,
) {
    if downed && original.is_none() {
        let Some(source) = materials.get(current) else { return };
        let mut desaturated = source.clone();
        desaturated.base_color = Color::srgba(0.42, 0.44, 0.48, source.base_color.alpha());
        desaturated.emissive = LinearRgba::BLACK;
        desaturated.metallic = 0.0;
        let original = current.clone();
        let tinted = materials.add(desaturated);
        commands.entity(entity).insert((MeshMaterial3d(tinted), DownedMaterial(original)));
    } else if !downed && let Some(original) = original {
        commands.entity(entity).insert(MeshMaterial3d(original.0.clone())).remove::<DownedMaterial>();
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
        let kind = match name.as_str() {
            "mixamorig:Hips" => BoneKind::Hips,
            "mixamorig:Spine" => BoneKind::Spine,
            "mixamorig:Spine1" => BoneKind::Spine1,
            "mixamorig:Spine2" => BoneKind::Spine2,
            "mixamorig:Head" => BoneKind::Head,
            "mixamorig:LeftArm" => BoneKind::Arm(1.0),
            "mixamorig:RightArm" => BoneKind::Arm(-1.0),
            "mixamorig:LeftForeArm" => BoneKind::ForeArm(1.0),
            "mixamorig:RightForeArm" => BoneKind::ForeArm(-1.0),
            "mixamorig:LeftUpLeg" => BoneKind::UpLeg(1.0),
            "mixamorig:RightUpLeg" => BoneKind::UpLeg(-1.0),
            "mixamorig:LeftLeg" => BoneKind::Leg(1.0),
            "mixamorig:RightLeg" => BoneKind::Leg(-1.0),
            "mixamorig:LeftFoot" => BoneKind::Foot(1.0),
            "mixamorig:RightFoot" => BoneKind::Foot(-1.0),
            _ => continue,
        };
        if let Some(body) = parents.iter_ancestors::<ChildOf>(entity).find(|&ancestor| strides.contains(ancestor)) {
            commands.entity(entity).insert(Leg { body, rest: transform.rotation, kind });
        }
    }

    for (leg, mut transform) in &mut legs {
        let Ok(stride) = strides.get(leg.body) else { continue };

        let grounded = 1.0 - stride.airborne;
        let move_g = stride.amount * grounded;
        let sprint_g = stride.sprint * grounded;
        let idle = (1.0 - stride.amount).clamp(0.0, 1.0) * grounded;

        let sin_p = stride.phase.sin();
        let cos_p = stride.phase.cos();
        let breath = (stride.idle_time * 1.9).sin();
        let idle_sway = (stride.idle_time * 0.95).sin();

        // In Mixamo rig space (under 180 deg Y Character root):
        // +Z is forward, +Y is up, +X is character-left.
        let rotation = match leg.kind {
            BoneKind::Hips => {
                let yaw = -0.09 * (1.0 + 0.35 * stride.sprint) * sin_p * move_g;
                let pitch = 0.08 * stride.land_squash;
                let roll = 0.045 * sin_p * move_g;
                leg.rest * Quat::from_euler(EulerRot::YXZ, yaw, pitch, roll)
            }
            BoneKind::Spine | BoneKind::Spine1 | BoneKind::Spine2 => {
                let (w_twist, w_pitch, w_breath, w_bank) = match leg.kind {
                    BoneKind::Spine => (0.30, 0.30, 0.25, 0.30),
                    BoneKind::Spine1 => (0.35, 0.35, 0.40, 0.35),
                    _ => (0.35, 0.35, 0.35, 0.35),
                };
                let yaw = 0.13 * (1.0 + 0.45 * stride.sprint) * sin_p * move_g * w_twist;
                let pitch = ((0.05 * move_g + 0.14 * sprint_g) + 0.08 * stride.land_squash) * w_pitch
                    - 0.032 * breath * idle * w_breath;
                let roll = -0.11 * stride.turn_bank * (0.3 + 0.7 * stride.amount) * w_bank
                    + 0.015 * idle_sway * idle * w_breath;
                leg.rest * Quat::from_euler(EulerRot::YXZ, yaw, pitch, roll)
            }
            BoneKind::Head => {
                let yaw = -0.06 * sin_p * move_g;
                let pitch = -(0.04 * move_g + 0.13 * sprint_g + 0.08 * stride.land_squash)
                    + 0.022 * breath * idle;
                let roll = 0.06 * stride.turn_bank * (0.3 + 0.7 * stride.amount)
                    - 0.012 * idle_sway * idle;
                leg.rest * Quat::from_euler(EulerRot::YXZ, yaw, pitch, roll)
            }
            BoneKind::Arm(side) => {
                // Pre-multiply X rotation in shoulder space so arms swing cleanly in the sagittal plane.
                let swing = (0.14 + 0.18 * stride.sprint) * (side * sin_p) * move_g;
                let idle_arm = 0.025 * breath * idle + 0.015 * side * idle_sway * idle;
                let pitch = swing + idle_arm - 0.18 * stride.airborne + 0.08 * stride.land_squash;
                Quat::from_rotation_x(pitch) * leg.rest
            }
            BoneKind::ForeArm(side) => {
                let fwd_swing = (-side * sin_p).max(0.0);
                let bend = (0.12 * fwd_swing + 0.22 * stride.sprint) * move_g
                    + 0.02 * breath * idle
                    + 0.16 * stride.airborne
                    + 0.10 * stride.land_squash;
                leg.rest * Quat::from_rotation_z(side * bend)
            }
            BoneKind::UpLeg(side) => {
                let swing_amp = 0.48 + 0.22 * stride.sprint;
                let stride_angle = -swing_amp * (side * sin_p) * move_g;
                let air_tuck = (-0.42 - 0.12 * side) * stride.airborne;
                let land_crouch = -0.22 * stride.land_squash;
                leg.rest * Quat::from_rotation_x(stride_angle + air_tuck + land_crouch)
            }
            BoneKind::Leg(side) => {
                // Fold the trailing shin backward (+X) as the thigh swings forward, plus landing/airborne bend.
                let recovery = (side * cos_p).max(0.0);
                let fold = (0.72 + 0.30 * stride.sprint) * recovery * move_g;
                let air_bend = (0.68 + 0.14 * side) * stride.airborne;
                let land_bend = 0.42 * stride.land_squash;
                leg.rest * Quat::from_rotation_x(fold + air_bend + land_bend)
            }
            BoneKind::Foot(side) => {
                // Plantarflex (+X) during push-off, dorsiflex (-X) during swing-through / toe-lift.
                let push_off = (-side * sin_p).max(0.0) * (0.28 + 0.12 * stride.sprint) * move_g;
                let toe_lift = (side * sin_p).max(0.0) * 0.20 * move_g;
                let air_point = 0.22 * stride.airborne;
                let land_flex = -0.18 * stride.land_squash;
                leg.rest * Quat::from_rotation_x(push_off - toe_lift + air_point + land_flex)
            }
        };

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
