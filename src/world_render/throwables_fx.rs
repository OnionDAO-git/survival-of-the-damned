//! Live 3D visuals for throwables: flying spinning grenades with landing telegraphs,
//! flickering multi-tongue directional Molotov fire-wall flames, blast shockwave domes,
//! and blinding Flashbang glare spheres.
//!
//! All meshes, procedural textures, and fade-step materials are pooled once at `Startup`
//! in [`ThrowablesFxAssets`] for zero per-frame or per-detonation allocations.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::image::{ImageFilterMode, ImageSampler};
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use sotd_shared::consts::GRAVITY;
use sotd_shared::throwables::{ActiveGrenade, FirePatch, GrenadeDetonated, ThrowableKind};

use super::geo::Geo;
use super::kit::make_image;
use super::palette::{hash_u32, srgb};

/// Number of pre-allocated fade-out material steps per detonation visual layer.
const FADE_STEPS: usize = 16;

/// Number of animated additive flame tongues per [`FirePatch`].
const FLAME_TONGUES_PER_PATCH: usize = 7;

/// Plugin wiring throwable FX asset initialization, entity sync, detonation observer,
/// and per-frame animations.
#[allow(dead_code)]
pub struct ThrowablesFxPlugin;

impl Plugin for ThrowablesFxPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, init_throwables_fx)
            .add_systems(
                Update,
                (
                    sync_grenades,
                    sync_fire_patches,
                    animate_throwable_fx.after(sync_grenades).after(sync_fire_patches),
                ),
            )
            .add_observer(on_grenade_detonated);
    }
}

/// Pooled meshes and materials created once at `Startup` and shared across all throwable FX.
#[derive(Resource)]
pub struct ThrowablesFxAssets {
    // Grenade body meshes
    pub frag_body: Handle<Mesh>,
    pub flash_body: Handle<Mesh>,
    pub molotov_bottle: Handle<Mesh>,

    // Shared FX geometry
    pub sphere: Handle<Mesh>,
    pub shockwave_dome: Handle<Mesh>,
    pub flame_tongue: Handle<Mesh>,
    pub ring_thin: Handle<Mesh>,
    pub ring_bold: Handle<Mesh>,
    pub glow_quad: Handle<Mesh>,
    pub dir_bar: Handle<Mesh>,

    // Grenade body & accent materials
    pub frag_shell: Handle<StandardMaterial>,
    pub frag_beacon: Handle<StandardMaterial>,
    pub flash_shell: Handle<StandardMaterial>,
    pub flash_beacon: Handle<StandardMaterial>,
    pub molotov_glass: Handle<StandardMaterial>,
    pub molotov_wick: Handle<StandardMaterial>,

    // Subtle ground landing telegraphs indexed by `kind_index(ThrowableKind)`
    pub telegraph_ring: [Handle<StandardMaterial>; 3],
    pub telegraph_fill: [Handle<StandardMaterial>; 3],

    // FirePatch pooled materials
    pub fire_flame_core: Handle<StandardMaterial>,
    pub fire_flame_hot: Handle<StandardMaterial>,
    pub fire_flame_deep: Handle<StandardMaterial>,
    pub fire_ember_disc: Handle<StandardMaterial>,
    pub fire_ember_ring: Handle<StandardMaterial>,

    // Pooled fade-step material ramps for zero-allocation detonation fade-outs
    pub frag_dome_steps: [Handle<StandardMaterial>; FADE_STEPS],
    pub frag_ring_steps: [Handle<StandardMaterial>; FADE_STEPS],
    pub frag_flash_steps: [Handle<StandardMaterial>; FADE_STEPS],
    pub frag_disc_steps: [Handle<StandardMaterial>; FADE_STEPS],
    pub flash_dome_steps: [Handle<StandardMaterial>; FADE_STEPS],
    pub flash_ring_steps: [Handle<StandardMaterial>; FADE_STEPS],
    pub flash_glare_steps: [Handle<StandardMaterial>; FADE_STEPS],
    pub molotov_dome_steps: [Handle<StandardMaterial>; FADE_STEPS],
    pub molotov_ring_steps: [Handle<StandardMaterial>; FADE_STEPS],
    pub molotov_flash_steps: [Handle<StandardMaterial>; FADE_STEPS],
}

impl FromWorld for ThrowablesFxAssets {
    fn from_world(world: &mut World) -> Self {
        let radial = world.resource_mut::<Assets<Image>>().add(radial_glow_texture());
        let ember = world.resource_mut::<Assets<Image>>().add(ember_bed_texture());
        let meshes = build_meshes(&mut world.resource_mut::<Assets<Mesh>>());
        let mut mats = world.resource_mut::<Assets<StandardMaterial>>();
        build_assets(meshes, &mut mats, radial, ember)
    }
}

/// Initializes [`ThrowablesFxAssets`] once at `Startup` (no-op if already present).
pub fn init_throwables_fx(
    mut commands: Commands,
    existing: Option<Res<ThrowablesFxAssets>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    if existing.is_some() {
        return;
    }
    let radial = images.add(radial_glow_texture());
    let ember = images.add(ember_bed_texture());
    let built_meshes = build_meshes(&mut meshes);
    let assets = build_assets(built_meshes, &mut materials, radial, ember);
    commands.insert_resource(assets);
}

struct BuiltMeshes {
    frag_body: Handle<Mesh>,
    flash_body: Handle<Mesh>,
    molotov_bottle: Handle<Mesh>,
    sphere: Handle<Mesh>,
    shockwave_dome: Handle<Mesh>,
    flame_tongue: Handle<Mesh>,
    ring_thin: Handle<Mesh>,
    ring_bold: Handle<Mesh>,
    glow_quad: Handle<Mesh>,
    dir_bar: Handle<Mesh>,
}

fn build_meshes(meshes: &mut Assets<Mesh>) -> BuiltMeshes {
    BuiltMeshes {
        frag_body: meshes.add(frag_body_mesh()),
        flash_body: meshes.add(flash_body_mesh()),
        molotov_bottle: meshes.add(molotov_bottle_mesh()),
        sphere: meshes.add(Sphere::new(1.0).mesh().uv(20, 14)),
        shockwave_dome: meshes.add(shockwave_dome_mesh(24, 10)),
        flame_tongue: meshes.add(flame_tongue_mesh()),
        ring_thin: meshes.add(annulus_mesh(48, 0.88)),
        ring_bold: meshes.add(annulus_mesh(40, 0.74)),
        glow_quad: meshes.add(Plane3d::new(Vec3::Y, Vec2::ONE).mesh()),
        dir_bar: meshes.add(Cuboid::new(1.0, 0.02, 0.16)),
    }
}

