//! Crownfall Circuit objective visuals: relay cores, their vault sockets, deposit ports,
//! and the final-arena beacon. All meshes/materials come from `RenderKit`; replicated entities
//! only gain local spatial/visual children here, never client-side mutations of protocol data.

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use sotd_shared::esports::BEACON_CONTROL_TARGET;
use sotd_shared::protocol::{EsportsInfo, NetTransform, Player, RelayCore, RelayCoreState, RelayPort};

use super::kit::RenderKit;
use crate::common::relay_visual_pos;

/// Mirrors the server control radius until that rule is exported by the shared protocol.
const BEACON_CONTROL_RADIUS: f32 = 8.0;
/// Start the sky beam above the over-shoulder camera so standing in the control circle
/// does not tint the screen.
const BEACON_COLUMN_BASE_Y: f32 = 4.0;
/// Snap instead of gliding when a replicated objective teleports farther than this (meters²).
const CORE_SNAP_DIST_SQ: f32 = 100.0;
/// Maximum distance² between a player's smoothed render `Transform` and `NetTransform` to trust
/// the render transform for frame-accurate attachment.
const CARRIER_SYNC_DIST_SQ: f32 = 25.0;
const POS_EPSILON_SQ: f32 = 1e-6;

/// Smoothstep-eased periodic wave in `[0.0, 1.0]` with zero velocity and acceleration at extrema.
#[inline]
fn ease_wave01(theta: f32) -> f32 {
    let u = 0.5 - 0.5 * theta.cos();
    u * u * (3.0 - 2.0 * u)
}

/// Smoothstep-eased periodic wave in `[-1.0, 1.0]` for organic hover and pulse curves.
#[inline]
fn ease_signed(theta: f32) -> f32 {
    ease_wave01(theta) * 2.0 - 1.0
}

/// Frame-rate-independent exponential smoothing factor, clamped against long frame hitches.
#[inline]
fn exp_damp(rate: f32, dt: f32) -> f32 {
    1.0 - (-rate * dt.clamp(0.0, 0.25)).exp()
}

/// Source of the moving part of one relay core visual.
#[derive(Component)]
pub(super) struct RelayCoreRoot {
    source: Entity,
    attached_carrier: Option<u64>,
    offset: Vec3,
    settled: bool,
}

/// Static vault socket root. Kept visible at `home_pos` even after the core leaves it.
#[derive(Component)]
pub(super) struct RelayVaultRoot {
    source: Entity,
}

#[derive(Component)]
pub(super) struct RelayCoreSpin {
    source: Entity,
    angle: f32,
    speed: f32,
    bob_phase: f32,
    pulse_phase: f32,
    height: f32,
    bob: f32,
    tilt: f32,
    pulse_amp: f32,
}

#[derive(Component)]
pub(super) struct RelayCoreGlow {
    source: Entity,
    phase: f32,
    state: RelayCoreState,
    base_scale: f32,
    pulse_amp: f32,
    pulse_freq: f32,
}

#[derive(Component)]
pub(super) struct RelayCoreCrystal {
    source: Entity,
    state: RelayCoreState,
}

#[derive(Component)]
pub(super) struct RelayPortRoot {
    source: Entity,
}

#[derive(Component)]
pub(super) struct RelayPortSpin {
    phase: f32,
    base_y: f32,
}

#[derive(Component)]
pub(super) struct BeaconRoot {
    source: Entity,
}

#[derive(Component)]
pub(super) struct BeaconColumn {
    source: Entity,
    state: BeaconVisualState,
    radius: f32,
    height: f32,
    pulse: f32,
    charge: f32,
    phase: f32,
}

#[derive(Component)]
pub(super) struct BeaconRing {
    source: Entity,
    state: BeaconVisualState,
    base_scale: f32,
    pulse: f32,
    phase: f32,
}

