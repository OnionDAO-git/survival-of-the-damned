//! Player and loot visuals, attached as children of the net-driven entities.

use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use sotd_shared::protocol::{Loadout, LootItem, LootKind, Player, PlayerState, Squad};
use sotd_shared::weapons::WeaponKind;

use super::armory;
use super::kit::{RenderKit, weapon_index};

const POS_EPS: f32 = 1e-4;
const SCALE_EPS: f32 = 1e-4;
const ROT_DOT_EPS: f32 = 0.999_995;
const HELD_WEAPON_GRIP: Vec3 = Vec3::new(0.20, 1.19, -0.35);

#[inline]
fn vec3_changed(a: Vec3, b: Vec3, eps: f32) -> bool {
    (a.x - b.x).abs() > eps || (a.y - b.y).abs() > eps || (a.z - b.z).abs() > eps
}

#[inline]
fn quat_changed(a: Quat, b: Quat) -> bool {
    a.dot(b).abs() < ROT_DOT_EPS
}

#[inline]
fn apply_transform(tr: &mut Mut<Transform>, translation: Vec3, rotation: Quat, scale: Vec3) {
    let t_changed = vec3_changed(tr.translation, translation, POS_EPS);
    let r_changed = quat_changed(tr.rotation, rotation);
    let s_changed = vec3_changed(tr.scale, scale, SCALE_EPS);
    if t_changed || r_changed || s_changed {
        let tr = tr.as_mut();
        if t_changed {
            tr.translation = translation;
        }
        if r_changed {
            tr.rotation = rotation;
        }
        if s_changed {
            tr.scale = scale;
        }
    }
}

#[inline]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let u = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

#[inline]
fn bell(u: f32, center: f32, half_width: f32) -> f32 {
    let d = (u - center).abs() / half_width;
    if d >= 1.0 {
        return 0.0;
    }
    let x = 1.0 - d;
    x * x * (3.0 - 2.0 * x)
}

/// Precomputed normalized stage weights for the tactical reload-while-running gesture.
#[derive(Clone, Copy, Default)]
struct ReloadWeights {
    env: f32,
    strip: f32,
    pouch: f32,
    insert: f32,
    seat: f32,
    rack: f32,
}

impl ReloadWeights {
    #[inline]
    fn sample(u: f32) -> Self {
        let u = u.clamp(0.0, 1.0);
        Self {
            env: smoothstep(0.0, 0.12, u) * (1.0 - smoothstep(0.88, 1.0, u)),
            strip: bell(u, 0.14, 0.14),
            pouch: bell(u, 0.36, 0.20),
            insert: bell(u, 0.63, 0.18),
            seat: bell(u, 0.67, 0.06),
            rack: bell(u, 0.81, 0.12),
        }
    }
}