fn build_assets(
    m: BuiltMeshes,
    mats: &mut Assets<StandardMaterial>,
    radial: Handle<Image>,
    ember: Handle<Image>,
) -> ThrowablesFxAssets {
    let frag_shell = mats.add(StandardMaterial {
        base_color: Color::srgb(0.28, 0.37, 0.19),
        emissive: LinearRgba::rgb(0.10, 0.14, 0.04),
        metallic: 0.32,
        perceptual_roughness: 0.52,
        ..default()
    });
    let frag_beacon = mats.add(StandardMaterial {
        base_color: Color::linear_rgb(6.0, 3.0, 0.35),
        unlit: true,
        fog_enabled: false,
        ..default()
    });

    let flash_shell = mats.add(StandardMaterial {
        base_color: Color::srgb(0.58, 0.66, 0.74),
        emissive: LinearRgba::rgb(0.08, 0.16, 0.22),
        metallic: 0.75,
        perceptual_roughness: 0.30,
        ..default()
    });
    let flash_beacon = mats.add(StandardMaterial {
        base_color: Color::linear_rgb(0.45, 5.2, 7.5),
        unlit: true,
        fog_enabled: false,
        ..default()
    });

    let molotov_glass = mats.add(StandardMaterial {
        base_color: Color::srgb(0.95, 0.40, 0.08),
        emissive: LinearRgba::rgb(2.4, 0.78, 0.08),
        metallic: 0.08,
        perceptual_roughness: 0.16,
        ..default()
    });
    let molotov_wick = mats.add(StandardMaterial {
        base_color: Color::linear_rgba(4.8, 2.2, 0.38, 0.96),
        unlit: true,
        alpha_mode: AlphaMode::Add,
        double_sided: true,
        cull_mode: None,
        fog_enabled: false,
        ..default()
    });

    let telegraph_colors = [
        srgb(1.00, 0.56, 0.14), // Frag: warm amber
        srgb(0.28, 0.88, 1.00), // Flashbang: crisp cyan
        srgb(1.00, 0.38, 0.08), // Molotov: fiery orange
    ];
    let telegraph_ring = telegraph_colors.map(|c| {
        mats.add(StandardMaterial {
            base_color: Color::linear_rgba(c.x * 1.45, c.y * 1.45, c.z * 1.45, 0.54),
            unlit: true,
            alpha_mode: AlphaMode::Add,
            double_sided: true,
            cull_mode: None,
            fog_enabled: false,
            ..default()
        })
    });
    let telegraph_fill = telegraph_colors.map(|c| {
        mats.add(StandardMaterial {
            base_color: Color::linear_rgba(c.x * 0.55, c.y * 0.55, c.z * 0.55, 0.24),
            base_color_texture: Some(radial.clone()),
            unlit: true,
            alpha_mode: AlphaMode::Add,
            double_sided: true,
            cull_mode: None,
            fog_enabled: false,
            ..default()
        })
    });

    let fire_flame_core = mats.add(StandardMaterial {
        base_color: Color::linear_rgba(4.6, 3.0, 0.85, 0.92),
        unlit: true,
        alpha_mode: AlphaMode::Add,
        double_sided: true,
        cull_mode: None,
        fog_enabled: false,
        ..default()
    });
    let fire_flame_hot = mats.add(StandardMaterial {
        base_color: Color::linear_rgba(3.4, 1.55, 0.28, 0.90),
        unlit: true,
        alpha_mode: AlphaMode::Add,
        double_sided: true,
        cull_mode: None,
        fog_enabled: false,
        ..default()
    });
    let fire_flame_deep = mats.add(StandardMaterial {
        base_color: Color::linear_rgba(2.5, 0.58, 0.08, 0.82),
        unlit: true,
        alpha_mode: AlphaMode::Add,
        double_sided: true,
        cull_mode: None,
        fog_enabled: false,
        ..default()
    });
    let fire_ember_disc = mats.add(StandardMaterial {
        base_color: Color::linear_rgba(2.6, 0.78, 0.12, 0.92),
        base_color_texture: Some(ember),
        unlit: true,
        alpha_mode: AlphaMode::Add,
        double_sided: true,
        cull_mode: None,
        fog_enabled: false,
        ..default()
    });
    let fire_ember_ring = mats.add(StandardMaterial {
        base_color: Color::linear_rgba(1.5, 0.40, 0.06, 0.42),
        unlit: true,
        alpha_mode: AlphaMode::Add,
        double_sided: true,
        cull_mode: None,
        fog_enabled: false,
        ..default()
    });

    let frag_dome_steps = make_fade_ramp(mats, Vec3::new(3.2, 1.25, 0.24), 0.72, None);
    let frag_ring_steps = make_fade_ramp(mats, Vec3::new(4.8, 2.2, 0.45), 0.88, None);
    let frag_flash_steps = make_fade_ramp(mats, Vec3::new(11.5, 6.4, 2.0), 0.95, None);
    let frag_disc_steps = make_fade_ramp(mats, Vec3::new(5.5, 2.4, 0.48), 0.82, Some(radial));

    let flash_dome_steps = make_fade_ramp(mats, Vec3::new(2.2, 4.4, 6.0), 0.76, None);
    let flash_ring_steps = make_fade_ramp(mats, Vec3::new(4.5, 7.5, 9.5), 0.92, None);
    let flash_glare_steps = make_fade_ramp(mats, Vec3::new(18.0, 19.5, 22.0), 0.98, None);

    let molotov_dome_steps = make_fade_ramp(mats, Vec3::new(3.6, 1.05, 0.14), 0.68, None);
    let molotov_ring_steps = make_fade_ramp(mats, Vec3::new(4.5, 1.55, 0.20), 0.85, None);
    let molotov_flash_steps = make_fade_ramp(mats, Vec3::new(8.5, 3.4, 0.55), 0.94, None);

    ThrowablesFxAssets {
        frag_body: m.frag_body,
        flash_body: m.flash_body,
        molotov_bottle: m.molotov_bottle,
        sphere: m.sphere,
        shockwave_dome: m.shockwave_dome,
        flame_tongue: m.flame_tongue,
        ring_thin: m.ring_thin,
        ring_bold: m.ring_bold,
        glow_quad: m.glow_quad,
        dir_bar: m.dir_bar,
        frag_shell,
        frag_beacon,
        flash_shell,
        flash_beacon,
        molotov_glass,
        molotov_wick,
        telegraph_ring,
        telegraph_fill,
        fire_flame_core,
        fire_flame_hot,
        fire_flame_deep,
        fire_ember_disc,
        fire_ember_ring,
        frag_dome_steps,
        frag_ring_steps,
        frag_flash_steps,
        frag_disc_steps,
        flash_dome_steps,
        flash_ring_steps,
        flash_glare_steps,
        molotov_dome_steps,
        molotov_ring_steps,
        molotov_flash_steps,
    }
}

fn make_fade_ramp(
    mats: &mut Assets<StandardMaterial>,
    peak_rgb: Vec3,
    peak_alpha: f32,
    texture: Option<Handle<Image>>,
) -> [Handle<StandardMaterial>; FADE_STEPS] {
    std::array::from_fn(|i| {
        let remain = 1.0 - (i as f32 / (FADE_STEPS - 1) as f32);
        let k = if remain <= 0.0 { 0.0 } else { remain.powf(0.65) };
        mats.add(StandardMaterial {
            base_color: Color::linear_rgba(
                peak_rgb.x * k,
                peak_rgb.y * k,
                peak_rgb.z * k,
                peak_alpha * k,
            ),
            base_color_texture: texture.clone(),
            unlit: true,
            alpha_mode: AlphaMode::Add,
            double_sided: true,
            cull_mode: None,
            fog_enabled: false,
            ..default()
        })
    })
}

fn kind_index(kind: ThrowableKind) -> usize {
    match kind {
        ThrowableKind::Frag => 0,
        ThrowableKind::Flashbang => 1,
        ThrowableKind::Molotov => 2,
    }
}

fn telegraph_base_radius(kind: ThrowableKind) -> f32 {
    match kind {
        ThrowableKind::Frag => 1.55,
        ThrowableKind::Flashbang => 1.35,
        ThrowableKind::Molotov => 1.65,
    }
}

