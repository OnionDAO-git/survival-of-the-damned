//! Crownfall Circuit objective visuals: relay cores, their vault sockets, deposit ports,
//! and the final-arena beacon. All meshes/materials come from `RenderKit`; replicated entities
//! only gain local spatial/visual children here, never client-side mutations of protocol data.

use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use sotd_shared::esports::BEACON_CONTROL_TARGET;
use sotd_shared::protocol::{EsportsInfo, RelayCore, RelayCoreState, RelayPort};

use super::kit::RenderKit;

/// Mirrors the server control radius until that rule is exported by the shared protocol.
const BEACON_CONTROL_RADIUS: f32 = 8.0;
/// Start the sky beam above the over-shoulder camera so standing in the control circle
/// does not tint the screen.
const BEACON_COLUMN_BASE_Y: f32 = 4.0;

/// World-space smoothing/follow state for the moving part of one relay core visual.
#[derive(Component)]
pub(super) struct RelayCoreRoot {
    source: Entity,
    smoothed: Vec3,
}

/// Static vault socket root. Kept visible at `home_pos` even after the core leaves it.
#[derive(Component)]
pub(super) struct RelayVaultRoot {
    source: Entity,
}

#[derive(Component)]
pub(super) struct RelayCoreSpin {
    source: Entity,
    phase: f32,
    height: f32,
}

#[derive(Component)]
pub(super) struct RelayCoreGlow {
    source: Entity,
    phase: f32,
    state: RelayCoreState,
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
}

#[derive(Component)]
pub(super) struct BeaconRing {
    source: Entity,
    state: BeaconVisualState,
    base_scale: f32,
}