pub(super) fn pad_hologram(commands: &mut Commands, kit: &RenderKit, pad: Entity, kind: WeaponKind) -> Entity {
    armory::spawn(commands, kit, pad, kind, Transform::from_xyz(0., 0.7, 0.).with_rotation(Quat::from_rotation_y(0.6)))
}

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
    reload_blend: f32,
    reload_time: f32,
    reload_duration: f32,
    was_reloading: bool,
    reload_weapon: Option<WeaponKind>,
    reload: ReloadWeights,
    ads_blend: f32,
    scoped_blend: f32,
    // Precomputed once per body in `animate_survivors` and shared across all bones in `animate_legs`.
    sin_p: f32,
    cos_p: f32,
    breath: f32,
    idle_sway: f32,
    move_g: f32,
    sprint_g: f32,
    idle_w: f32,
    hidden: bool,
    at_rest: bool,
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
    Weapon,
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
#[allow(clippy::type_complexity)]
pub fn animate_survivors(
    time: Res<Time>,
    view: Res<crate::common::LocalView>,
    players: Query<(&Transform, &PlayerState, Option<&Loadout>, Has<crate::common::LocalPlayer>), With<Player>>,
    mut bodies: Query<(&ChildOf, &mut Stride, &mut Transform, &mut Visibility), Without<Player>>,
) {
    let raw_dt = time.delta_secs();
    if raw_dt <= 0.0 {
        return;
    }
    let dt = raw_dt.min(0.1);
    for (parent, mut stride, mut body, mut vis) in &mut bodies {
        let Ok((player, state, loadout, is_local)) = players.get(parent.parent()) else { continue };
        let hide_fp = is_local && view.first_person && *state == PlayerState::Alive;
        vis.set_if_neq(if hide_fp { Visibility::Hidden } else { Visibility::Inherited });
        stride.hidden = hide_fp;

        let pos = player.translation.xz();
        let distance = stride.last.replace(pos).map_or(0.0, |last| pos.distance(last));
        let speed = distance / dt;

        if *state == PlayerState::Downed {
            stride.amount = 0.0;
            stride.sprint = 0.0;
            stride.turn_bank = 0.0;
            stride.airborne = 0.0;
            stride.land_squash = 0.0;
            stride.peak_fall = 0.0;
            stride.reload_blend = 0.0;
            stride.reload_time = 0.0;
            stride.was_reloading = false;
            stride.reload_weapon = None;
            stride.reload = ReloadWeights::default();
            stride.ads_blend = 0.0;
            stride.scoped_blend = 0.0;
            stride.move_g = 0.0;
            stride.sprint_g = 0.0;
            stride.idle_w = 0.0;
            stride.at_rest = true;
            apply_transform(
                &mut body,
                Vec3::new(0.0, 0.12, 0.0),
                Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
                Vec3::new(1.0, 0.55, 1.0),
            );
            continue;
        }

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
        let teleported = speed >= 20.0 || vy.abs() >= 30.0;
        let running = active && !teleported;

        // Horizontal locomotion & sprint blend (walk = 5.8, sprint = 11.5).
        let target_amount = if running { (speed / 5.8).clamp(0.0, 1.0) } else { 0.0 };
        let target_sprint = if running { ((speed - 6.0) / 5.0).clamp(0.0, 1.0) } else { 0.0 };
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

        // Tactical reload-while-running upper-body blend (replicated for local & remote survivors).
        let weapon = loadout.and_then(Loadout::active_weapon);
        let reloading = active && loadout.is_some_and(|l| l.reloading);
        if reloading {
            if !stride.was_reloading || stride.reload_weapon != weapon {
                let dur = weapon.map_or(2.0, |w| w.stats().reload);
                stride.reload_duration = if dur > 0.05 { dur } else { 1.8 };
                stride.reload_time = 0.0;
                stride.reload_weapon = weapon;
            }
            stride.reload_time = (stride.reload_time + dt).min(stride.reload_duration);
        } else if stride.reload_blend > 0.0 {
            stride.reload_time = (stride.reload_time + dt).min(stride.reload_duration.max(0.6));
        }
        stride.was_reloading = reloading;
        let target_reload = if reloading { 1.0 } else { 0.0 };
        let reload_rate = if reloading { 15.0 } else { 12.0 };
        stride.reload_blend = target_reload + (stride.reload_blend - target_reload) * (-reload_rate * dt).exp();
        if (stride.reload_blend - target_reload).abs() < 0.0005 {
            stride.reload_blend = target_reload;
        }
        stride.reload = if stride.reload_blend > 0.0 {
            let dur = stride.reload_duration.max(0.6);
            ReloadWeights::sample(stride.reload_time / dur)
        } else {
            ReloadWeights::default()
        };

        // ADS shoulder-brace stabilization for the local player (extra stillness while scoped).
        let aiming = is_local && active && view.aiming;
        let scoped = aiming && matches!(weapon, Some(WeaponKind::Sniper | WeaponKind::RailSniper));
        let target_ads = if aiming { 1.0 } else { 0.0 };
        let target_scoped = if scoped { 1.0 } else { 0.0 };
        let ads_rate = if aiming { 14.0 } else { 10.0 };
        stride.ads_blend = target_ads + (stride.ads_blend - target_ads) * (-ads_rate * dt).exp();
        if (stride.ads_blend - target_ads).abs() < 0.0005 {
            stride.ads_blend = target_ads;
        }
        stride.scoped_blend = target_scoped + (stride.scoped_blend - target_scoped) * (-ads_rate * dt).exp();
        if (stride.scoped_blend - target_scoped).abs() < 0.0005 {
            stride.scoped_blend = target_scoped;
        }

        if running && stride.airborne < 0.6 {
            let phase_scale = 2.15 - 0.25 * stride.sprint;
            stride.phase = (stride.phase + distance * phase_scale) % std::f32::consts::TAU;
        }
        if active {
            stride.idle_time = (stride.idle_time + dt) % (std::f32::consts::TAU * 100.0);
        }

        // Precompute shared locomotion & breathing scalars once per body for all bones.
        let grounded = 1.0 - stride.airborne;
        let move_ground = stride.amount * grounded;
        let sprint_ground = stride.sprint * grounded;
        let idle = if active { (1.0 - stride.amount).clamp(0.0, 1.0) * grounded } else { 0.0 };

        let (sin_p, cos_p) = stride.phase.sin_cos();
        let breath = if idle > 0.0 { (stride.idle_time * 1.9).sin() } else { 0.0 };
        let idle_sway = if idle > 0.0 { (stride.idle_time * 0.95).sin() } else { 0.0 };

        stride.sin_p = sin_p;
        stride.cos_p = cos_p;
        stride.breath = breath;
        stride.idle_sway = idle_sway;
        stride.move_g = move_ground;
        stride.sprint_g = sprint_ground;
        stride.idle_w = idle;
        stride.at_rest = move_ground == 0.0
            && idle == 0.0
            && stride.airborne == 0.0
            && stride.land_squash == 0.0
            && stride.turn_bank == 0.0
            && stride.reload_blend == 0.0
            && stride.ads_blend == 0.0;

        if hide_fp {
            continue;
        }

        // Apply figure-8 hip sway, idle breathing, sprint lean, turn banking, ADS stabilization, and landing squash.
        let aim_damp = (1.0 - 0.55 * stride.ads_blend - 0.25 * stride.scoped_blend).max(0.15);
        let bob_damp = (1.0 - 0.45 * stride.ads_blend - 0.20 * stride.scoped_blend).max(0.25);
        let breath_damp = (1.0 - 0.60 * stride.ads_blend - 0.25 * stride.scoped_blend).max(0.10);

        // 0.5 - 0.5 * cos(2 * phase) == sin(phase)^2: reuse cached sin_p without an extra cos().
        let bob = (sin_p * sin_p) * (0.044 + 0.028 * stride.sprint) * move_ground * bob_damp;
        let hip_sway_x = 0.022 * sin_p * (1.0 + 0.25 * stride.sprint) * move_ground * aim_damp;

        let idle_y = 0.008 * breath * idle * breath_damp;
        let idle_x = if idle > 0.0 { 0.005 * (stride.idle_time * 0.85).sin() * idle * breath_damp } else { 0.0 };

        let translation = Vec3::new(hip_sway_x + idle_x, bob + idle_y - 0.10 * stride.land_squash, 0.0);

        // Character faces -Z in Bevy: negative X rotation pitches forward, positive Z rolls left.
        let pitch = -(0.045 * stride.amount + 0.11 * stride.sprint) * grounded * (1.0 - 0.35 * stride.ads_blend)
            - 0.05 * stride.airborne
            - 0.06 * stride.land_squash;
        let roll = (0.026 * sin_p * move_ground + 0.14 * stride.turn_bank * (0.25 + 0.75 * stride.amount)) * aim_damp;
        let rotation = Quat::from_rotation_z(roll) * Quat::from_rotation_x(pitch);

        let sy = 1.0 - 0.10 * stride.land_squash + 0.03 * stride.airborne;
        let sxz = 1.0 + 0.055 * stride.land_squash - 0.015 * stride.airborne;
        let scale = Vec3::new(sxz, sy, sxz);

        apply_transform(&mut body, translation, rotation, scale);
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

#[allow(clippy::type_complexity)]
pub(super) fn update_downed_materials(
    mut commands: Commands,
    players: Query<(Entity, Ref<PlayerState>), With<Player>>,
    parents: Query<&ChildOf>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    meshes: Query<(Entity, &MeshMaterial3d<StandardMaterial>, Option<&DownedMaterial>), Without<DownedMarkerPart>>,
    new_meshes: Query<(Entity, &MeshMaterial3d<StandardMaterial>, Option<&DownedMaterial>), (Added<MeshMaterial3d<StandardMaterial>>, Without<DownedMarkerPart>)>,
) {
    let any_changed = players.iter().any(|(_, state)| state.is_changed());
    let has_new_meshes = !new_meshes.is_empty();
    if !any_changed && !has_new_meshes {
        return;
    }
    let any_downed = players.iter().any(|(_, state)| *state == PlayerState::Downed);
    if !any_changed && !any_downed {
        return;
    }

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

/// Bind each Mixamo bone once as its GLB appears. Deferred inserts join the animation next frame.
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
        if stride.hidden {
            continue;
        }

        if stride.at_rest {
            if matches!(leg.kind, BoneKind::Weapon) && vec3_changed(transform.translation, HELD_WEAPON_GRIP, POS_EPS) {
                transform.translation = HELD_WEAPON_GRIP;
            }
            if quat_changed(transform.rotation, leg.rest) {
                transform.rotation = leg.rest;
            }
            continue;
        }

        let move_g = stride.move_g;
        let sprint_g = stride.sprint_g;
        let idle = stride.idle_w;
        let sin_p = stride.sin_p;
        let cos_p = stride.cos_p;
        let breath = stride.breath;
        let idle_sway = stride.idle_sway;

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
                let r = stride.reload_blend;
                let spine_ads = stride.ads_blend * (1.0 - 0.35 * r);
                let sway_damp = (1.0 - 0.60 * spine_ads - 0.22 * stride.scoped_blend).max(0.12);
                let twist_damp = sway_damp * (1.0 - 0.40 * r);
                let rw = stride.reload;

                let yaw = (0.13 * (1.0 + 0.45 * stride.sprint) * sin_p * move_g * twist_damp
                    - 0.09 * spine_ads
                    + 0.05 * r * (rw.pouch - rw.insert))
                    * w_twist;
                let pitch = ((0.05 * move_g + 0.14 * sprint_g) * (1.0 - 0.35 * spine_ads)
                    + 0.08 * stride.land_squash
                    + 0.04 * spine_ads
                    + r * (0.06 * rw.env + 0.03 * rw.seat))
                    * w_pitch
                    - 0.032 * breath * idle * sway_damp * w_breath;
                let roll = (-0.11 * stride.turn_bank * (0.3 + 0.7 * stride.amount) * sway_damp
                    + 0.03 * r * rw.env)
                    * w_bank
                    + 0.015 * idle_sway * idle * sway_damp * w_breath;
                leg.rest * Quat::from_euler(EulerRot::YXZ, yaw, pitch, roll)
            }
            BoneKind::Head => {
                let r = stride.reload_blend;
                let spine_ads = stride.ads_blend * (1.0 - 0.35 * r);
                let sway_damp = (1.0 - 0.65 * spine_ads - 0.20 * stride.scoped_blend).max(0.10);
                let rw = stride.reload;

                let yaw = -0.06 * sin_p * move_g * sway_damp
                    + 0.08 * spine_ads
                    + r * (0.07 * rw.pouch - 0.04 * rw.insert);
                let pitch = -(0.04 * move_g + 0.13 * sprint_g) * (1.0 - 0.35 * spine_ads)
                    - 0.08 * stride.land_squash
                    + 0.022 * breath * idle * sway_damp
                    + 0.02 * spine_ads
                    + r * (0.09 * rw.env + 0.025 * rw.seat);
                let roll = 0.06 * stride.turn_bank * (0.3 + 0.7 * stride.amount) * sway_damp
                    - 0.012 * idle_sway * idle * sway_damp
                    + 0.05 * spine_ads;
                leg.rest * Quat::from_euler(EulerRot::YXZ, yaw, pitch, roll)
            }
            BoneKind::Arm(side) => {
                // Pre-multiply in shoulder space so arms swing cleanly in the sagittal plane
                // and perform tactical magazine-swap / ADS shoulder-brace cleanly over running legs.
                let r = stride.reload_blend;
                let ads_arm = stride.ads_blend * (1.0 - r);
                let scoped_arm = stride.scoped_blend * (1.0 - r);
                let swing_damp = (1.0 - 0.78 * ads_arm - 0.14 * scoped_arm) * (1.0 - 0.82 * r);
                let idle_damp = (1.0 - 0.70 * ads_arm - 0.20 * scoped_arm) * (1.0 - 0.85 * r);
                let rw = stride.reload;

                let swing = (0.14 + 0.18 * stride.sprint) * (side * sin_p) * move_g * swing_damp;
                let idle_arm = (0.025 * breath + 0.015 * side * idle_sway) * idle * idle_damp;

                let ads_pitch = if side > 0.0 { -0.14 } else { -0.16 } * ads_arm - 0.03 * scoped_arm;
                let ads_yaw = if side > 0.0 { -0.06 } else { 0.08 } * ads_arm - side * 0.03 * scoped_arm;

                let (rel_pitch, rel_yaw) = if side > 0.0 {
                    (
                        0.44 * rw.pouch - 0.16 * rw.insert - 0.26 * rw.rack - 0.08 * rw.strip,
                        0.34 * rw.pouch - 0.36 * rw.insert - 0.26 * rw.strip - 0.22 * rw.rack,
                    )
                } else {
                    (
                        -0.18 * rw.env - 0.07 * rw.seat + 0.06 * rw.rack,
                        0.22 * rw.env + 0.04 * rw.pouch,
                    )
                };

                let pitch = swing + idle_arm - 0.18 * stride.airborne + 0.08 * stride.land_squash + ads_pitch + r * rel_pitch;
                let yaw = ads_yaw + r * rel_yaw;
                if yaw.abs() > 1e-5 {
                    Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch) * leg.rest
                } else {
                    Quat::from_rotation_x(pitch) * leg.rest
                }
            }
            BoneKind::ForeArm(side) => {
                let r = stride.reload_blend;
                let ads_arm = stride.ads_blend * (1.0 - r);
                let scoped_arm = stride.scoped_blend * (1.0 - r);
                let swing_damp = (1.0 - 0.75 * ads_arm - 0.15 * scoped_arm) * (1.0 - 0.85 * r);
                let rw = stride.reload;

                let fwd_swing = (-side * sin_p).max(0.0);
                let base_bend = (0.12 * fwd_swing + 0.22 * stride.sprint) * move_g * swing_damp
                    + 0.02 * breath * idle * swing_damp
                    + 0.16 * stride.airborne
                    + 0.10 * stride.land_squash;

                let ads_bend = if side > 0.0 { 0.14 } else { 0.16 } * ads_arm + 0.03 * scoped_arm;
                let ads_inward = if side > 0.0 { 0.08 } else { 0.10 } * ads_arm + 0.03 * scoped_arm;

                let (rel_bend, rel_inward) = if side > 0.0 {
                    (
                        -0.50 * rw.pouch + 0.30 * rw.insert + 0.12 * rw.seat + 0.42 * rw.rack + 0.18 * rw.strip,
                        -0.20 * rw.pouch + 0.14 * rw.insert + 0.12 * rw.strip + 0.18 * rw.rack,
                    )
                } else {
                    (0.24 * rw.env + 0.09 * rw.seat, 0.16 * rw.env)
                };

                let bend = base_bend + ads_bend + r * rel_bend;
                let inward = ads_inward + r * rel_inward;
                if inward.abs() > 1e-5 {
                    leg.rest * Quat::from_rotation_y(-side * inward) * Quat::from_rotation_z(side * bend)
                } else {
                    leg.rest * Quat::from_rotation_z(side * bend)
                }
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
            BoneKind::Weapon => {
                let r = stride.reload_blend;
                let ads = stride.ads_blend * (1.0 - r);
                let rw = stride.reload;
                let target_pos = HELD_WEAPON_GRIP
                    + Vec3::new(-0.04, 0.04, 0.03) * ads
                    + Vec3::new(-0.05 * rw.env, 0.03 * rw.env + 0.025 * rw.seat, 0.02 * rw.env) * r;
                if vec3_changed(transform.translation, target_pos, POS_EPS) {
                    transform.translation = target_pos;
                }
                let yaw = 0.04 * ads + 0.22 * r * rw.env;
                let pitch = r * (0.24 * rw.env + 0.08 * rw.seat - 0.05 * rw.rack);
                let roll = -0.03 * ads - 0.38 * r * rw.env;
                if yaw.abs() > 1e-5 || pitch.abs() > 1e-5 || roll.abs() > 1e-5 {
                    leg.rest * Quat::from_euler(EulerRot::YXZ, yaw, pitch, roll)
                } else {
                    leg.rest
                }
            }
        };

        if quat_changed(transform.rotation, rotation) {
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
            let grip = Transform::from_translation(HELD_WEAPON_GRIP);
            let weapon = armory::spawn(&mut commands, &kit, visuals.body, kind, grip);
            commands.entity(weapon).insert(Leg { body: visuals.body, rest: Quat::IDENTITY, kind: BoneKind::Weapon });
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
    if time.delta_secs() == 0.0 {
        return;
    }
    let t = time.elapsed_secs();
    let t_bob = t * 2.0;
    let t_rot = t * 1.4;
    for (s, mut tr) in &mut spins {
        let target_y = 0.6 + (t_bob + s.phase).sin() * 0.08;
        let target_rot = Quat::from_rotation_y(t_rot + s.phase);
        let y_changed = (tr.translation.y - target_y).abs() > POS_EPS;
        let r_changed = quat_changed(tr.rotation, target_rot);
        if y_changed || r_changed {
            let tr = tr.as_mut();
            if y_changed {
                tr.translation.y = target_y;
            }
            if r_changed {
                tr.rotation = target_rot;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn epsilon_guards_ignore_sub_threshold_deltas_and_quat_sign_flip() {
        assert!(!vec3_changed(Vec3::ZERO, Vec3::splat(5e-5), POS_EPS));
        assert!(vec3_changed(Vec3::ZERO, Vec3::new(2e-4, 0.0, 0.0), POS_EPS));
        let q = Quat::from_rotation_y(0.75);
        assert!(!quat_changed(q, -q));
        assert!(!quat_changed(q, Quat::from_rotation_y(0.7501)));
        assert!(quat_changed(q, Quat::from_rotation_y(0.77)));
    }

    #[test]
    fn reload_weights_are_bounded_and_vanish_at_endpoints() {
        let start = ReloadWeights::sample(0.0);
        let end = ReloadWeights::sample(1.0);
        assert_eq!(start.env, 0.0);
        assert_eq!(end.env, 0.0);
        assert_eq!(start.pouch, 0.0);
        assert_eq!(end.rack, 0.0);

        let pouch = ReloadWeights::sample(0.36);
        assert!(pouch.env > 0.99);
        assert!((pouch.pouch - 1.0).abs() < 1e-6);

        let seat = ReloadWeights::sample(0.67);
        assert!((seat.seat - 1.0).abs() < 1e-6);
        assert!(seat.insert > 0.7);
    }

    #[test]
    fn stationary_dead_and_downed_bones_do_not_dirty_transforms() {
        let mut world = World::new();
        let mut time = Time::<()>::default();
        time.advance_by(std::time::Duration::from_secs_f32(1.0 / 60.0));
        world.insert_resource(time);
        world.insert_resource(crate::common::LocalView::default());

        let player = world
            .spawn((
                Player { client_id: 1, name: "P".into(), is_bot: false },
                Transform::default(),
                PlayerState::Downed,
                Loadout::default(),
            ))
            .id();
        let body = world
            .spawn((Stride::default(), Transform::default(), Visibility::Inherited, ChildOf(player)))
            .id();
        let arm = world
            .spawn((Leg { body, rest: Quat::IDENTITY, kind: BoneKind::Arm(1.0) }, Transform::default()))
            .id();

        let mut schedule = Schedule::default();
        schedule.add_systems((animate_survivors, animate_legs.after(animate_survivors)));

        // Frame 1 settles the downed pose.
        schedule.run(&mut world);
        // Frame 2 must not dirty body or bone Transform.
        world.resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(1.0 / 60.0));
        schedule.run(&mut world);
        let tick = world.read_change_tick();
        let body_changed = world.entity(body).get_ref::<Transform>().unwrap().last_changed();
        let arm_changed = world.entity(arm).get_ref::<Transform>().unwrap().last_changed();
        assert_ne!(body_changed, tick, "downed body transform must not dirty every frame");
        assert_ne!(arm_changed, tick, "settled bone transform must not dirty every frame");
    }

    #[test]
    fn reload_while_running_animates_arms_while_legs_keep_sprinting() {
        let mut world = World::new();
        let mut time = Time::<()>::default();
        time.advance_by(std::time::Duration::from_secs_f32(1.0 / 60.0));
        world.insert_resource(time);
        world.insert_resource(crate::common::LocalView::default());

        let mut loadout = Loadout::default();
        loadout.slots[0] = Some(WeaponKind::Rifle);
        loadout.reloading = true;

        let player = world
            .spawn((
                Player { client_id: 2, name: "Runner".into(), is_bot: false },
                Transform::default(),
                PlayerState::Alive,
                loadout,
            ))
            .id();
        let body = world
            .spawn((Stride::default(), Transform::default(), Visibility::Inherited, ChildOf(player)))
            .id();
        let left_arm = world
            .spawn((Leg { body, rest: Quat::IDENTITY, kind: BoneKind::Arm(1.0) }, Transform::default()))
            .id();
        let left_forearm = world
            .spawn((Leg { body, rest: Quat::IDENTITY, kind: BoneKind::ForeArm(1.0) }, Transform::default()))
            .id();
        let left_thigh = world
            .spawn((Leg { body, rest: Quat::IDENTITY, kind: BoneKind::UpLeg(1.0) }, Transform::default()))
            .id();

        let mut schedule = Schedule::default();
        schedule.add_systems((animate_survivors, animate_legs.after(animate_survivors)));

        let dt = 1.0 / 30.0;
        let mut max_thigh_angle = 0.0_f32;
        let mut max_forearm_angle = 0.0_f32;
        let mut max_arm_angle = 0.0_f32;
        for step in 0..35 {
            world.get_mut::<Transform>(player).unwrap().translation.z = -(step as f32) * 11.0 * dt;
            world.resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(dt));
            schedule.run(&mut world);
            max_thigh_angle = max_thigh_angle.max(world.get::<Transform>(left_thigh).unwrap().rotation.angle_between(Quat::IDENTITY));
            max_forearm_angle = max_forearm_angle.max(world.get::<Transform>(left_forearm).unwrap().rotation.angle_between(Quat::IDENTITY));
            max_arm_angle = max_arm_angle.max(world.get::<Transform>(left_arm).unwrap().rotation.angle_between(Quat::IDENTITY));
        }

        assert!(max_thigh_angle > 0.5, "legs must keep sprinting during reload (got {max_thigh_angle})");
        assert!(max_arm_angle > 0.3, "left arm must perform magazine-swap motion (got {max_arm_angle})");
        assert!(max_forearm_angle > 0.3, "left forearm must bend during pouch/mag swap (got {max_forearm_angle})");
    }

    #[test]
    fn ads_shoulder_brace_stabilizes_spine_sway() {
        let run_case = |aiming: bool, weapon: WeaponKind| -> f32 {
            let mut world = World::new();
            world.insert_resource(Time::<()>::default());
            world.insert_resource(crate::common::LocalView { aiming, ..default() });

            let mut loadout = Loadout::default();
            loadout.slots[0] = Some(weapon);
            let player = world
                .spawn((
                    Player { client_id: 3, name: "Aim".into(), is_bot: false },
                    crate::common::LocalPlayer,
                    Transform::default(),
                    PlayerState::Alive,
                    loadout,
                ))
                .id();
            let body = world
                .spawn((Stride::default(), Transform::default(), Visibility::Inherited, ChildOf(player)))
                .id();
            let mut schedule = Schedule::default();
            schedule.add_systems(animate_survivors);

            let dt = 1.0 / 30.0;
            let mut max_sway_x = 0.0_f32;
            for step in 0..45 {
                world.get_mut::<Transform>(player).unwrap().translation.z = -(step as f32) * 8.0 * dt;
                world.resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(dt));
                schedule.run(&mut world);
                if step >= 20 {
                    max_sway_x = max_sway_x.max(world.get::<Transform>(body).unwrap().translation.x.abs());
                }
            }
            max_sway_x
        };

        let hip_sway = run_case(false, WeaponKind::Sniper);
        let scoped_sway = run_case(true, WeaponKind::Sniper);
        assert!(scoped_sway < hip_sway * 0.4, "scoped ADS should strongly damp body sway ({scoped_sway} vs {hip_sway})");
    }
}