fn local_translation(parent: &Transform, world: Vec3) -> Vec3 {
    parent.compute_affine().inverse().transform_point3(world)
}

/// Projects the ballistic ground landing XZ coordinate along `(pos, vel)` under [`GRAVITY`],
/// clamped by the grenade's remaining `fuse`.
fn project_landing_xz(pos: Vec3, vel: Vec3, fuse: f32) -> Vec2 {
    let y = pos.y.max(0.0);
    if y <= 0.12 && vel.y.abs() < 0.5 {
        return Vec2::new(pos.x, pos.z);
    }
    let disc = (vel.y * vel.y + 2.0 * GRAVITY * y).max(0.0);
    let t_ground = ((vel.y + disc.sqrt()) / GRAVITY).max(0.0);
    let t = t_ground.min(fuse.max(0.0)).min(2.0);
    Vec2::new(pos.x + vel.x * t, pos.z + vel.z * t)
}

fn landing_telegraph_y(pos: Vec3, vel: Vec3) -> f32 {
    if pos.y > 0.35 && vel.y.abs() < 0.25 {
        (pos.y - 0.10).max(0.04)
    } else {
        0.04
    }
}

// ---------- Live Grenade Visuals ----------

/// Client-only animation state attached to a replicated [`ActiveGrenade`] entity.
#[derive(Component)]
pub struct GrenadeVisual {
    kind: ThrowableKind,
    parent_tf: Transform,
    net_pos: Vec3,
    net_vel: Vec3,
    smooth_pos: Vec3,
    landing_xz: Vec2,
    throw_dir: Vec2,
    target_fuse: f32,
    display_fuse: f32,
    initial_fuse: f32,
    spin_pitch: f32,
    spin_roll: f32,
    phase: f32,
}

#[derive(Clone, Copy)]
enum GrenadePartKind {
    Body,
    Beacon,
    Wick,
    Telegraph,
    TelegraphInner,
}

#[derive(Component)]
pub struct GrenadePart {
    source: Entity,
    kind: GrenadePartKind,
}

/// Ensures every replicated [`ActiveGrenade`] has its spinning mesh + landing telegraph children,
/// and syncs latest authoritative kinematic fields.
pub fn sync_grenades(
    mut commands: Commands,
    assets: Option<Res<ThrowablesFxAssets>>,
    mut grenades: Query<(Entity, &ActiveGrenade, Option<&Transform>, Option<&mut GrenadeVisual>)>,
) {
    let Some(assets) = assets else { return };

    for (entity, grenade, parent_tf, visual) in &mut grenades {
        let parent = parent_tf.copied().unwrap_or_default();
        if let Some(mut visual) = visual {
            visual.kind = grenade.kind;
            visual.parent_tf = parent;
            visual.net_pos = grenade.pos;
            visual.net_vel = grenade.vel;
            visual.throw_dir = grenade.throw_dir;
            visual.target_fuse = grenade.fuse.max(0.0);
            continue;
        }

        commands
            .entity(entity)
            .insert_if_new((Transform::default(), Visibility::Inherited));

        let fuse = grenade.fuse.max(0.0);
        let landing_xz = project_landing_xz(grenade.pos, grenade.vel, fuse);
        let initial_fuse = fuse.max(grenade.kind.stats().fuse).max(0.25);
        let phase = (entity.index_u32() as f32 * 1.618_034).fract() * TAU;

        commands.entity(entity).insert(GrenadeVisual {
            kind: grenade.kind,
            parent_tf: parent,
            net_pos: grenade.pos,
            net_vel: grenade.vel,
            smooth_pos: grenade.pos,
            landing_xz,
            throw_dir: grenade.throw_dir,
            target_fuse: fuse,
            display_fuse: fuse,
            initial_fuse,
            spin_pitch: 0.0,
            spin_roll: 0.0,
            phase,
        });

        let body_local = local_translation(&parent, grenade.pos);
        let body = commands
            .spawn((
                Name::new("GrenadeBody"),
                GrenadePart { source: entity, kind: GrenadePartKind::Body },
                Transform::from_translation(body_local),
                Visibility::Inherited,
                ChildOf(entity),
            ))
            .id();

        match grenade.kind {
            ThrowableKind::Frag => {
                commands.spawn((
                    Mesh3d(assets.frag_body.clone()),
                    MeshMaterial3d(assets.frag_shell.clone()),
                    Transform::default(),
                    NotShadowCaster,
                    ChildOf(body),
                ));
                commands.spawn((
                    GrenadePart { source: entity, kind: GrenadePartKind::Beacon },
                    Mesh3d(assets.sphere.clone()),
                    MeshMaterial3d(assets.frag_beacon.clone()),
                    Transform::from_xyz(0.0, 0.185, 0.0).with_scale(Vec3::splat(0.06)),
                    NotShadowCaster,
                    NotShadowReceiver,
                    ChildOf(body),
                ));
            }
            ThrowableKind::Flashbang => {
                commands.spawn((
                    Mesh3d(assets.flash_body.clone()),
                    MeshMaterial3d(assets.flash_shell.clone()),
                    Transform::default(),
                    NotShadowCaster,
                    ChildOf(body),
                ));
                // Glowing cyan ring band around canister center + top strobe bead.
                commands.spawn((
                    Mesh3d(assets.ring_bold.clone()),
                    MeshMaterial3d(assets.flash_beacon.clone()),
                    Transform::from_xyz(0.0, 0.02, 0.0).with_scale(Vec3::splat(0.112)),
                    NotShadowCaster,
                    NotShadowReceiver,
                    ChildOf(body),
                ));
                commands.spawn((
                    GrenadePart { source: entity, kind: GrenadePartKind::Beacon },
                    Mesh3d(assets.sphere.clone()),
                    MeshMaterial3d(assets.flash_beacon.clone()),
                    Transform::from_xyz(0.0, 0.215, 0.0).with_scale(Vec3::splat(0.062)),
                    NotShadowCaster,
                    NotShadowReceiver,
                    ChildOf(body),
                ));
            }
            ThrowableKind::Molotov => {
                commands.spawn((
                    Mesh3d(assets.molotov_bottle.clone()),
                    MeshMaterial3d(assets.molotov_glass.clone()),
                    Transform::default(),
                    NotShadowCaster,
                    ChildOf(body),
                ));
                // Additive flickering orange flame wick at the bottle mouth.
                commands.spawn((
                    GrenadePart { source: entity, kind: GrenadePartKind::Wick },
                    Mesh3d(assets.flame_tongue.clone()),
                    MeshMaterial3d(assets.molotov_wick.clone()),
                    Transform::from_xyz(0.0, 0.195, 0.0).with_scale(Vec3::new(0.24, 0.34, 0.24)),
                    NotShadowCaster,
                    NotShadowReceiver,
                    ChildOf(body),
                ));
            }
        }

        // Subtle ground landing telegraph ring + soft radial fill + converging fuse indicator.
        let k = kind_index(grenade.kind);
        let base_r = telegraph_base_radius(grenade.kind);
        let tele_world = Vec3::new(
            landing_xz.x,
            landing_telegraph_y(grenade.pos, grenade.vel),
            landing_xz.y,
        );
        let tele_local = local_translation(&parent, tele_world);
        let dir2 = grenade.throw_dir.normalize_or(Vec2::X);
        let yaw = (-dir2.y).atan2(dir2.x);

        let telegraph = commands
            .spawn((
                Name::new("GrenadeTelegraph"),
                GrenadePart { source: entity, kind: GrenadePartKind::Telegraph },
                Transform::from_translation(tele_local)
                    .with_rotation(Quat::from_rotation_y(yaw))
                    .with_scale(Vec3::new(base_r, 1.0, base_r)),
                Visibility::Inherited,
                ChildOf(entity),
            ))
            .id();

        commands.spawn((
            Mesh3d(assets.ring_thin.clone()),
            MeshMaterial3d(assets.telegraph_ring[k].clone()),
            Transform::default(),
            NotShadowCaster,
            NotShadowReceiver,
            ChildOf(telegraph),
        ));
        commands.spawn((
            Mesh3d(assets.glow_quad.clone()),
            MeshMaterial3d(assets.telegraph_fill[k].clone()),
            Transform::from_xyz(0.0, -0.004, 0.0),
            NotShadowCaster,
            NotShadowReceiver,
            ChildOf(telegraph),
        ));
        commands.spawn((
            GrenadePart { source: entity, kind: GrenadePartKind::TelegraphInner },
            Mesh3d(assets.ring_bold.clone()),
            MeshMaterial3d(assets.telegraph_ring[k].clone()),
            Transform::from_xyz(0.0, 0.008, 0.0).with_scale(Vec3::new(0.85, 1.0, 0.85)),
            NotShadowCaster,
            NotShadowReceiver,
            ChildOf(telegraph),
        ));

        // Subtle directional fire-wall axis indicator for Molotov landings.
        if grenade.kind == ThrowableKind::Molotov {
            commands.spawn((
                Mesh3d(assets.dir_bar.clone()),
                MeshMaterial3d(assets.telegraph_ring[k].clone()),
                Transform::from_xyz(0.0, 0.006, 0.0).with_scale(Vec3::new(2.2, 1.0, 1.0)),
                NotShadowCaster,
                NotShadowReceiver,
                ChildOf(telegraph),
            ));
        }
    }
}