#[derive(Component)]
pub(super) struct BeaconCore {
    source: Entity,
    state: BeaconVisualState,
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

/// Convert a world position into the replicated parent entity's local space. The parent is
/// normally identity (like loot), but this keeps the visual correct if a future net lane
/// decides to drive objective entity transforms directly.
fn local_translation(parent: &Transform, world: Vec3) -> Vec3 {
    parent.compute_affine().inverse().transform_point3(world)
}

fn local_translation_opt(parent: Option<&Transform>, world: Vec3) -> Vec3 {
    let parent = parent.copied().unwrap_or_default();
    local_translation(&parent, world)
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

pub fn on_core_added(add: On<Add<RelayCore>>, mut commands: Commands, cores: Query<(&RelayCore, Option<&Transform>)>, kit: Res<RenderKit>) {
    let e = add.event().entity;
    let Ok((core, parent_transform)) = cores.get(e) else { return };
    commands.entity(e).insert_if_new((Transform::default(), Visibility::Inherited));

    let state = core.state;
    let state_index = core_state_index(state);
    let phase = (e.index_u32() as f32 * 1.618).fract() * std::f32::consts::TAU;
    let object_local = local_translation_opt(parent_transform, core.pos);

    // Moving objective: additive ground halo, an angular crystal battery, and a dark
    // mechanical collar/fins. The root follows replicated `pos` in `update_core_roots`.
    let root = commands
        .spawn((
            Name::new("RelayCoreVisual"),
            RelayCoreRoot { source: e, smoothed: core.pos },
            Transform::from_translation(object_local),
            Visibility::Inherited,
            ChildOf(e),
        ))
        .id();
    commands.spawn((
        Name::new("RelayCoreGlow"),
        RelayCoreGlow { source: e, phase, state },
        Mesh3d(kit.glow_quad.clone()),
        MeshMaterial3d(kit.relay_glow[state_index].clone()),
        Transform::from_xyz(0.0, 0.035, 0.0).with_scale(Vec3::splat(1.25)),
        NotShadowCaster,
        NotShadowReceiver,
        ChildOf(root),
    ));
    let spin = commands
        .spawn((
            Name::new("RelayCoreSpin"),
            RelayCoreSpin { source: e, phase, height: core_hover_height(state) },
            Transform::from_xyz(0.0, core_hover_height(state), 0.0),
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
        let yaw = k as f32 * std::f32::consts::TAU / 3.0;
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
    let yaw = core.id as f32 * std::f32::consts::FRAC_PI_2 + 0.35;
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
            ChildOf(vault),
        ));
    }
    // Three inward-leaning socket braces with cyan tips: an empty tripod socket remains
    // readable after the crystal has been extracted.
    for k in 0..3 {
        let yaw = k as f32 * std::f32::consts::TAU / 3.0;
        let dir = Vec3::new(yaw.cos(), 0.0, yaw.sin());
        let bottom = dir * 1.34 + Vec3::Y * 0.10;
        let top = dir * 0.78 + Vec3::Y * 0.82;
        spawn_rod(commands, kit, vault, bottom, top, 0.12);
        commands.spawn((
            Mesh3d(kit.sphere.clone()),
            MeshMaterial3d(kit.vault_ring.clone()),
            Transform::from_translation(top).with_scale(Vec3::splat(0.14)),
            NotShadowCaster,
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

    let phase = (e.index_u32() as f32 * 1.618).fract() * std::f32::consts::TAU;
    let local = local_translation_opt(parent_transform, port.pos);
    let yaw = port.id as f32 * std::f32::consts::FRAC_PI_2 + 0.2;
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
            ChildOf(root),
        ));
    }

    // Tri-pod beacon mast: three dark legs lean into a small hovering amber crystal,
    // with a faint column that makes the deposit point readable across the plaza.
    for k in 0..3 {
        let yaw = k as f32 * std::f32::consts::TAU / 3.0;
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
        BeaconCore { source: e, state },
        Mesh3d(kit.crystal.clone()),
        MeshMaterial3d(kit.beacon_crystal[state_index].clone()),
        Transform::from_xyz(0.0, 0.82, 0.0).with_scale(Vec3::splat(0.72)),
        ChildOf(root),
    ));
    commands.spawn((
        Name::new("FinalBeaconColumn"),
        BeaconColumn { source: e, state },
        Mesh3d(kit.beam_tube.clone()),
        MeshMaterial3d(kit.beacon_column[state_index].clone()),
        Transform::from_xyz(0.0, BEACON_COLUMN_BASE_Y, 0.0).with_scale(Vec3::new(1.8, 20.0, 1.8)),
        NotShadowCaster,
        NotShadowReceiver,
        ChildOf(root),
    ));
    // Thin rings mark the 8 m control boundary and the beacon center without filling either in.
    for base_scale in [BEACON_CONTROL_RADIUS, 2.2] {
        commands.spawn((
            Name::new("FinalBeaconRing"),
            BeaconRing { source: e, state, base_scale },
            Mesh3d(kit.thin_annulus.clone()),
            MeshMaterial3d(kit.beacon_ring[state_index].clone()),
            Transform::from_xyz(0.0, 0.045, 0.0).with_scale(Vec3::splat(base_scale)),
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

/// Follow replicated core positions every frame. The server keeps `pos` synchronized while
/// carried (including its attachment height), so no client-side mutation or carrier lookup is needed.
pub fn update_core_roots(
    time: Res<Time>,
    cores: Query<(&RelayCore, &Transform)>,
    mut roots: Query<(&mut RelayCoreRoot, &mut Transform), Without<RelayCore>>,
) {
    let dt = time.delta_secs();
    let follow = 1.0 - (-18.0 * dt).exp();
    for (mut root, mut transform) in &mut roots {
        let Ok((core, parent)) = cores.get(root.source) else { continue };
        // Objective handoffs/teleports should snap, while normal 30 Hz replication is smoothed.
        if root.smoothed.distance_squared(core.pos) > 64.0 {
            root.smoothed = core.pos;
        } else {
            root.smoothed = root.smoothed.lerp(core.pos, follow);
        }
        transform.translation = local_translation(parent, root.smoothed);
    }
}

/// Vault home positions are static in practice, but mirrors `home_pos` exactly if replication
/// corrects or changes it after entity creation.
pub fn update_vault_roots(cores: Query<(&RelayCore, &Transform)>, mut vaults: Query<(&RelayVaultRoot, &mut Transform), Without<RelayCore>>) {
    for (vault, mut transform) in &mut vaults {
        let Ok((core, parent)) = cores.get(vault.source) else { continue };
        let local = local_translation(parent, core.home_pos);
        if transform.translation.distance_squared(local) > 0.000001 {
            transform.translation = local;
        }
    }
}

/// Deposit ports are static, but use the same replicated-entity child pattern as loot/cores.
pub fn update_port_roots(ports: Query<(&RelayPort, &Transform)>, mut roots: Query<(&RelayPortRoot, &mut Transform), Without<RelayPort>>) {
    for (root, mut transform) in &mut roots {
        let Ok((port, parent)) = ports.get(root.source) else { continue };
        let local = local_translation(parent, port.pos);
        if transform.translation.distance_squared(local) > 0.000001 {
            transform.translation = local;
        }
    }
}

/// Animate hover/spin/state pulses and swap only visual-child materials on state transitions.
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
    let t = time.elapsed_secs();
    let dt = time.delta_secs();
    for (mut spin, mut transform) in &mut parts.p0() {
        let Ok(core) = cores.get(spin.source) else { continue };
        let state = core.state;
        let height = core_hover_height(state);
        let (speed, bob, tilt) = match state {
            RelayCoreState::Vault => (0.90, 0.080, 0.11),
            RelayCoreState::Carried => (1.85, 0.045, 0.05),
            RelayCoreState::Dropped => (1.25, 0.100, 0.17),
            RelayCoreState::Deposited => (0.32, 0.015, 0.02),
        };
        spin.height += (height - spin.height) * (1.0 - (-10.0 * dt).exp());
        transform.translation.y = spin.height + (t * 2.0 + spin.phase).sin() * bob;
        transform.rotation = Quat::from_rotation_y(t * speed + spin.phase) * Quat::from_rotation_z(tilt);
        let scale = if state == RelayCoreState::Dropped { 1.0 + 0.055 * (t * 6.0 + spin.phase).sin() } else { 1.0 };
        transform.scale = Vec3::splat(scale);
    }

    for (mut glow, mut transform, mut material) in &mut parts.p1() {
        let Ok(core) = cores.get(glow.source) else { continue };
        let state = core.state;
        if glow.state != state {
            glow.state = state;
            material.0 = kit.relay_glow[core_state_index(state)].clone();
        }
        let (base, pulse) = match state {
            RelayCoreState::Vault => (1.25, 0.035),
            RelayCoreState::Carried => (1.05, 0.045),
            RelayCoreState::Dropped => (1.35, 0.22),
            RelayCoreState::Deposited => (0.85, 0.015),
        };
        transform.scale = Vec3::splat(base * (1.0 + pulse * (t * 5.2 + glow.phase).sin()));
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

/// Small amount of life in the port crystals; pads/masts themselves stay static.
pub fn animate_port_lights(time: Res<Time>, mut lights: Query<(&RelayPortSpin, &mut Transform)>) {
    let t = time.elapsed_secs();
    for (light, mut transform) in &mut lights {
        transform.translation.y = light.base_y + (t * 1.7 + light.phase).sin() * 0.07;
        transform.rotation = Quat::from_rotation_y(t * 0.9 + light.phase);
    }
}

/// Keep the singleton final beacon aligned with replication and distinguish inactive,
/// active, and claimed states through prebuilt shared materials and restrained motion.
#[allow(clippy::type_complexity)]
pub fn update_beacon_visuals(
    time: Res<Time>,
    infos: Query<(&EsportsInfo, &Transform)>,
    kit: Res<RenderKit>,
    mut roots: Query<(&BeaconRoot, &mut Transform), (Without<EsportsInfo>, Without<BeaconColumn>, Without<BeaconRing>)>,
    mut parts: ParamSet<(
        Query<(&mut BeaconColumn, &mut Transform, &mut MeshMaterial3d<StandardMaterial>), Without<EsportsInfo>>,
        Query<(&mut BeaconRing, &mut Transform, &mut MeshMaterial3d<StandardMaterial>), Without<EsportsInfo>>,
        Query<(&mut BeaconCore, &mut MeshMaterial3d<StandardMaterial>), Without<EsportsInfo>>,
    )>,
) {
    for (root, mut transform) in &mut roots {
        let Ok((info, parent)) = infos.get(root.source) else { continue };
        let local = local_translation(parent, info.beacon_pos);
        if transform.translation.distance_squared(local) > 0.000001 {
            transform.translation = local;
        }
    }

    let t = time.elapsed_secs();
    for (mut column, mut transform, mut material) in &mut parts.p0() {
        let Ok((info, _)) = infos.get(column.source) else { continue };
        let state = beacon_state(info);
        if column.state != state {
            column.state = state;
            material.0 = kit.beacon_column[beacon_state_index(state)].clone();
        }
        let charge = if state == BeaconVisualState::Active {
            (info.beacon_progress / BEACON_CONTROL_TARGET).clamp(0.0, 1.0)
        } else if state == BeaconVisualState::Claimed {
            1.0
        } else {
            0.0
        };
        let (radius, height, pulse) = match state {
            BeaconVisualState::Inactive => (1.20, 16.0, 0.015),
            BeaconVisualState::Active => (1.55, 30.0, 0.075),
            BeaconVisualState::Claimed => (1.30, 24.0, 0.020),
        };
        let wave = 1.0 + pulse * (t * 2.4).sin();
        let height = height * (0.68 + 0.32 * charge);
        transform.scale = Vec3::new(radius * wave, height, radius * wave);
    }

    for (mut ring, mut transform, mut material) in &mut parts.p1() {
        let Ok((info, _)) = infos.get(ring.source) else { continue };
        let state = beacon_state(info);
        if ring.state != state {
            ring.state = state;
            material.0 = kit.beacon_ring[beacon_state_index(state)].clone();
        }
        // Pulse in absolute meters so the 8 m gameplay boundary stays effectively stationary.
        let pulse = match state {
            BeaconVisualState::Inactive => 0.025,
            BeaconVisualState::Active => 0.120,
            BeaconVisualState::Claimed => 0.045,
        };
        let scale = ring.base_scale + pulse * (t * 2.4).sin();
        transform.scale = Vec3::new(scale, 1.0, scale);
    }

    for (mut core, mut material) in &mut parts.p2() {
        let Ok((info, _)) = infos.get(core.source) else { continue };
        let state = beacon_state(info);
        if core.state != state {
            core.state = state;
            material.0 = kit.beacon_crystal[beacon_state_index(state)].clone();
        }
    }
}