#[derive(Component)]
pub(super) struct BeaconCore {
    source: Entity,
    state: BeaconVisualState,
    base_y: f32,
    angle: f32,
    speed: f32,
    bob_phase: f32,
    bob: f32,
    tilt: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BeaconVisualState {
    Inactive,
    Active,
    Claimed,
}

fn core_state_index(state: RelayCoreState) -> usize {
    match state {
        RelayCoreState::Vault => 0,
        RelayCoreState::Carried => 1,
        RelayCoreState::Dropped => 2,
        RelayCoreState::Deposited => 3,
    }
}

fn beacon_state(info: &EsportsInfo) -> BeaconVisualState {
    if info.beacon_claimed_by.is_some() {
        BeaconVisualState::Claimed
    } else if info.beacon_active {
        BeaconVisualState::Active
    } else {
        BeaconVisualState::Inactive
    }
}

fn beacon_state_index(state: BeaconVisualState) -> usize {
    match state {
        BeaconVisualState::Inactive => 0,
        BeaconVisualState::Active => 1,
        BeaconVisualState::Claimed => 2,
    }
}

fn core_hover_height(state: RelayCoreState) -> f32 {
    match state {
        RelayCoreState::Vault => 1.15,
        RelayCoreState::Carried => 0.62,
        RelayCoreState::Dropped => 1.00,
        RelayCoreState::Deposited => 0.72,
    }
}

/// `(spin_speed, bob_amp, tilt_rad, scale_pulse_amp)` for each relay core state.
fn core_spin_params(state: RelayCoreState) -> (f32, f32, f32, f32) {
    match state {
        RelayCoreState::Vault => (0.90, 0.080, 0.11, 0.0),
        RelayCoreState::Carried => (1.85, 0.045, 0.05, 0.0),
        RelayCoreState::Dropped => (1.25, 0.100, 0.17, 0.055),
        RelayCoreState::Deposited => (0.32, 0.015, 0.02, 0.0),
    }
}

/// `(base_scale, pulse_amp, pulse_freq)` for each relay core ground glow state.
fn core_glow_params(state: RelayCoreState) -> (f32, f32, f32) {
    match state {
        RelayCoreState::Vault => (1.25, 0.035, 2.4),
        RelayCoreState::Carried => (1.05, 0.055, 3.8),
        RelayCoreState::Dropped => (1.35, 0.220, 5.4),
        RelayCoreState::Deposited => (0.85, 0.015, 1.6),
    }
}

fn beacon_charge(info: &EsportsInfo, state: BeaconVisualState) -> f32 {
    match state {
        BeaconVisualState::Active => (info.beacon_progress / BEACON_CONTROL_TARGET).clamp(0.0, 1.0),
        BeaconVisualState::Claimed => 1.0,
        BeaconVisualState::Inactive => 0.0,
    }
}

/// `(radius, height, pulse_amp)` for the final beacon sky column.
fn beacon_column_params(state: BeaconVisualState) -> (f32, f32, f32) {
    match state {
        BeaconVisualState::Inactive => (1.20, 16.0, 0.015),
        BeaconVisualState::Active => (1.55, 30.0, 0.075),
        BeaconVisualState::Claimed => (1.30, 24.0, 0.020),
    }
}

fn beacon_ring_pulse(state: BeaconVisualState) -> f32 {
    match state {
        BeaconVisualState::Inactive => 0.025,
        BeaconVisualState::Active => 0.120,
        BeaconVisualState::Claimed => 0.045,
    }
}

/// `(spin_speed, bob_amp, tilt_rad)` for the final beacon centerpiece crystal.
fn beacon_core_params(state: BeaconVisualState) -> (f32, f32, f32) {
    match state {
        BeaconVisualState::Inactive => (0.45, 0.030, 0.03),
        BeaconVisualState::Active => (1.35, 0.075, 0.08),
        BeaconVisualState::Claimed => (0.70, 0.045, 0.04),
    }
}

/// Convert a world position into the replicated parent entity's local space. The parent is
/// normally identity (like loot), so fast-pathing avoids constructing and inverting an affine
/// transform on every sync.
fn local_translation(parent: &Transform, world: Vec3) -> Vec3 {
    if *parent == Transform::IDENTITY {
        return world;
    }
    parent.compute_affine().inverse().transform_point3(world)
}

fn local_translation_opt(parent: Option<&Transform>, world: Vec3) -> Vec3 {
    match parent {
        Some(tf) => local_translation(tf, world),
        None => world,
    }
}

fn spawn_rod(commands: &mut Commands, kit: &RenderKit, parent: Entity, bottom: Vec3, top: Vec3, thickness: f32) {
    let delta = top - bottom;
    let len = delta.length();
    if len < 0.001 {
        return;
    }
    commands.spawn((
        Mesh3d(kit.cube.clone()),
        MeshMaterial3d(kit.gunmetal.clone()),
        Transform::from_translation((bottom + top) * 0.5)
            .with_rotation(Quat::from_rotation_arc(Vec3::Y, delta / len))
            .with_scale(Vec3::new(thickness, len, thickness)),
        ChildOf(parent),
    ));
}

pub fn on_core_added(add: On<Add<RelayCore>>, mut commands: Commands, cores: Query<(&RelayCore, Option<&Transform>)>, players: Query<(&Player, &NetTransform)>, kit: Res<RenderKit>) {
    let e = add.event().entity;
    let Ok((core, parent_transform)) = cores.get(e) else { return };
    commands.entity(e).insert_if_new((Transform::default(), Visibility::Inherited));

    let state = core.state;
    let state_index = core_state_index(state);
    let phase = (e.index_u32() as f32 * 1.618).fract() * TAU;
    let object_local = local_translation_opt(parent_transform, relay_visual_pos(core, &players));
    let attached_carrier = if state == RelayCoreState::Carried
        && let Some(id) = core.carrier_client_id
        && players.iter().any(|(player, _)| player.client_id == id)
    {
        Some(id)
    } else {
        None
    };

    let (speed, bob, tilt, pulse_amp) = core_spin_params(state);
    let (glow_base, glow_pulse, glow_freq) = core_glow_params(state);
    let height = core_hover_height(state);

    // Moving objective: additive ground halo, an angular crystal battery, and a dark
    // mechanical collar/fins. Only this root follows the carrier; the socket stays at home.
    let root = commands
        .spawn((
            Name::new("RelayCoreVisual"),
            RelayCoreRoot {
                source: e,
                attached_carrier,
                offset: Vec3::ZERO,
                settled: state != RelayCoreState::Carried,
            },
            Transform::from_translation(object_local),
            Visibility::Inherited,
            ChildOf(e),
        ))
        .id();
    commands.spawn((
        Name::new("RelayCoreGlow"),
        RelayCoreGlow { source: e, phase, state, base_scale: glow_base, pulse_amp: glow_pulse, pulse_freq: glow_freq },
        Mesh3d(kit.glow_quad.clone()),
        MeshMaterial3d(kit.relay_glow[state_index].clone()),
        Transform::from_xyz(0.0, 0.035, 0.0).with_scale(Vec3::splat(glow_base)),
        NotShadowCaster,
        NotShadowReceiver,
        ChildOf(root),
    ));
    let spin = commands
        .spawn((
            Name::new("RelayCoreSpin"),
            RelayCoreSpin { source: e, angle: phase, speed, bob_phase: phase, pulse_phase: phase, height, bob, tilt, pulse_amp },
            Transform::from_xyz(0.0, height, 0.0).with_rotation(Quat::from_rotation_y(phase) * Quat::from_rotation_z(tilt)),
            Visibility::Inherited,
            ChildOf(root),
        ))
        .id();
    commands.spawn((
        Name::new("RelayCoreCrystal"),
        RelayCoreCrystal { source: e, state },
        Mesh3d(kit.crystal.clone()),
        MeshMaterial3d(kit.relay_crystal[state_index].clone()),
        Transform::from_scale(Vec3::splat(1.05)),
        NotShadowCaster,
        ChildOf(spin),
    ));
    commands.spawn((
        Mesh3d(kit.tube.clone()),
        MeshMaterial3d(kit.gunmetal.clone()),
        Transform::from_xyz(0.0, -0.20, 0.0).with_scale(Vec3::new(0.52, 0.16, 0.52)),
        ChildOf(spin),
    ));
    commands.spawn((
        Mesh3d(kit.cylinder.clone()),
        MeshMaterial3d(kit.gunmetal.clone()),
        Transform::from_xyz(0.0, 0.43, 0.0).with_scale(Vec3::new(0.16, 0.16, 0.16)),
        ChildOf(spin),
    ));
    commands.spawn((
        Mesh3d(kit.cylinder.clone()),
        MeshMaterial3d(kit.gunmetal.clone()),
        Transform::from_xyz(0.0, -0.59, 0.0).with_scale(Vec3::new(0.18, 0.14, 0.18)),
        ChildOf(spin),
    ));
    for k in 0..3 {
        let yaw = k as f32 * TAU / 3.0;
        commands.spawn((
            Mesh3d(kit.cube.clone()),
            MeshMaterial3d(kit.gunmetal.clone()),
            Transform::from_xyz(yaw.cos() * 0.49, -0.02, yaw.sin() * 0.49)
                .with_rotation(Quat::from_rotation_y(-yaw))
                .with_scale(Vec3::new(0.06, 0.62, 0.20)),
            ChildOf(spin),
        ));
    }

    spawn_vault(&mut commands, &kit, e, parent_transform, core);
}

fn spawn_vault(commands: &mut Commands, kit: &RenderKit, e: Entity, parent_transform: Option<&Transform>, core: &RelayCore) {
    let home_local = local_translation_opt(parent_transform, core.home_pos);
    let yaw = core.id as f32 * FRAC_PI_2 + 0.35;
    let vault = commands
        .spawn((
            Name::new("RelayVaultPad"),
            RelayVaultRoot { source: e },
            Transform::from_translation(home_local).with_rotation(Quat::from_rotation_y(yaw)),
            Visibility::Inherited,
            ChildOf(e),
        ))
        .id();

    commands.spawn((
        Mesh3d(kit.cylinder.clone()),
        MeshMaterial3d(kit.gunmetal.clone()),
        Transform::from_xyz(0.0, 0.0, 0.0).with_scale(Vec3::new(1.70, 0.12, 1.70)),
        ChildOf(vault),
    ));
    commands.spawn((
        Mesh3d(kit.glow_quad.clone()),
        MeshMaterial3d(kit.relay_glow[0].clone()),
        Transform::from_xyz(0.0, 0.126, 0.0).with_scale(Vec3::splat(1.65)),
        NotShadowCaster,
        NotShadowReceiver,
        ChildOf(vault),
    ));
    for scale in [1.72, 1.02] {
        commands.spawn((
            Mesh3d(kit.annulus.clone()),
            MeshMaterial3d(kit.vault_ring.clone()),
            Transform::from_xyz(0.0, 0.14, 0.0).with_scale(Vec3::splat(scale)),
            NotShadowCaster,
            NotShadowReceiver,
            ChildOf(vault),
        ));
    }
    // Three inward-leaning socket braces with cyan tips: an empty tripod socket remains
    // readable after the crystal has been extracted.
    for k in 0..3 {
        let yaw = k as f32 * TAU / 3.0;
        let dir = Vec3::new(yaw.cos(), 0.0, yaw.sin());
        let bottom = dir * 1.34 + Vec3::Y * 0.10;
        let top = dir * 0.78 + Vec3::Y * 0.82;
        spawn_rod(commands, kit, vault, bottom, top, 0.12);
        commands.spawn((
            Mesh3d(kit.sphere.clone()),
            MeshMaterial3d(kit.vault_ring.clone()),
            Transform::from_translation(top).with_scale(Vec3::splat(0.14)),
            NotShadowCaster,
            NotShadowReceiver,
            ChildOf(vault),
        ));
    }
}

pub fn on_core_removed(remove: On<Remove<RelayCore>>, mut commands: Commands, children: Query<&Children>) {
    despawn_visual_children(remove.event().entity, &mut commands, &children);
}

pub fn on_port_added(add: On<Add<RelayPort>>, mut commands: Commands, ports: Query<(&RelayPort, Option<&Transform>)>, kit: Res<RenderKit>) {
    let e = add.event().entity;
    let Ok((port, parent_transform)) = ports.get(e) else { return };
    commands.entity(e).insert_if_new((Transform::default(), Visibility::Inherited));

    let phase = (e.index_u32() as f32 * 1.618).fract() * TAU;
    let local = local_translation_opt(parent_transform, port.pos);
    let yaw = port.id as f32 * FRAC_PI_2 + 0.2;
    let root = commands
        .spawn((
            Name::new("RelayPortVisual"),
            RelayPortRoot { source: e },
            Transform::from_translation(local).with_rotation(Quat::from_rotation_y(yaw)),
            Visibility::Inherited,
            ChildOf(e),
        ))
        .id();

    // Low deposit plinth and bright socket rings.
    commands.spawn((
        Mesh3d(kit.cylinder.clone()),
        MeshMaterial3d(kit.gunmetal.clone()),
        Transform::from_xyz(0.0, 0.0, 0.0).with_scale(Vec3::new(1.55, 0.14, 1.55)),
        ChildOf(root),
    ));
    commands.spawn((
        Mesh3d(kit.glow_quad.clone()),
        MeshMaterial3d(kit.port_glow.clone()),
        Transform::from_xyz(0.0, 0.146, 0.0).with_scale(Vec3::splat(1.55)),
        NotShadowCaster,
        NotShadowReceiver,
        ChildOf(root),
    ));
    for scale in [1.52, 0.82] {
        commands.spawn((
            Mesh3d(kit.annulus.clone()),
            MeshMaterial3d(kit.port_ring.clone()),
            Transform::from_xyz(0.0, 0.165, 0.0).with_scale(Vec3::splat(scale)),
            NotShadowCaster,
            NotShadowReceiver,
            ChildOf(root),
        ));
    }

    // Tri-pod beacon mast: three dark legs lean into a small hovering amber crystal,
    // with a faint column that makes the deposit point readable across the plaza.
    for k in 0..3 {
        let yaw = k as f32 * TAU / 3.0;
        let dir = Vec3::new(yaw.cos(), 0.0, yaw.sin());
        spawn_rod(&mut commands, &kit, root, dir * 1.28 + Vec3::Y * 0.12, dir * 0.28 + Vec3::Y * 2.25, 0.11);
    }
    commands.spawn((
        Name::new("RelayPortCrystal"),
        RelayPortSpin { phase, base_y: 1.95 },
        Mesh3d(kit.crystal.clone()),
        MeshMaterial3d(kit.port_light.clone()),
        Transform::from_xyz(0.0, 1.95, 0.0).with_scale(Vec3::splat(0.58)),
        NotShadowCaster,
        ChildOf(root),
    ));
    commands.spawn((
        Mesh3d(kit.beam_tube.clone()),
        MeshMaterial3d(kit.port_beam.clone()),
        Transform::from_xyz(0.0, 0.18, 0.0).with_scale(Vec3::new(0.32, 4.5, 0.32)),
        NotShadowCaster,
        NotShadowReceiver,
        ChildOf(root),
    ));
}

pub fn on_port_removed(remove: On<Remove<RelayPort>>, mut commands: Commands, children: Query<&Children>) {
    despawn_visual_children(remove.event().entity, &mut commands, &children);
}

pub fn on_esports_added(add: On<Add<EsportsInfo>>, mut commands: Commands, infos: Query<(&EsportsInfo, Option<&Transform>)>, kit: Res<RenderKit>) {
    let e = add.event().entity;
    let Ok((info, parent_transform)) = infos.get(e) else { return };
    commands.entity(e).insert_if_new((Transform::default(), Visibility::Inherited));

    let state = beacon_state(info);
    let state_index = beacon_state_index(state);
    let local = local_translation_opt(parent_transform, info.beacon_pos);
    let (col_radius, col_height, col_pulse) = beacon_column_params(state);
    let charge = beacon_charge(info, state);
    let initial_col_height = col_height * (0.68 + 0.32 * charge);
    let ring_pulse = beacon_ring_pulse(state);
    let (core_speed, core_bob, core_tilt) = beacon_core_params(state);

    let root = commands
        .spawn((
            Name::new("FinalBeaconVisual"),
            BeaconRoot { source: e },
            Transform::from_translation(local),
            Visibility::Inherited,
            ChildOf(e),
        ))
        .id();
    // A small physical beacon fixture anchors the sky beam to the control rings.
    commands.spawn((
        Mesh3d(kit.cylinder.clone()),
        MeshMaterial3d(kit.gunmetal.clone()),
        Transform::from_xyz(0.0, 0.0, 0.0).with_scale(Vec3::new(0.72, 0.16, 0.72)),
        ChildOf(root),
    ));
    commands.spawn((
        Name::new("FinalBeaconCore"),
        BeaconCore { source: e, state, base_y: 0.82, angle: 0.0, speed: core_speed, bob_phase: FRAC_PI_2, bob: core_bob, tilt: core_tilt },
        Mesh3d(kit.crystal.clone()),
        MeshMaterial3d(kit.beacon_crystal[state_index].clone()),
        Transform::from_xyz(0.0, 0.82, 0.0).with_scale(Vec3::splat(0.72)),
        NotShadowCaster,
        ChildOf(root),
    ));
    commands.spawn((
        Name::new("FinalBeaconColumn"),
        BeaconColumn { source: e, state, radius: col_radius, height: col_height, pulse: col_pulse, charge, phase: FRAC_PI_2 },
        Mesh3d(kit.beam_tube.clone()),
        MeshMaterial3d(kit.beacon_column[state_index].clone()),
        Transform::from_xyz(0.0, BEACON_COLUMN_BASE_Y, 0.0).with_scale(Vec3::new(col_radius, initial_col_height, col_radius)),
        NotShadowCaster,
        NotShadowReceiver,
        ChildOf(root),
    ));
    // Thin rings mark the 8 m control boundary and the beacon center without filling either in.
    for (idx, base_scale) in [BEACON_CONTROL_RADIUS, 2.2].into_iter().enumerate() {
        let phase = (FRAC_PI_2 - idx as f32 * 0.85).rem_euclid(TAU);
        commands.spawn((
            Name::new("FinalBeaconRing"),
            BeaconRing { source: e, state, base_scale, pulse: ring_pulse, phase },
            Mesh3d(kit.thin_annulus.clone()),
            MeshMaterial3d(kit.beacon_ring[state_index].clone()),
            Transform::from_xyz(0.0, 0.045, 0.0).with_scale(Vec3::new(base_scale, 1.0, base_scale)),
            NotShadowCaster,
            NotShadowReceiver,
            ChildOf(root),
        ));
    }
}

pub fn on_esports_removed(remove: On<Remove<EsportsInfo>>, mut commands: Commands, children: Query<&Children>) {
    despawn_visual_children(remove.event().entity, &mut commands, &children);
}

fn despawn_visual_children(entity: Entity, commands: &mut Commands, children: &Query<&Children>) {
    let Ok(children) = children.get(entity) else { return };
    for child in children.iter() {
        commands.entity(child).try_despawn();
    }
}

/// Follow visible carriers at render rate, glide cleanly across short pickup/drop/deposit
/// transitions, skip transform dirtying on stationary cores, and immediately snap back to
/// the latest public ping as soon as carrier visibility is revoked.
#[allow(clippy::type_complexity)]
pub fn update_core_roots(
    time: Res<Time>,
    cores: Query<(Ref<RelayCore>, Ref<Transform>), Without<RelayCoreRoot>>,
    players: Query<(&Player, &NetTransform, Option<&Transform>), (Without<RelayCore>, Without<RelayCoreRoot>)>,
    mut roots: Query<(&mut RelayCoreRoot, &mut Transform), Without<RelayCore>>,
) {
    let dt = time.delta_secs();
    let offset_decay = (-18.0 * dt.clamp(0.0, 0.25)).exp();
    let glide_alpha = exp_damp(18.0, dt);

    for (mut root, mut transform) in &mut roots {
        let Ok((core, parent)) = cores.get(root.source) else { continue };
        let is_carried = core.state == RelayCoreState::Carried;
        let source_changed = core.is_changed() || parent.is_changed();
        if !is_carried && root.settled && !source_changed {
            continue;
        }

        let mut attached_now = None;
        let mut smoothed_carrier = false;
        let world_target = if is_carried
            && let Some(id) = core.carrier_client_id
            && let Some((_, net, player_tf)) = players.iter().find(|(player, _, _)| player.client_id == id)
        {
            attached_now = Some(id);
            let pos = if let Some(tf) = player_tf
                && tf.translation.distance_squared(net.pos) <= CARRIER_SYNC_DIST_SQ
            {
                smoothed_carrier = true;
                tf.translation
            } else {
                net.pos
            };
            RelayCore::attachment_pos(pos)
        } else {
            core.pos
        };

        let target = local_translation(&parent, world_target);
        let prev_carrier = root.attached_carrier;
        let visibility_revoked = is_carried && prev_carrier.is_some() && attached_now.is_none();

        if visibility_revoked {
            // Security/visibility invariant: never let a revoked carrier transform linger.
            root.attached_carrier = None;
            root.offset = Vec3::ZERO;
            root.settled = false;
            if transform.translation.distance_squared(target) > POS_EPSILON_SQ {
                transform.translation = target;
            }
            continue;
        }

        let transitioned = prev_carrier != attached_now;
        root.attached_carrier = attached_now;

        if smoothed_carrier {
            root.settled = false;
            if transitioned {
                let delta = transform.translation - target;
                root.offset = if delta.length_squared() <= CORE_SNAP_DIST_SQ { delta } else { Vec3::ZERO };
            }
            if root.offset != Vec3::ZERO && dt > 0.0 {
                root.offset *= offset_decay;
                if root.offset.length_squared() <= POS_EPSILON_SQ {
                    root.offset = Vec3::ZERO;
                }
            }
            let desired = target + root.offset;
            if transform.translation.distance_squared(desired) > POS_EPSILON_SQ {
                transform.translation = desired;
            }
            continue;
        }

        root.offset = Vec3::ZERO;
        let dist_sq = transform.translation.distance_squared(target);
        if dist_sq <= POS_EPSILON_SQ {
            if !is_carried {
                root.settled = true;
            }
            continue;
        }

        root.settled = false;
        if dist_sq > CORE_SNAP_DIST_SQ {
            transform.translation = target;
            if !is_carried {
                root.settled = true;
            }
        } else if dt > 0.0 {
            let next = transform.translation.lerp(target, glide_alpha);
            if next.distance_squared(target) <= POS_EPSILON_SQ {
                transform.translation = target;
                if !is_carried {
                    root.settled = true;
                }
            } else {
                transform.translation = next;
            }
        }
    }
}

/// Vault home positions are static in practice; only reconcile when the replicated core or
/// its parent transform actually changes.
#[allow(clippy::type_complexity)]
pub fn update_vault_roots(
    cores: Query<(&RelayCore, &Transform), Or<(Changed<RelayCore>, Changed<Transform>)>>,
    mut vaults: Query<(&RelayVaultRoot, &mut Transform), Without<RelayCore>>,
) {
    if cores.is_empty() {
        return;
    }
    for (vault, mut transform) in &mut vaults {
        let Ok((core, parent)) = cores.get(vault.source) else { continue };
        let local = local_translation(parent, core.home_pos);
        if transform.translation.distance_squared(local) > POS_EPSILON_SQ {
            transform.translation = local;
        }
    }
}

/// Deposit ports are static; only reconcile when the replicated port or parent transform changes.
#[allow(clippy::type_complexity)]
pub fn update_port_roots(
    ports: Query<(&RelayPort, &Transform), Or<(Changed<RelayPort>, Changed<Transform>)>>,
    mut roots: Query<(&RelayPortRoot, &mut Transform), Without<RelayPort>>,
) {
    if ports.is_empty() {
        return;
    }
    for (root, mut transform) in &mut roots {
        let Ok((port, parent)) = ports.get(root.source) else { continue };
        let local = local_translation(parent, port.pos);
        if transform.translation.distance_squared(local) > POS_EPSILON_SQ {
            transform.translation = local;
        }
    }
}

/// Animate hover/spin/state pulses with continuous phase integration and damped state transitions,
/// swapping visual-child materials only on state changes.
#[allow(clippy::type_complexity)]
pub fn animate_core_visuals(
    time: Res<Time>,
    cores: Query<&RelayCore>,
    kit: Res<RenderKit>,
    mut parts: ParamSet<(
        Query<(&mut RelayCoreSpin, &mut Transform)>,
        Query<(&mut RelayCoreGlow, &mut Transform, &mut MeshMaterial3d<StandardMaterial>)>,
        Query<(&mut RelayCoreCrystal, &mut MeshMaterial3d<StandardMaterial>)>,
    )>,
) {
    let dt = time.delta_secs();
    let step_dt = dt.clamp(0.0, 0.25);
    let blend = exp_damp(8.0, step_dt);
    let height_blend = exp_damp(10.0, step_dt);

    if dt > 0.0 {
        for (mut spin, mut transform) in &mut parts.p0() {
            let Ok(core) = cores.get(spin.source) else { continue };
            let state = core.state;
            let target_height = core_hover_height(state);
            let (base_speed, target_bob, target_tilt, target_pulse) = core_spin_params(state);
            let channel_boost = if core.channel_total > 0.0 && core.channel > 0.0 {
                (core.channel / core.channel_total).clamp(0.0, 1.0) * 1.4
            } else {
                0.0
            };
            let target_speed = base_speed + channel_boost;

            spin.height += (target_height - spin.height) * height_blend;
            spin.speed += (target_speed - spin.speed) * blend;
            spin.bob += (target_bob - spin.bob) * blend;
            spin.tilt += (target_tilt - spin.tilt) * blend;
            spin.pulse_amp += (target_pulse - spin.pulse_amp) * blend;

            spin.angle = (spin.angle + spin.speed * step_dt).rem_euclid(TAU);
            spin.bob_phase = (spin.bob_phase + step_dt * 2.0).rem_euclid(TAU);
            spin.pulse_phase = (spin.pulse_phase + step_dt * 5.4).rem_euclid(TAU);

            let hover = ease_signed(spin.bob_phase);
            let wobble = spin.bob_phase.sin() * spin.tilt * 0.35;
            transform.translation.y = spin.height + hover * spin.bob;
            transform.rotation = Quat::from_rotation_y(spin.angle)
                * Quat::from_rotation_z(spin.tilt)
                * Quat::from_rotation_x(wobble);

            let scale = if spin.pulse_amp > 1e-4 {
                1.0 + spin.pulse_amp * ease_signed(spin.pulse_phase)
            } else {
                1.0
            };
            transform.scale = Vec3::splat(scale);
        }
    }

    for (mut glow, mut transform, mut material) in &mut parts.p1() {
        let Ok(core) = cores.get(glow.source) else { continue };
        let state = core.state;
        if glow.state != state {
            glow.state = state;
            material.0 = kit.relay_glow[core_state_index(state)].clone();
        }
        if dt <= 0.0 {
            continue;
        }
        let (target_base, target_pulse, target_freq) = core_glow_params(state);
        glow.base_scale += (target_base - glow.base_scale) * blend;
        glow.pulse_amp += (target_pulse - glow.pulse_amp) * blend;
        glow.pulse_freq += (target_freq - glow.pulse_freq) * blend;
        glow.phase = (glow.phase + step_dt * glow.pulse_freq).rem_euclid(TAU);

        let scale = glow.base_scale * (1.0 + glow.pulse_amp * ease_signed(glow.phase));
        transform.scale = Vec3::splat(scale);
    }

    for (mut crystal, mut material) in &mut parts.p2() {
        let Ok(core) = cores.get(crystal.source) else { continue };
        let state = core.state;
        if crystal.state != state {
            crystal.state = state;
            material.0 = kit.relay_crystal[core_state_index(state)].clone();
        }
    }
}

/// Smooth eased hover and slow precession in the port crystals; pads/masts themselves stay static.
pub fn animate_port_lights(time: Res<Time>, mut lights: Query<(&RelayPortSpin, &mut Transform)>) {
    if time.delta_secs() <= 0.0 {
        return;
    }
    let t = time.elapsed_secs();
    for (light, mut transform) in &mut lights {
        let bob_theta = (t * 1.7 + light.phase).rem_euclid(TAU);
        let spin_theta = (t * 0.9 + light.phase).rem_euclid(TAU);
        transform.translation.y = light.base_y + ease_signed(bob_theta) * 0.07;
        transform.rotation = Quat::from_rotation_y(spin_theta) * Quat::from_rotation_z(0.055 * bob_theta.sin());
    }
}

/// Keep the singleton final beacon aligned with replication and distinguish inactive,
/// active, and claimed states through prebuilt shared materials, damped transitions, and
/// smooth trigonometric motion.
#[allow(clippy::type_complexity)]
pub fn update_beacon_visuals(
    time: Res<Time>,
    infos: Query<(Ref<EsportsInfo>, Ref<Transform>)>,
    kit: Res<RenderKit>,
    mut roots: Query<
        (&BeaconRoot, &mut Transform),
        (Without<EsportsInfo>, Without<BeaconColumn>, Without<BeaconRing>, Without<BeaconCore>),
    >,
    mut parts: ParamSet<(
        Query<(&mut BeaconColumn, &mut Transform, &mut MeshMaterial3d<StandardMaterial>), Without<EsportsInfo>>,
        Query<(&mut BeaconRing, &mut Transform, &mut MeshMaterial3d<StandardMaterial>), Without<EsportsInfo>>,
        Query<(&mut BeaconCore, &mut Transform, &mut MeshMaterial3d<StandardMaterial>), Without<EsportsInfo>>,
    )>,
) {
    for (root, mut transform) in &mut roots {
        let Ok((info, parent)) = infos.get(root.source) else { continue };
        if !info.is_changed() && !parent.is_changed() {
            continue;
        }
        let local = local_translation(&parent, info.beacon_pos);
        if transform.translation.distance_squared(local) > POS_EPSILON_SQ {
            transform.translation = local;
        }
    }

    let dt = time.delta_secs();
    let step_dt = dt.clamp(0.0, 0.25);
    let state_blend = exp_damp(6.0, step_dt);
    let charge_blend = exp_damp(10.0, step_dt);

    for (mut column, mut transform, mut material) in &mut parts.p0() {
        let Ok((info, _)) = infos.get(column.source) else { continue };
        let state = beacon_state(&info);
        if column.state != state {
            column.state = state;
            material.0 = kit.beacon_column[beacon_state_index(state)].clone();
        }
        if dt <= 0.0 {
            continue;
        }
        let target_charge = beacon_charge(&info, state);
        let (target_radius, target_height, target_pulse) = beacon_column_params(state);
        column.charge += (target_charge - column.charge) * charge_blend;
        column.radius += (target_radius - column.radius) * state_blend;
        column.height += (target_height - column.height) * state_blend;
        column.pulse += (target_pulse - column.pulse) * state_blend;
        column.phase = (column.phase + step_dt * 2.4).rem_euclid(TAU);

        let wave = 1.0 + column.pulse * ease_signed(column.phase);
        let height = column.height * (0.68 + 0.32 * column.charge);
        transform.scale = Vec3::new(column.radius * wave, height, column.radius * wave);
    }

    for (mut ring, mut transform, mut material) in &mut parts.p1() {
        let Ok((info, _)) = infos.get(ring.source) else { continue };
        let state = beacon_state(&info);
        if ring.state != state {
            ring.state = state;
            material.0 = kit.beacon_ring[beacon_state_index(state)].clone();
        }
        if dt <= 0.0 {
            continue;
        }
        // Pulse in absolute meters so the 8 m gameplay boundary stays effectively stationary.
        let target_pulse = beacon_ring_pulse(state);
        ring.pulse += (target_pulse - ring.pulse) * state_blend;
        ring.phase = (ring.phase + step_dt * 2.4).rem_euclid(TAU);
        let scale = ring.base_scale + ring.pulse * ease_signed(ring.phase);
        transform.scale = Vec3::new(scale, 1.0, scale);
    }

    for (mut core, mut transform, mut material) in &mut parts.p2() {
        let Ok((info, _)) = infos.get(core.source) else { continue };
        let state = beacon_state(&info);
        if core.state != state {
            core.state = state;
            material.0 = kit.beacon_crystal[beacon_state_index(state)].clone();
        }
        if dt <= 0.0 {
            continue;
        }
        let (target_speed, target_bob, target_tilt) = beacon_core_params(state);
        core.speed += (target_speed - core.speed) * state_blend;
        core.bob += (target_bob - core.bob) * state_blend;
        core.tilt += (target_tilt - core.tilt) * state_blend;
        core.angle = (core.angle + core.speed * step_dt).rem_euclid(TAU);
        core.bob_phase = (core.bob_phase + step_dt * 1.9).rem_euclid(TAU);

        transform.translation.y = core.base_y + ease_signed(core.bob_phase) * core.bob;
        transform.rotation = Quat::from_rotation_y(core.angle)
            * Quat::from_rotation_z(core.tilt * core.bob_phase.sin());
    }
}