// ---------- FirePatch Multi-Tongue Flames + Ember Glow Disc ----------

/// Client-only animation state attached to a replicated [`FirePatch`] entity.
#[derive(Component)]
pub struct FirePatchVisual {
    parent_tf: Transform,
    pos: Vec3,
    radius: f32,
    target_remaining: f32,
    display_remaining: f32,
    initial_remaining: f32,
    age: f32,
}

#[derive(Clone, Copy)]
struct FlameTongueData {
    offset_norm: Vec2,
    base_height: f32,
    base_width: f32,
    base_yaw: f32,
    phase: f32,
    flicker_speed: f32,
}

#[derive(Clone, Copy)]
enum FirePartKind {
    Root,
    EmberDisc { phase: f32 },
    EmberRing { phase: f32 },
    Flame(FlameTongueData),
}

#[derive(Component)]
pub struct FirePart {
    source: Entity,
    kind: FirePartKind,
}

/// Ensures every replicated [`FirePatch`] spawns its animated multi-tongue flame cluster
/// and glowing ember ground disc, and tracks updated radius/remaining duration.
pub fn sync_fire_patches(
    mut commands: Commands,
    assets: Option<Res<ThrowablesFxAssets>>,
    mut patches: Query<(Entity, &FirePatch, Option<&Transform>, Option<&mut FirePatchVisual>)>,
) {
    let Some(assets) = assets else { return };

    for (entity, patch, parent_tf, visual) in &mut patches {
        let parent = parent_tf.copied().unwrap_or_default();
        let remaining = patch.remaining.max(0.0);
        if let Some(mut visual) = visual {
            visual.parent_tf = parent;
            visual.pos = patch.pos;
            visual.radius = patch.radius.max(0.25);
            visual.target_remaining = remaining;
            if remaining <= 0.0 {
                visual.display_remaining = 0.0;
            }
            continue;
        }

        commands
            .entity(entity)
            .insert_if_new((Transform::default(), Visibility::Inherited));

        let radius = patch.radius.max(0.25);
        let initial_remaining = remaining.max(1.5);
        let seed = hash_u32(
            entity.index_u32().wrapping_mul(0x9E37_79B1)
                ^ ((patch.pos.x * 13.0) as i32 as u32).wrapping_mul(7919)
                ^ ((patch.pos.z * 17.0) as i32 as u32).wrapping_mul(104_729),
        );
        let base_phase = (seed & 0xFFFF) as f32 / 65535.0 * TAU;

        commands.entity(entity).insert(FirePatchVisual {
            parent_tf: parent,
            pos: patch.pos,
            radius,
            target_remaining: remaining,
            display_remaining: remaining,
            initial_remaining,
            age: 0.0,
        });

        let root_world = Vec3::new(patch.pos.x, patch.pos.y.max(0.0), patch.pos.z);
        let root_local = local_translation(&parent, root_world);
        let root = commands
            .spawn((
                Name::new("FirePatchVisual"),
                FirePart { source: entity, kind: FirePartKind::Root },
                Transform::from_translation(root_local),
                Visibility::Inherited,
                ChildOf(entity),
            ))
            .id();

        // Glowing mottled ember bed disc on the ground.
        commands.spawn((
            Name::new("FireEmberDisc"),
            FirePart { source: entity, kind: FirePartKind::EmberDisc { phase: base_phase } },
            Mesh3d(assets.glow_quad.clone()),
            MeshMaterial3d(assets.fire_ember_disc.clone()),
            Transform::from_xyz(0.0, 0.035, 0.0).with_scale(Vec3::new(radius * 0.4, 1.0, radius * 0.4)),
            NotShadowCaster,
            NotShadowReceiver,
            ChildOf(root),
        ));

        // Subtle smoldering orange rim ring.
        commands.spawn((
            Name::new("FireEmberRing"),
            FirePart { source: entity, kind: FirePartKind::EmberRing { phase: base_phase + 1.4 } },
            Mesh3d(assets.ring_thin.clone()),
            MeshMaterial3d(assets.fire_ember_ring.clone()),
            Transform::from_xyz(0.0, 0.044, 0.0).with_scale(Vec3::new(radius * 0.4, 1.0, radius * 0.4)),
            NotShadowCaster,
            NotShadowReceiver,
            ChildOf(root),
        ));

        // Multi-tongue additive flames: 1 incandescent core + 3 inner hot + 3 outer blazing tongues.
        let golden_angle = 2.399_963_2_f32;
        for i in 0..FLAME_TONGUES_PER_PATCH {
            let h = hash_u32(seed.wrapping_add((i as u32 + 1).wrapping_mul(0x85EB_CA77)));
            let r0 = (h & 0xFF) as f32 / 255.0;
            let r1 = ((h >> 8) & 0xFF) as f32 / 255.0;
            let r2 = ((h >> 16) & 0xFF) as f32 / 255.0;

            let (dist_norm, base_height, base_width, mat) = if i == 0 {
                (0.06 * r0, 1.12 + 0.18 * r1, 0.64 + 0.10 * r2, assets.fire_flame_core.clone())
            } else if i <= 3 {
                (0.34 + 0.14 * r0, 0.84 + 0.22 * r1, 0.52 + 0.10 * r2, assets.fire_flame_hot.clone())
            } else {
                (0.62 + 0.18 * r0, 0.56 + 0.20 * r1, 0.44 + 0.10 * r2, assets.fire_flame_deep.clone())
            };

            let angle = base_phase + i as f32 * golden_angle + (r0 - 0.5) * 0.45;
            let offset_norm = Vec2::new(angle.cos(), angle.sin()) * dist_norm;
            let data = FlameTongueData {
                offset_norm,
                base_height,
                base_width,
                base_yaw: angle + r1 * PI,
                phase: base_phase + r2 * TAU + i as f32 * 1.17,
                flicker_speed: 8.5 + r1 * 5.5,
            };

            commands.spawn((
                Name::new("FireFlameTongue"),
                FirePart { source: entity, kind: FirePartKind::Flame(data) },
                Mesh3d(assets.flame_tongue.clone()),
                MeshMaterial3d(mat),
                Transform::from_xyz(
                    offset_norm.x * radius,
                    0.02,
                    offset_norm.y * radius,
                )
                .with_rotation(Quat::from_rotation_y(data.base_yaw))
                .with_scale(Vec3::splat(0.35)),
                NotShadowCaster,
                NotShadowReceiver,
                ChildOf(root),
            ));
        }
    }
}

// ---------- Detonation Shockwaves, Flash Orbs & Flashbang Glare ----------

#[derive(Clone, Copy)]
enum DetonationEase {
    EaseOutCubic,
    EaseOutQuad,
    FlashPunch,
}

#[derive(Clone, Copy)]
enum FadePalette {
    FragDome,
    FragRing,
    FragFlash,
    FragDisc,
    FlashDome,
    FlashRing,
    FlashGlare,
    MolotovDome,
    MolotovRing,
    MolotovFlash,
}

impl FadePalette {
    fn material(self, assets: &ThrowablesFxAssets, step: usize) -> &Handle<StandardMaterial> {
        let idx = step.min(FADE_STEPS - 1);
        match self {
            Self::FragDome => &assets.frag_dome_steps[idx],
            Self::FragRing => &assets.frag_ring_steps[idx],
            Self::FragFlash => &assets.frag_flash_steps[idx],
            Self::FragDisc => &assets.frag_disc_steps[idx],
            Self::FlashDome => &assets.flash_dome_steps[idx],
            Self::FlashRing => &assets.flash_ring_steps[idx],
            Self::FlashGlare => &assets.flash_glare_steps[idx],
            Self::MolotovDome => &assets.molotov_dome_steps[idx],
            Self::MolotovRing => &assets.molotov_ring_steps[idx],
            Self::MolotovFlash => &assets.molotov_flash_steps[idx],
        }
    }
}

/// Short-lived detonation visual that expands, steps cleanly through pooled fade materials,
/// and despawns upon completion.
#[derive(Component)]
pub struct DetonationFx {
    age: f32,
    life: f32,
    start_scale: Vec3,
    end_scale: Vec3,
    ease: DetonationEase,
    palette: FadePalette,
    fade_power: f32,
    last_step: usize,
    spin_y: f32,
    drift_vel: Vec3,
}

/// Observer spawning blast shockwave domes, flash orbs, extra-huge Flashbang glare spheres,
/// and directional Molotov splash tongues upon [`GrenadeDetonated`].
pub fn on_grenade_detonated(
    detonated: On<GrenadeDetonated>,
    mut commands: Commands,
    assets: Option<Res<ThrowablesFxAssets>>,
) {
    let Some(assets) = assets else { return };
    let ev = detonated.event();
    let r = ev.radius.max(1.5);
    let base_y = ev.pos.y.max(0.0);
    let center = Vec3::new(ev.pos.x, base_y, ev.pos.z);
    let ring_pos = Vec3::new(ev.pos.x, base_y + 0.06, ev.pos.z);

    let mut spawn_fx = |name: &'static str,
                        mesh: Handle<Mesh>,
                        pos: Vec3,
                        rot: Quat,
                        start_scale: Vec3,
                        end_scale: Vec3,
                        life: f32,
                        ease: DetonationEase,
                        palette: FadePalette,
                        fade_power: f32,
                        spin_y: f32,
                        drift_vel: Vec3| {
        commands.spawn((
            Name::new(name),
            Mesh3d(mesh),
            MeshMaterial3d(palette.material(&assets, 0).clone()),
            Transform::from_translation(pos)
                .with_rotation(rot)
                .with_scale(start_scale),
            DetonationFx {
                age: 0.0,
                life,
                start_scale,
                end_scale,
                ease,
                palette,
                fade_power,
                last_step: 0,
                spin_y,
                drift_vel,
            },
            NotShadowCaster,
            NotShadowReceiver,
        ));
    };

    match ev.kind {
        ThrowableKind::Frag => {
            // Translucent expanding shockwave dome.
            spawn_fx(
                "FragShockwaveDome",
                assets.shockwave_dome.clone(),
                center + Vec3::Y * 0.02,
                Quat::IDENTITY,
                Vec3::splat(r * 0.14),
                Vec3::new(r * 1.08, r * 0.72, r * 1.08),
                0.50,
                DetonationEase::EaseOutCubic,
                FadePalette::FragDome,
                1.15,
                0.65,
                Vec3::ZERO,
            );
            // Expanding ground pressure ring.
            spawn_fx(
                "FragShockwaveRing",
                assets.ring_thin.clone(),
                ring_pos,
                Quat::IDENTITY,
                Vec3::new(r * 0.18, 1.0, r * 0.18),
                Vec3::new(r * 1.24, 1.0, r * 1.24),
                0.46,
                DetonationEase::EaseOutCubic,
                FadePalette::FragRing,
                1.05,
                0.0,
                Vec3::ZERO,
            );
            // Bright incandescent explosion flash orb.
            spawn_fx(
                "FragFlashOrb",
                assets.sphere.clone(),
                center + Vec3::Y * 0.40,
                Quat::IDENTITY,
                Vec3::splat(0.45),
                Vec3::splat(r * 0.44),
                0.28,
                DetonationEase::FlashPunch,
                FadePalette::FragFlash,
                0.90,
                0.0,
                Vec3::Y * 1.2,
            );
            // Soft circular radiant ground flash disc (uses radial glow texture).
            spawn_fx(
                "FragFlashDisc",
                assets.glow_quad.clone(),
                ring_pos + Vec3::Y * 0.01,
                Quat::IDENTITY,
                Vec3::new(r * 0.25, 1.0, r * 0.25),
                Vec3::new(r * 0.96, 1.0, r * 0.96),
                0.38,
                DetonationEase::EaseOutQuad,
                FadePalette::FragDisc,
                1.20,
                0.0,
                Vec3::ZERO,
            );
        }
        ThrowableKind::Flashbang => {
            // Extra huge brilliant white flash glare sphere (double-sided so cameras inside see full glare).
            spawn_fx(
                "FlashbangGlareSphere",
                assets.sphere.clone(),
                center + Vec3::Y * 0.50,
                Quat::IDENTITY,
                Vec3::splat(0.85),
                Vec3::splat((r * 1.15).max(9.5)),
                0.68,
                DetonationEase::FlashPunch,
                FadePalette::FlashGlare,
                1.25,
                0.0,
                Vec3::ZERO,
            );
            // White-hot rapid blinding core flash orb.
            spawn_fx(
                "FlashbangCoreOrb",
                assets.sphere.clone(),
                center + Vec3::Y * 0.50,
                Quat::IDENTITY,
                Vec3::splat(0.55),
                Vec3::splat(r * 0.55),
                0.32,
                DetonationEase::FlashPunch,
                FadePalette::FlashGlare,
                0.85,
                0.0,
                Vec3::ZERO,
            );
            // Translucent electric cyan-white concussive shockwave dome.
            spawn_fx(
                "FlashbangShockwaveDome",
                assets.shockwave_dome.clone(),
                center + Vec3::Y * 0.02,
                Quat::IDENTITY,
                Vec3::splat(r * 0.14),
                Vec3::new(r * 1.06, r * 0.86, r * 1.06),
                0.56,
                DetonationEase::EaseOutCubic,
                FadePalette::FlashDome,
                1.10,
                -0.80,
                Vec3::ZERO,
            );
            // Crisp blinding ground pressure ring.
            spawn_fx(
                "FlashbangShockwaveRing",
                assets.ring_thin.clone(),
                ring_pos,
                Quat::IDENTITY,
                Vec3::new(r * 0.20, 1.0, r * 0.20),
                Vec3::new(r * 1.20, 1.0, r * 1.20),
                0.50,
                DetonationEase::EaseOutCubic,
                FadePalette::FlashRing,
                1.00,
                0.0,
                Vec3::ZERO,
            );
        }
        ThrowableKind::Molotov => {
            // Fiery molten ignition shockwave dome.
            spawn_fx(
                "MolotovIgnitionDome",
                assets.shockwave_dome.clone(),
                center + Vec3::Y * 0.02,
                Quat::IDENTITY,
                Vec3::splat(r * 0.15),
                Vec3::new(r * 0.88, r * 0.52, r * 0.88),
                0.42,
                DetonationEase::EaseOutCubic,
                FadePalette::MolotovDome,
                1.15,
                0.90,
                Vec3::ZERO,
            );
            // Expanding fuel splash ground ring.
            spawn_fx(
                "MolotovSplashRing",
                assets.ring_thin.clone(),
                ring_pos,
                Quat::IDENTITY,
                Vec3::new(r * 0.18, 1.0, r * 0.18),
                Vec3::new(r * 1.05, 1.0, r * 1.05),
                0.40,
                DetonationEase::EaseOutCubic,
                FadePalette::MolotovRing,
                1.05,
                0.0,
                Vec3::ZERO,
            );
            // Bright liquid-fuel ignition flash orb.
            spawn_fx(
                "MolotovFlashOrb",
                assets.sphere.clone(),
                center + Vec3::Y * 0.30,
                Quat::IDENTITY,
                Vec3::splat(0.35),
                Vec3::splat(r * 0.36),
                0.26,
                DetonationEase::FlashPunch,
                FadePalette::MolotovFlash,
                0.95,
                0.0,
                Vec3::Y * 1.1,
            );

            // Directional fire-wall ignition flame tongues surging out along `throw_dir`.
            let fwd = ev.throw_dir.normalize_or(Vec2::X);
            let right = Vec2::new(-fwd.y, fwd.x);
            let yaw = (-fwd.y).atan2(fwd.x);
            for (slot, along) in [-0.62_f32, -0.22, 0.24, 0.68].into_iter().enumerate() {
                let side = if slot % 2 == 0 { 0.14 } else { -0.14 };
                let dir2 = fwd * along + right * side;
                let burst_pos = center + Vec3::new(dir2.x * r * 0.22, 0.04, dir2.y * r * 0.22);
                let drift = Vec3::new(dir2.x * r * 1.25, 0.85, dir2.y * r * 1.25);
                spawn_fx(
                    "MolotovWallIgnitionFlame",
                    assets.flame_tongue.clone(),
                    burst_pos,
                    Quat::from_rotation_y(yaw + slot as f32 * 0.7),
                    Vec3::new(0.45, 0.50, 0.45),
                    Vec3::new(1.35, 2.35, 1.35),
                    0.38,
                    DetonationEase::EaseOutQuad,
                    FadePalette::MolotovFlash,
                    1.10,
                    if slot % 2 == 0 { 2.4 } else { -2.4 },
                    drift,
                );
            }
        }
    }
}

// ---------- Per-Frame Animation Driver ----------

/// Smoothly interpolates and spins live grenades, pulses landing telegraphs, flickers
/// multi-tongue fire-wall flames (scaling down smoothly as `remaining -> 0`), and expands/fades
/// detonation shockwaves & flashbang glare spheres.
#[allow(clippy::type_complexity)]
pub fn animate_throwable_fx(
    mut commands: Commands,
    time: Res<Time>,
    assets: Option<Res<ThrowablesFxAssets>>,
    mut grenades: Query<&mut GrenadeVisual>,
    mut patches: Query<&mut FirePatchVisual>,
    mut visuals: ParamSet<(
        Query<(&GrenadePart, &mut Transform)>,
        Query<(&FirePart, &mut Transform)>,
        Query<(Entity, &mut DetonationFx, &mut Transform, &mut MeshMaterial3d<StandardMaterial>)>,
    )>,
) {
    let dt = time.delta_secs();
    let t = time.elapsed_secs();

    // 1. Advance live grenade smoothing, landing projection, fuse smoothing, and tumble spin.
    let fuse_blend = 1.0 - (-dt * 20.0).exp();
    for mut g in &mut grenades {
        let airborne = g.smooth_pos.y > 0.14 || g.net_vel.y > 0.25;
        let pred = g.smooth_pos
            + g.net_vel * dt
            - if airborne {
                Vec3::Y * (0.5 * GRAVITY * dt * dt)
            } else {
                Vec3::ZERO
            };
        if pred.distance_squared(g.net_pos) > 16.0 {
            g.smooth_pos = g.net_pos;
        } else {
            let blend = 1.0 - (-dt * 24.0).exp();
            g.smooth_pos = pred.lerp(g.net_pos, blend);
        }
        g.smooth_pos.y = g.smooth_pos.y.max(0.08);
        g.display_fuse += (g.target_fuse - g.display_fuse) * fuse_blend;

        let target_xz = project_landing_xz(g.smooth_pos, g.net_vel, g.display_fuse);
        let xz_blend = 1.0 - (-dt * 18.0).exp();
        g.landing_xz = g.landing_xz.lerp(target_xz, xz_blend);

        let speed = g.net_vel.length();
        let spin_rate = if g.smooth_pos.y > 0.18 {
            (6.0 + speed * 0.55).min(16.0)
        } else {
            (speed * 2.2).min(9.0)
        };
        g.spin_pitch += spin_rate * dt;
        g.spin_roll += spin_rate * 0.61 * dt;
    }

    // Apply grenade body, beacon/wick, and telegraph transforms.
    for (part, mut tf) in &mut visuals.p0() {
        let Ok(g) = grenades.get(part.source) else {
            continue;
        };
        let fuse_frac = (g.display_fuse / g.initial_fuse).clamp(0.0, 1.0);
        let urgency = 1.0 - fuse_frac;

        match part.kind {
            GrenadePartKind::Body => {
                let horiz = Vec2::new(g.net_vel.x, g.net_vel.z);
                let dir2 = if horiz.length_squared() > 0.04 {
                    horiz.normalize()
                } else {
                    g.throw_dir.normalize_or(Vec2::X)
                };
                let yaw = (-dir2.y).atan2(dir2.x);
                tf.translation = local_translation(&g.parent_tf, g.smooth_pos);
                tf.rotation = Quat::from_euler(EulerRot::YXZ, yaw, g.spin_pitch, g.spin_roll);
            }
            GrenadePartKind::Beacon => {
                let freq = 5.0 + urgency * 18.0;
                let pulse = 0.5 + 0.5 * (t * freq + g.phase).sin();
                let s = 0.045 + 0.045 * pulse * (0.65 + 0.65 * urgency);
                tf.scale = Vec3::splat(s);
            }
            GrenadePartKind::Wick => {
                let w1 = (t * 17.0 + g.phase).sin();
                let w2 = (t * 29.0 - g.phase * 1.4).cos();
                let sx = 0.22 + 0.04 * w2;
                let sy = 0.34 + 0.10 * w1 + 0.04 * w2;
                tf.scale = Vec3::new(sx, sy, sx);
                tf.rotation = Quat::from_euler(EulerRot::YXZ, t * 5.0 + g.phase, 0.18 * w2, 0.15 * w1);
            }
            GrenadePartKind::Telegraph => {
                let tele_world = Vec3::new(
                    g.landing_xz.x,
                    landing_telegraph_y(g.smooth_pos, g.net_vel),
                    g.landing_xz.y,
                );
                let base_r = telegraph_base_radius(g.kind);
                let breathe = 1.0 + (0.035 + 0.04 * urgency) * (t * (4.5 + urgency * 8.0) + g.phase).sin();
                let dir2 = g.throw_dir.normalize_or(Vec2::X);
                let yaw = (-dir2.y).atan2(dir2.x);
                tf.translation = local_translation(&g.parent_tf, tele_world);
                tf.rotation = Quat::from_rotation_y(yaw);
                tf.scale = Vec3::new(base_r * breathe, 1.0, base_r * breathe);
            }
            GrenadePartKind::TelegraphInner => {
                let pulse = 0.04 * (t * (7.0 + urgency * 12.0) + g.phase).sin();
                let inner = (0.20 + 0.76 * fuse_frac + pulse).clamp(0.16, 0.98);
                tf.scale = Vec3::new(inner, 1.0, inner);
            }
        }
    }

    // 2. Advance FirePatch ages & animate flickering multi-tongue flames + ember discs.
    let remain_blend = 1.0 - (-dt * 18.0).exp();
    for mut patch in &mut patches {
        patch.age += dt;
        patch.display_remaining += (patch.target_remaining - patch.display_remaining) * remain_blend;
    }

    for (part, mut tf) in &mut visuals.p1() {
        let Ok(patch) = patches.get(part.source) else {
            continue;
        };

        let ignite = (patch.age / 0.16).clamp(0.0, 1.0);
        let ignite_ease = 1.0 - (1.0 - ignite).powi(3);
        let fade_window = (patch.initial_remaining * 0.28).clamp(0.65, 1.5);
        let remain_frac = (patch.display_remaining / fade_window).clamp(0.0, 1.0);
        let extinguish_ease = remain_frac * remain_frac * (3.0 - 2.0 * remain_frac);
        let env = ignite_ease * extinguish_ease;

        match part.kind {
            FirePartKind::Root => {
                let root_world = Vec3::new(patch.pos.x, patch.pos.y.max(0.0), patch.pos.z);
                tf.translation = local_translation(&patch.parent_tf, root_world);
            }
            FirePartKind::EmberDisc { phase } => {
                let ember_env = env.sqrt();
                let pulse = 1.0 + 0.06 * (t * 6.5 + phase).sin() + 0.03 * (t * 11.7 - phase).cos();
                let r = patch.radius * 1.12 * pulse * ember_env;
                tf.scale = if r <= 0.005 {
                    Vec3::ZERO
                } else {
                    Vec3::new(r, 1.0, r)
                };
            }
            FirePartKind::EmberRing { phase } => {
                let ember_env = env.sqrt();
                let pulse = 1.0 + 0.04 * (t * 5.2 + phase).cos();
                let r = patch.radius * 0.98 * pulse * ember_env;
                tf.scale = if r <= 0.005 {
                    Vec3::ZERO
                } else {
                    Vec3::new(r, 1.0, r)
                };
            }
            FirePartKind::Flame(data) => {
                if env <= 0.003 {
                    tf.scale = Vec3::ZERO;
                    continue;
                }
                let w1 = (t * data.flicker_speed + data.phase).sin();
                let w2 = (t * (data.flicker_speed * 1.73) + data.phase * 2.1).cos();
                let w3 = (t * (data.flicker_speed * 2.87) - data.phase * 0.65).sin();

                let h_flicker = 1.0 + 0.22 * w1 + 0.12 * w2 + 0.06 * w3;
                let w_flicker = 1.0 - 0.10 * w1 + 0.08 * w2;

                // Keep wall flames dramatic yet proportional across patch radii.
                let radius_h = (0.95 + patch.radius * 0.42).clamp(1.1, 2.35);
                let radius_w = (0.65 + patch.radius * 0.38).clamp(0.85, 2.0);

                let height = data.base_height * radius_h * h_flicker * env;
                let width = data.base_width * radius_w * w_flicker * (0.30 + 0.70 * env);

                let spread = patch.radius * (0.86 + 0.14 * env);
                tf.translation = Vec3::new(
                    data.offset_norm.x * spread,
                    0.02,
                    data.offset_norm.y * spread,
                );
                tf.rotation = Quat::from_euler(
                    EulerRot::YXZ,
                    data.base_yaw + 0.22 * w2,
                    0.12 * w1,
                    0.10 * w3,
                );
                tf.scale = Vec3::new(width, height, width);
            }
        }
    }

    // 3. Expand, fade (through pooled materials), and despawn transient detonation FX.
    let assets_ref = assets.as_deref();
    for (entity, mut fx, mut tf, mut mat) in &mut visuals.p2() {
        fx.age += dt;
        if fx.age >= fx.life {
            commands.entity(entity).despawn();
            continue;
        }
        let u = (fx.age / fx.life).clamp(0.0, 1.0);
        let scale_k = match fx.ease {
            DetonationEase::EaseOutCubic => 1.0 - (1.0 - u).powi(3),
            DetonationEase::EaseOutQuad => 1.0 - (1.0 - u).powi(2),
            DetonationEase::FlashPunch => {
                if u < 0.12 {
                    let p = u / 0.12;
                    0.85 * (1.0 - (1.0 - p).powi(3))
                } else {
                    0.85 + 0.15 * ((u - 0.12) / 0.88)
                }
            }
        };
        tf.scale = fx.start_scale.lerp(fx.end_scale, scale_k);
        if fx.drift_vel != Vec3::ZERO {
            tf.translation += fx.drift_vel * dt * (1.0 - u);
        }
        if fx.spin_y != 0.0 {
            tf.rotate_y(fx.spin_y * dt);
        }

        if let Some(assets) = assets_ref {
            let step = ((u.powf(fx.fade_power)) * (FADE_STEPS - 1) as f32).round() as usize;
            let step = step.min(FADE_STEPS - 1);
            if step != fx.last_step {
                fx.last_step = step;
                mat.0 = fx.palette.material(assets, step).clone();
            }
        }
    }
}

// ---------- Procedural Pooled Meshes & Textures ----------

/// Pineapple/oval fragmentation grenade with fuse collar and safety spoon.
fn frag_body_mesh() -> Mesh {
    let mut g = Geo::new();
    g.add_ellipsoid(Vec3::ZERO, Vec3::new(0.115, 0.148, 0.115), 12, 8, false);
    g.add_cylinder(Vec3::new(0.0, 0.128, 0.0), 0.048, 0.055, 10, true, false);
    g.add_box_rot(
        Vec3::new(0.105, 0.06, 0.0),
        Vec3::new(0.018, 0.105, 0.028),
        Quat::from_rotation_z(-0.22),
        false,
    );
    g.into_mesh()
}

/// Tactical steel stun canister with endcap rims and fuse head.
fn flash_body_mesh() -> Mesh {
    let mut g = Geo::new();
    g.add_cylinder(Vec3::new(0.0, -0.15, 0.0), 0.088, 0.30, 14, true, true);
    g.add_cylinder(Vec3::new(0.0, 0.14, 0.0), 0.098, 0.032, 14, true, true);
    g.add_cylinder(Vec3::new(0.0, -0.165, 0.0), 0.098, 0.032, 14, true, true);
    g.add_cylinder(Vec3::new(0.0, 0.172, 0.0), 0.042, 0.045, 10, true, false);
    g.into_mesh()
}

/// Tapered glass Molotov bottle with sloped shoulder and neck lip.
fn molotov_bottle_mesh() -> Mesh {
    let mut g = Geo::new();
    g.add_cylinder(Vec3::new(0.0, -0.17, 0.0), 0.086, 0.20, 12, false, true);
    g.add_frustum(Vec3::new(0.0, 0.03, 0.0), 0.086, 0.036, 0.085, 12, false, false);
    g.add_cylinder(Vec3::new(0.0, 0.115, 0.0), 0.036, 0.082, 10, true, false);
    g.add_cylinder(Vec3::new(0.0, 0.186, 0.0), 0.044, 0.018, 10, true, true);
    g.into_mesh()
}

/// Flat horizontal annulus facing +Y, outer radius 1.
fn annulus_mesh(segs: u32, inner_radius: f32) -> Mesh {
    let mut g = Geo::new();
    g.add_annulus(Vec3::ZERO, inner_radius, 1.0, segs);
    g.into_mesh()
}

/// Unit upper hemisphere with vertex alpha concentrated along the leading blast rim near y = 0.
fn shockwave_dome_mesh(lon: u32, lat: u32) -> Mesh {
    let mut g = Geo::with_colors();
    let row = lon + 1;
    for j in 0..=lat {
        let frac = j as f32 / lat as f32;
        let theta = frac * FRAC_PI_2;
        let alpha = 0.16 + 0.84 * frac.powf(1.8);
        g.color = [1.0, 1.0, 1.0, alpha];
        for i in 0..=lon {
            let phi = i as f32 / lon as f32 * TAU;
            let unit = Vec3::new(theta.sin() * phi.cos(), theta.cos(), theta.sin() * phi.sin());
            g.push(unit, unit, Vec2::new(i as f32 / lon as f32, frac));
        }
    }
    for j in 0..lat {
        for i in 0..lon {
            let a = j * row + i;
            let (b, c, d) = (a + 1, a + row + 1, a + row);
            let theta = (j as f32 + 0.5) / lat as f32 * FRAC_PI_2;
            let phi = (i as f32 + 0.5) / lon as f32 * TAU;
            let n = Vec3::new(theta.sin() * phi.cos(), theta.cos(), theta.sin() * phi.sin());
            g.quad(a, b, c, d, n);
        }
    }
    g.into_mesh()
}

/// Volumetric 3-plane crossed tapered flame spire (base y = 0, tip y = 1) with hot-core-to-tip
/// vertex color gradient so additive flames read cleanly from every camera angle.
fn flame_tongue_mesh() -> Mesh {
    let mut g = Geo::with_colors();
    const ROWS: [(f32, f32, [f32; 4]); 4] = [
        (0.00, 0.24, [1.00, 0.96, 0.78, 0.85]),
        (0.22, 0.48, [1.00, 0.86, 0.44, 1.00]),
        (0.52, 0.36, [1.00, 0.52, 0.14, 0.90]),
        (0.78, 0.17, [0.95, 0.24, 0.04, 0.50]),
    ];

    for plane in 0..3 {
        let yaw = plane as f32 * (PI / 3.0);
        let right = Vec3::new(yaw.cos(), 0.0, yaw.sin());
        let normal = Vec3::new(-yaw.sin(), 0.0, yaw.cos());
        let bend_dir = if plane % 2 == 0 { 1.0 } else { -1.0 };

        let mut left_ids = [0u32; 4];
        let mut right_ids = [0u32; 4];
        for (r, &(y, half_w, color)) in ROWS.iter().enumerate() {
            let bend = (y * PI).sin() * 0.055 * bend_dir;
            let center = Vec3::Y * y + normal * bend;
            g.color = color;
            left_ids[r] = g.push(center - right * half_w, normal, Vec2::new(0.0, 1.0 - y));
            right_ids[r] = g.push(center + right * half_w, normal, Vec2::new(1.0, 1.0 - y));
        }

        g.color = [0.80, 0.10, 0.01, 0.0];
        let tip = g.push(Vec3::Y + right * (0.04 * bend_dir), normal, Vec2::new(0.5, 0.0));

        for r in 0..3 {
            g.quad(left_ids[r], right_ids[r], right_ids[r + 1], left_ids[r + 1], normal);
        }
        g.tri(left_ids[3], right_ids[3], tip, normal);
    }
    g.into_mesh()
}

/// Soft radial falloff texture for ground telegraphs and glow discs.
fn radial_glow_texture() -> Image {
    let n = 64u32;
    let mut data = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let d = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) / n as f32 * 2.0 - Vec2::ONE;
            let r = d.length();
            let v = (1.0 - r).max(0.0).powf(1.85);
            let b = (v.clamp(0.0, 1.0) * 255.0) as u8;
            data.extend([b, b, b, b]);
        }
    }
    let mut img = make_image(n, n, data, ImageFilterMode::Linear);
    img.sampler = ImageSampler::linear();
    img
}

/// Mottled glowing ember bed texture for Molotov `FirePatch` ground discs.
fn ember_bed_texture() -> Image {
    let n = 64u32;
    let mut data = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) / n as f32 * 2.0 - Vec2::ONE;
            let r = p.length();
            let falloff = (1.0 - r).max(0.0).powf(1.35);
            let angle = p.y.atan2(p.x);
            let waves = 0.5 + 0.5 * (angle * 5.0 + r * 9.0).sin() * (r * 14.0 - angle * 3.0).cos();
            let cell = (hash_u32((x / 2).wrapping_mul(7919) ^ (y / 2).wrapping_mul(104_729)) & 255) as f32 / 255.0;
            let spark = if cell > 0.78 { 0.45 } else { 0.0 };
            let core = (1.0 - (r * 1.45).min(1.0)).powi(2);

            let intensity = (falloff * (0.58 + 0.34 * waves + spark) + core * 0.45).clamp(0.0, 1.0);
            let red = (intensity.powf(0.75) * 255.0) as u8;
            let green = ((intensity * (0.35 + 0.55 * core + 0.25 * spark)).clamp(0.0, 1.0) * 255.0) as u8;
            let blue = ((intensity * (0.06 + 0.35 * core * core)).clamp(0.0, 1.0) * 255.0) as u8;
            let alpha = ((falloff * (0.70 + 0.30 * waves + spark * 0.5)).clamp(0.0, 1.0) * 255.0) as u8;
            data.extend([red, green, blue, alpha]);
        }
    }
    let mut img = make_image(n, n, data, ImageFilterMode::Linear);
    img.sampler = ImageSampler::linear();
    img
}
