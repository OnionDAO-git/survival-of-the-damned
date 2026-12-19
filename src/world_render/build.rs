//! Static world construction from `WorldMap`: ground, river, bridges, obstacles, boundary,
//! landmark beams. Scenery shares meshes for instancing; remaining procedural obstacles
//! are merged into one mesh per (material, 75 m chunk).

use std::collections::HashMap;
use std::f32::consts::TAU;

use bevy::image::ImageFilterMode;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use sotd_shared::consts::*;
use sotd_shared::map::{Biome, ObstacleKind, Shape, WorldMap, biome_at};

use super::geo::Geo;
use super::kit::{RenderKit, make_image};
use super::palette::*;
use super::scenery;
use super::surface;

/// Root of everything built from the current `WorldMap`.
#[derive(Component)]
pub struct WorldRoot;

const CHUNK: f32 = 75.0;
const GROUND_TILE: f32 = 2.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    Main,
    /// Secondary surface (roof, cabin, trunk, slit...).
    Accent,
    /// Foliage / canopy / fronds (visual only).
    Canopy,
    /// Emissive neon trims; never cast shadows.
    Glow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MatKey {
    Obstacle { kind: ObstacleKind, biome: Biome, part: Part, variant: u8 },
    Fissure(u8),
    Ground,
    /// Shared vertex-colored material for GLB scenery, street paint and ground clutter.
    Scenery,
    Water,
    Bridge,
    Boundary,
    BoundaryGlow,
    Beam(Biome),
    BeamBase(Biome),
}

/// Material cache persisting across world rebuilds (bounded: one per key).
#[derive(Resource)]
pub struct WorldMats {
    cache: HashMap<MatKey, Handle<StandardMaterial>>,
    windows: [Handle<Image>; 2],
    window_glow: [Handle<Image>; 2],
    grain: Handle<Image>,
}

impl FromWorld for WorldMats {
    fn from_world(world: &mut World) -> Self {
        let mut images = world.resource_mut::<Assets<Image>>();
        let (b0, e0) = window_textures(0);
        let (b1, e1) = window_textures(1);
        Self {
            cache: HashMap::new(),
            windows: [images.add(b0), images.add(b1)],
            window_glow: [images.add(e0), images.add(e1)],
            grain: images.add(surface::grain()),
        }
    }
}

impl WorldMats {
    pub fn get(&mut self, key: MatKey, assets: &mut Assets<StandardMaterial>) -> Handle<StandardMaterial> {
        if let Some(h) = self.cache.get(&key) {
            return h.clone();
        }
        let m = make_material(key, &self.windows, &self.window_glow, &self.grain);
        let h = assets.add(m);
        self.cache.insert(key, h.clone());
        h
    }

    pub fn len(&self) -> usize {
        self.cache.len()
    }
}

/// Dark glass with a grid of lit windows. Variant 0 = cyan accents, 1 = magenta accents.
/// The texture covers 12 m x 12 m (materials use a 1/12 uv scale): 8 columns x 4 floors.
fn window_textures(variant: u32) -> (Image, Image) {
    let (w, h) = (64u32, 64u32);
    let mut base = Vec::with_capacity((w * h * 4) as usize);
    let mut glow = Vec::with_capacity((w * h * 4) as usize);
    let accent: [u8; 3] = if variant == 0 { [40, 230, 255] } else { [255, 50, 210] };
    for y in 0..h {
        for x in 0..w {
            let (cx, cy) = (x / 8, y / 16);
            let (lx, ly) = (x % 8, y % 16);
            let window = (1..7).contains(&lx) && (4..13).contains(&ly);
            let r = hash_u32(cx * 31 + cy * 977 + variant * 7_777);
            // A neon band along the bottom of floor 0 of every tile.
            let band = cy == 0 && ly <= 1;
            let (bc, gc): ([u8; 3], [u8; 3]) = if band {
                (accent, accent)
            } else if window {
                match r % 16 {
                    0 | 1 => ([30, 30, 40], [accent[0] / 2, accent[1] / 2, accent[2] / 2]),
                    2 | 3 => ([40, 34, 30], [200, 140, 70]),
                    4 => ([34, 34, 40], [120, 140, 190]),
                    _ => ([22, 26, 38], [0, 0, 0]),
                }
            } else {
                ([14, 15, 22], [0, 0, 0])
            };
            base.extend([bc[0], bc[1], bc[2], 255]);
            glow.extend([gc[0], gc[1], gc[2], 255]);
        }
    }
    (make_image(w, h, base, ImageFilterMode::Nearest), make_image(w, h, glow, ImageFilterMode::Nearest))
}

fn std_mat(c: Vec3, rough: f32) -> StandardMaterial {
    StandardMaterial { base_color: lin(c), perceptual_roughness: rough, ..default() }
}

fn glow_mat(c: Vec3) -> StandardMaterial {
    StandardMaterial { base_color: lin(c), unlit: true, ..default() }
}

fn make_material(key: MatKey, windows: &[Handle<Image>; 2], window_glow: &[Handle<Image>; 2], grain: &Handle<Image>) -> StandardMaterial {
    use ObstacleKind as K;
    match key {
        // The ground is the only textured vertex-colored surface: grain modulates the baked biome colors.
        MatKey::Ground => StandardMaterial {
            base_color_texture: Some(grain.clone()),
            base_color: Color::linear_rgb(1.24, 1.24, 1.24),
            perceptual_roughness: 0.94,
            reflectance: 0.12,
            ..default()
        },
        MatKey::Scenery => StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.95, reflectance: 0.2, ..default() },
        MatKey::Water => StandardMaterial {
            base_color: Color::WHITE,
            emissive: LinearRgba::rgb(0.0, 0.03, 0.045),
            perceptual_roughness: 0.34,
            reflectance: 0.08,
            ..default()
        },
        MatKey::Bridge => std_mat(srgb(0.15, 0.16, 0.21), 0.85),
        MatKey::Boundary => StandardMaterial {
            base_color: Color::srgba(0.04, 0.02, 0.07, 0.72),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            double_sided: true,
            cull_mode: None,
            ..default()
        },
        MatKey::BoundaryGlow => glow_mat(Vec3::new(3.0, 0.3, 0.8)),
        MatKey::Beam(b) => {
            let c = beam_color(b) * 0.55;
            StandardMaterial { base_color: Color::linear_rgba(c.x, c.y, c.z, 1.0), unlit: true, alpha_mode: AlphaMode::Add, fog_enabled: false, ..default() }
        }
        MatKey::BeamBase(b) => {
            let c = beam_color(b) * 0.35;
            StandardMaterial { base_color: Color::linear_rgba(c.x, c.y, c.z, 1.0), unlit: true, alpha_mode: AlphaMode::Add, ..default() }
        }
        MatKey::Fissure(v) => glow_mat(if v == 0 { Vec3::new(2.2, 0.35, 3.4) } else { Vec3::new(0.6, 3.4, 0.5) }),
        MatKey::Obstacle { kind, biome, part, variant } => match (kind, part) {
            (K::Skyscraper, Part::Main) | (K::Spire, Part::Main) => {
                let v = (variant & 1) as usize;
                StandardMaterial {
                    base_color: Color::WHITE,
                    base_color_texture: Some(windows[v].clone()),
                    emissive: LinearRgba::rgb(2.2, 2.2, 2.2),
                    emissive_texture: Some(window_glow[v].clone()),
                    perceptual_roughness: 0.25,
                    metallic: 0.3,
                    uv_transform: bevy::math::Affine2::from_scale(Vec2::splat(1.0 / 12.0)),
                    ..default()
                }
            }
            (K::Skyscraper, Part::Accent) | (K::Spire, Part::Accent) => std_mat(srgb(0.07, 0.07, 0.10), 0.5),
            (_, Part::Glow) => {
                let c = match (kind, variant) {
                    (K::Ruin, _) | (K::Bunker, _) => Vec3::new(2.4, 0.4, 3.2),
                    (K::Radome, _) | (K::Dome, _) => Vec3::new(3.0, 0.4, 0.3),
                    (_, 1) => Vec3::new(3.6, 0.4, 2.8),
                    _ => Vec3::new(0.3, 2.8, 3.6),
                };
                glow_mat(c)
            }
            (K::Tree, Part::Canopy) => {
                let c = [srgb(0.10, 0.34, 0.10), srgb(0.16, 0.40, 0.12), srgb(0.08, 0.26, 0.12)][variant as usize % 3];
                std_mat(c, 0.9)
            }
            (K::Pine, Part::Canopy) => {
                let c = if biome == Biome::Snow { srgb(0.12, 0.26, 0.22) } else { srgb(0.05, 0.20, 0.10) };
                std_mat(c, 0.9)
            }
            (K::Palm, Part::Canopy) => std_mat(srgb(0.30, 0.55, 0.14), 0.8),
            (K::Tree | K::Pine | K::Palm, _) => {
                if kind == K::Palm { std_mat(srgb(0.45, 0.33, 0.20), 0.9) } else { std_mat(srgb(0.24, 0.16, 0.10), 0.95) }
            }
            (K::Rock, _) => std_mat(
                match biome {
                    Biome::Snow => srgb(0.55, 0.58, 0.62),
                    Biome::Desert => srgb(0.62, 0.44, 0.28),
                    Biome::Wasteland => srgb(0.24, 0.23, 0.23),
                    _ => srgb(0.36, 0.36, 0.35),
                },
                0.95,
            ),
            (K::IceBlock, _) => StandardMaterial {
                base_color: Color::srgba(0.68, 0.88, 1.0, 0.72),
                emissive: LinearRgba::rgb(0.03, 0.08, 0.12),
                perceptual_roughness: 0.1,
                reflectance: 0.7,
                alpha_mode: AlphaMode::Blend,
                ..default()
            },
            (K::Dome | K::Radome, Part::Main) => std_mat(srgb(0.92, 0.93, 0.95), 0.5),
            (K::Dome | K::Radome, _) => std_mat(srgb(0.45, 0.47, 0.52), 0.6),
            (K::Pyramid | K::Sphinx, _) => std_mat(if part == Part::Main { srgb(0.82, 0.64, 0.38) } else { srgb(0.70, 0.52, 0.30) }, 0.9),
            (K::Column | K::Temple, _) => std_mat(
                match biome {
                    Biome::Desert => srgb(0.85, 0.70, 0.48),
                    _ => srgb(0.74, 0.74, 0.70),
                },
                0.8,
            ),
            (K::Ruin, _) => std_mat(
                match biome {
                    Biome::Wasteland => srgb(0.30, 0.29, 0.30),
                    _ => srgb(0.45, 0.44, 0.43),
                },
                0.95,
            ),
            (K::Car, Part::Main) => std_mat(srgb(0.45, 0.22, 0.12), 0.75),
            (K::Car, _) => std_mat(srgb(0.16, 0.13, 0.12), 0.6),
            (K::Bunker, Part::Main) => std_mat(srgb(0.30, 0.34, 0.20), 0.9),
            (K::Bunker, _) => std_mat(srgb(0.04, 0.04, 0.04), 0.9),
            (K::Crate, Part::Main) => std_mat(srgb(0.50, 0.34, 0.18), 0.9),
            (K::Crate, _) => std_mat(srgb(0.30, 0.20, 0.10), 0.9),
            (K::Bridge, _) => std_mat(srgb(0.30, 0.30, 0.33), 0.85),
            (K::Wall, _) => std_mat(
                match biome {
                    Biome::Loop => srgb(0.20, 0.20, 0.24),
                    Biome::Snow => srgb(0.70, 0.78, 0.85),
                    Biome::Desert => srgb(0.74, 0.56, 0.34),
                    Biome::Forest => srgb(0.32, 0.26, 0.18),
                    Biome::Wasteland => srgb(0.28, 0.27, 0.27),
                },
                0.9,
            ),
            (K::Skyscraper | K::Spire, _) => std_mat(srgb(0.1, 0.1, 0.12), 0.5),
        },
    }
}

#[derive(Default)]
struct Batches {
    map: HashMap<(MatKey, (i32, i32)), Geo>,
}

impl Batches {
    fn geo(&mut self, key: MatKey, at: Vec2) -> &mut Geo {
        let chunk = ((at.x / CHUNK).floor() as i32, (at.y / CHUNK).floor() as i32);
        self.map.entry((key, chunk)).or_default()
    }
}

pub struct BuildStats {
    pub entities: usize,
    pub batches: usize,
}

pub fn build_world(
    commands: &mut Commands,
    map: &WorldMap,
    kit: &RenderKit,
    mats: &mut WorldMats,
    mesh_assets: &mut Assets<Mesh>,
    mat_assets: &mut Assets<StandardMaterial>,
    server: &AssetServer,
) -> BuildStats {
    let root = commands.spawn((Name::new("WorldRoot"), WorldRoot, Transform::default(), Visibility::default())).id();
    let mut entities = 1usize;
    let seed = (map.seed ^ (map.seed >> 32)) as u32;

    // ---- ground ----
    let ground = ground_mesh(map, seed);
    let scenery_mat = mats.get(MatKey::Scenery, mat_assets);
    commands.spawn((
        Name::new("Ground"),
        Mesh3d(mesh_assets.add(ground)),
        MeshMaterial3d(mats.get(MatKey::Ground, mat_assets)),
        Transform::default(),
        NotShadowCaster,
        ChildOf(root),
    ));
    entities += 1;

    // ---- painted street markings (plaza compass, avenue paint, bridge trim) ----
    let streets = surface::streets();
    if !streets.is_empty() {
        commands.spawn((
            Name::new("Streets"),
            Mesh3d(mesh_assets.add(streets.into_mesh())),
            MeshMaterial3d(scenery_mat.clone()),
            Transform::default(),
            NotShadowCaster,
            ChildOf(root),
        ));
        entities += 1;
    }

    // ---- river + bridges ----
    let water = surface::canal();
    commands.spawn((
        Name::new("River"),
        Mesh3d(mesh_assets.add(water.into_mesh())),
        MeshMaterial3d(mats.get(MatKey::Water, mat_assets)),
        Transform::default(),
        NotShadowCaster,
        ChildOf(root),
    ));
    let mut deck = Geo::new();
    let mid = (RIVER_INNER + RIVER_OUTER) * 0.5;
    let len_half = (RIVER_OUTER - RIVER_INNER) * 0.5 + 2.0;
    for (dir, side) in [(Vec3::X, Vec3::Z), (Vec3::NEG_X, Vec3::Z), (Vec3::Z, Vec3::X), (Vec3::NEG_Z, Vec3::X)] {
        let half = (dir.abs() * len_half + side * (BRIDGE_HALF_WIDTH + 0.3)).with_y(0.1);
        deck.add_box(dir * mid, half);
    }
    commands.spawn((
        Name::new("BridgeDecks"),
        Mesh3d(mesh_assets.add(deck.into_mesh())),
        MeshMaterial3d(mats.get(MatKey::Bridge, mat_assets)),
        Transform::default(),
        ChildOf(root),
    ));
    entities += 2;

    // ---- obstacles ----
    let mut scenery = scenery::spawn(commands, root, map, server, scenery_mat.clone());
    let mut batches = Batches::default();
    for (i, o) in map.obstacles.iter().enumerate() {
        let h = hash_u32(i as u32 ^ seed.wrapping_mul(0x9E37_79B1));
        // Tower street level: dark plinth + inset storefront fascia strips with thin
        // muted amber/cyan windows. Added for every skyscraper, including GLB ones.
        if o.kind == ObstacleKind::Skyscraper {
            if let Shape::Box { center, half } = o.shape {
                let key = |part: Part, variant: u8| MatKey::Obstacle { kind: o.kind, biome: o.biome, part, variant };
                let at = center.xz();
                let v2 = (h & 0xff) as u8 & 1;
                // Dark plinth around the base.
                batches.geo(key(Part::Accent, 0), at).add_box(Vec3::new(center.x, 0.4, center.z), Vec3::new(half.x + 0.3, 0.4, half.z + 0.3));
                // Storefront fascia: one window-textured band per face at street level.
                let fh = 1.4; // half height of the fascia band
                let fy = 0.8 + fh;
                let out = 0.05;
                let f = batches.geo(key(Part::Main, v2), at);
                f.add_box(Vec3::new(center.x, fy, center.z + half.z + out), Vec3::new(half.x * 0.92, fh, out));
                f.add_box(Vec3::new(center.x, fy, center.z - half.z - out), Vec3::new(half.x * 0.92, fh, out));
                f.add_box(Vec3::new(center.x + half.x + out, fy, center.z), Vec3::new(out, fh, half.z * 0.92));
                f.add_box(Vec3::new(center.x - half.x - out, fy, center.z), Vec3::new(out, fh, half.z * 0.92));
            }
        }
        if scenery.obstacle(commands, i, o, h) {
            continue;
        }
        let variant = (h & 0xff) as u8;
        let key = |part: Part, variant: u8| MatKey::Obstacle { kind: o.kind, biome: o.biome, part, variant };
        let at = match o.shape {
            Shape::Box { center, .. } => center.xz(),
            Shape::Cylinder { center, .. } => center,
        };
        add_obstacle(&mut batches, o.kind, o.shape, at, variant, h, key);
    }
    entities += scenery.entities;

    // ---- wasteland fissures (decor, glowing purple-green) ----
    let mut rng = sotd_shared::rng::SplitMix64::new(map.seed ^ 0xF155_17E5);
    let mut placed = 0;
    for _ in 0..400 {
        if placed >= 46 {
            break;
        }
        let p = Vec2::new(rng.next_u64() as f32 / u64::MAX as f32, rng.next_u64() as f32 / u64::MAX as f32) * 2.0 - Vec2::ONE;
        let p = p * (MAP_HALF - 10.0);
        if biome_at(p) != Biome::Wasteland || p.length() < RIVER_OUTER + 12.0 {
            continue;
        }
        let yaw = (rng.next_u64() % 1000) as f32 / 1000.0 * TAU;
        let len = 5.0 + (rng.next_u64() % 100) as f32 / 100.0 * 12.0;
        let rot = Quat::from_rotation_y(yaw);
        let g = batches.geo(MatKey::Fissure((placed % 2) as u8), p);
        // A main crack plus a couple of branching segments.
        g.add_box_rot(p.extend(0.03).xzy(), Vec3::new(0.35, 0.03, len * 0.5), rot, false);
        let tip = p + (rot * Vec3::Z * len * 0.35).xz();
        let r2 = Quat::from_rotation_y(yaw + 0.7);
        g.add_box_rot((tip + (r2 * Vec3::Z * len * 0.2).xz()).extend(0.03).xzy(), Vec3::new(0.2, 0.03, len * 0.2), r2, false);
        placed += 1;
    }

    let batch_count = batches.map.len();
    for ((key, _chunk), geo) in batches.map.drain() {
        if geo.is_empty() {
            continue;
        }
        let glow = matches!(key, MatKey::Fissure(_) | MatKey::Obstacle { part: Part::Glow, .. });
        let mut e = commands.spawn((
            Mesh3d(mesh_assets.add(geo.into_mesh())),
            MeshMaterial3d(mats.get(key, mat_assets)),
            Transform::default(),
            ChildOf(root),
        ));
        if glow {
            e.insert((NotShadowCaster, NotShadowReceiver));
        }
        entities += 1;
    }

    // ---- biome ground clutter (grass fans, sastrugi, ripples, shale) ----
    for geo in surface::scatter(map) {
        if geo.is_empty() {
            continue;
        }
        commands.spawn((
            Name::new("Scatter"),
            Mesh3d(mesh_assets.add(geo.into_mesh())),
            MeshMaterial3d(scenery_mat.clone()),
            Transform::default(),
            NotShadowCaster,
            ChildOf(root),
        ));
        entities += 1;
    }

    // ---- boundary walls ----
    let mut wall = Geo::new();
    let mut wall_glow = Geo::new();
    for (n, t) in [(Vec3::X, Vec3::Z), (Vec3::NEG_X, Vec3::Z), (Vec3::Z, Vec3::X), (Vec3::NEG_Z, Vec3::X)] {
        let c = n * (MAP_HALF + 0.5);
        wall.add_box(c + Vec3::Y * 30.0, t * (MAP_HALF + 1.0) + n.abs() * 0.5 + Vec3::Y * 30.0);
        wall_glow.add_box(c - n * 0.6 + Vec3::Y * 0.6, t * (MAP_HALF + 1.0) + n.abs() * 0.08 + Vec3::Y * 0.12);
        wall_glow.add_box(c - n * 0.6 + Vec3::Y * 4.0, t * (MAP_HALF + 1.0) + n.abs() * 0.08 + Vec3::Y * 0.06);
    }
    commands.spawn((
        Name::new("Boundary"),
        Mesh3d(mesh_assets.add(wall.into_mesh())),
        MeshMaterial3d(mats.get(MatKey::Boundary, mat_assets)),
        Transform::default(),
        NotShadowCaster,
        ChildOf(root),
    ));
    commands.spawn((
        Name::new("BoundaryGlow"),
        Mesh3d(mesh_assets.add(wall_glow.into_mesh())),
        MeshMaterial3d(mats.get(MatKey::BoundaryGlow, mat_assets)),
        Transform::default(),
        NotShadowCaster,
        ChildOf(root),
    ));
    entities += 2;

    // ---- landmark beams ----
    for lm in &map.landmarks {
        let p = lm.pos.extend(0.0).xzy();
        commands.spawn((
            Name::new(format!("Beam {}", lm.name)),
            Mesh3d(kit.cylinder.clone()),
            MeshMaterial3d(mats.get(MatKey::Beam(lm.biome), mat_assets)),
            Transform::from_translation(p).with_scale(Vec3::new(0.7, 420.0, 0.7)),
            NotShadowCaster,
            NotShadowReceiver,
            ChildOf(root),
        ));
        commands.spawn((
            Mesh3d(kit.cylinder.clone()),
            MeshMaterial3d(mats.get(MatKey::BeamBase(lm.biome), mat_assets)),
            Transform::from_translation(p + Vec3::Y * 0.04).with_scale(Vec3::new(3.5, 0.04, 3.5)),
            NotShadowCaster,
            NotShadowReceiver,
            ChildOf(root),
        ));
        entities += 2;
    }

    BuildStats { entities, batches: batch_count }
}

#[allow(clippy::too_many_arguments)]
fn add_obstacle(b: &mut Batches, kind: ObstacleKind, shape: Shape, at: Vec2, variant: u8, h: u32, key: impl Fn(Part, u8) -> MatKey) {
    use ObstacleKind as K;
    let v2 = variant & 1;
    let v3 = variant % 3;
    let jitter = |k: u32| (hash_u32(h ^ k) & 0xffff) as f32 / 65535.0;
    match shape {
        Shape::Box { center, half } => {
            let top = center.y + half.y;
            match kind {
                K::Skyscraper => {
                    b.geo(key(Part::Main, v2), at).add_box(center, half);
                    // Roof cap + mechanical box + neon roof trim.
                    let roof = b.geo(key(Part::Accent, 0), at);
                    roof.add_box(Vec3::new(center.x, top + 0.15, center.z), Vec3::new(half.x + 0.15, 0.15, half.z + 0.15));
                    let mh = 1.0 + jitter(1) * 2.5;
                    roof.add_box(Vec3::new(center.x, top + mh, center.z), Vec3::new(half.x * 0.45, mh, half.z * 0.45));
                    let g = b.geo(key(Part::Glow, v2), at);
                    let y = top + 0.32;
                    let t = 0.12;
                    g.add_box(Vec3::new(center.x, y, center.z + half.z + 0.15), Vec3::new(half.x + 0.15, t, t));
                    g.add_box(Vec3::new(center.x, y, center.z - half.z - 0.15), Vec3::new(half.x + 0.15, t, t));
                    g.add_box(Vec3::new(center.x + half.x + 0.15, y, center.z), Vec3::new(t, t, half.z + 0.15));
                    g.add_box(Vec3::new(center.x - half.x - 0.15, y, center.z), Vec3::new(t, t, half.z + 0.15));
                    // Vertical corner neon on some towers.
                    if jitter(2) > 0.55 {
                        for (sx, sz) in [(1.0, 1.0), (-1.0, -1.0)] {
                            g.add_box(Vec3::new(center.x + sx * (half.x + 0.05), center.y, center.z + sz * (half.z + 0.05)), Vec3::new(0.1, half.y, 0.1));
                        }
                    }
                }
                K::Spire => {
                    b.geo(key(Part::Main, 0), at).add_box(center, half);
                    let r = half.x.min(half.z);
                    b.geo(key(Part::Glow, 0), at).add_frustum(Vec3::new(center.x, top, center.z), r * 0.8, 0.0, r * 6.0, 4, false, false);
                }
                K::Car => {
                    // Wrecked car: rusty body over a sill, inset dark glass cabin with
                    // pillars + thin roof, dark bumpers/wheel arches, pale headlamps.
                    let long = if half.x > half.z { Vec3::X } else { Vec3::Z };
                    let side = Vec3::new(long.z, 0., long.x);
                    let l = half.dot(long);
                    let w = half.dot(side);
                    let h_total = half.y * 2.0;
                    let xz = Vec3::new(center.x, 0.0, center.z);
                    // Rusty main body above the sill line.
                    let body_bot = 0.42f32.min(h_total * 0.3);
                    let body_top = h_total * 0.62;
                    b.geo(key(Part::Main, 0), at).add_box(xz + Vec3::Y * ((body_bot + body_top) * 0.5), long * (l * 0.97) + side * (w * 0.94) + Vec3::Y * ((body_top - body_bot) * 0.5));
                    // Dark bumpers at both ends.
                    for sgn in [-1.0f32, 1.0] {
                        b.geo(key(Part::Accent, 0), at).add_box(xz + long * (sgn * l * 0.91) + Vec3::Y * (body_bot + 0.04), long * (l * 0.09) + side * (w * 0.9) + Vec3::Y * 0.08);
                    }
                    // Four dark wheel/arch blocks.
                    for sl in [-1.0f32, 1.0] {
                        for sw in [-1.0f32, 1.0] {
                            b.geo(key(Part::Accent, 0), at).add_box(xz + long * (sl * l * 0.6) + side * (sw * w * 0.8) + Vec3::Y * 0.32, long * (l * 0.16) + side * (w * 0.2) + Vec3::Y * 0.32);
                        }
                    }
                    // Inset dark window cabin with a thin body-color roof and 4 pillars.
                    let cab_bot = body_top;
                    let cab_top = (h_total - 0.08).max(cab_bot + 0.1);
                    let cab_cy = (cab_bot + cab_top) * 0.5;
                    let cab_hy = (cab_top - cab_bot) * 0.5;
                    let cab_off = long * (-l * 0.05);
                    b.geo(key(Part::Accent, 0), at).add_box(xz + cab_off + Vec3::Y * cab_cy, long * (l * 0.42) + side * (w * 0.78) + Vec3::Y * cab_hy);
                    b.geo(key(Part::Main, 0), at).add_box(xz + cab_off + Vec3::Y * (h_total - 0.04), long * (l * 0.45) + side * (w * 0.82) + Vec3::Y * 0.04);
                    for pl in [-1.0f32, 1.0] {
                        for pw in [-1.0f32, 1.0] {
                            b.geo(key(Part::Main, 0), at).add_box(xz + cab_off + long * (pl * l * 0.42) + side * (pw * w * 0.78) + Vec3::Y * cab_cy, long * 0.05 + side * 0.05 + Vec3::Y * cab_hy);
                        }
                    }
                    // Keep the lights proud of the bodywork but inside the bumper.
                    for sw in [-1.0f32, 1.0] {
                        b.geo(MatKey::Scenery, at).add_box(xz + long * (l * 0.975) + side * (sw * w * 0.55) + Vec3::Y * (body_top - 0.09), long * (l * 0.015) + side * 0.1 + Vec3::Y * 0.07);
                    }
                }
                K::Bunker => {
                    b.geo(key(Part::Main, 0), at).add_box(center, half);
                    let slit_y = center.y + half.y * 0.45;
                    let a = b.geo(key(Part::Accent, 0), at);
                    a.add_box(Vec3::new(center.x, slit_y, center.z), Vec3::new(half.x * 0.7, 0.12, half.z + 0.03));
                    a.add_box(Vec3::new(center.x, slit_y, center.z), Vec3::new(half.x + 0.03, 0.12, half.z * 0.7));
                }
                K::Crate => {
                    b.geo(key(Part::Main, 0), at).add_box(center, half);
                    let a = b.geo(key(Part::Accent, 0), at);
                    a.add_box(center, Vec3::new(half.x + 0.02, half.y * 0.12, half.z + 0.02));
                    a.add_box(center, Vec3::new(half.x * 0.12, half.y + 0.02, half.z + 0.02));
                }
                K::Ruin => {
                    b.geo(key(Part::Main, 0), at).add_box(center, half);
                    // Broken top: a couple of offset rubble chunks.
                    let m = b.geo(key(Part::Main, 0), at);
                    let s = Vec3::new(half.x * (0.25 + 0.3 * jitter(3)), 0.4 + jitter(4) * 1.2, half.z * (0.25 + 0.3 * jitter(5)));
                    let off = Vec3::new((jitter(6) - 0.5) * half.x, 0.0, (jitter(7) - 0.5) * half.z);
                    m.add_box(Vec3::new(center.x + off.x, top + s.y, center.z + off.z), s);
                }
                K::Pyramid => {
                    b.geo(key(Part::Main, 0), at).add_box(center, half);
                    if half.x < 8.0 {
                        // Capstone on the top step.
                        let base = Vec3::new(center.x, top, center.z);
                        add_square_pyramid(b.geo(key(Part::Accent, 0), at), base, half.x * std::f32::consts::SQRT_2, half.x);
                    }
                }
                K::Bridge => {
                    b.geo(key(Part::Main, 0), at).add_box(center, half);
                    b.geo(key(Part::Glow, 0), at).add_box(Vec3::new(center.x, top + 0.04, center.z), half.with_y(0.04) + Vec3::new(0.02, 0.0, 0.02));
                }
                K::Rock => {
                    let r = Vec3::new(half.x * 1.15, half.y * 1.1, half.z * 1.15);
                    b.geo(key(Part::Main, 0), at).add_ellipsoid(center - Vec3::Y * half.y * 0.1, r, 7, 5, false);
                }
                _ => {
                    b.geo(key(Part::Main, if kind == K::Tree { v3 } else { 0 }), at).add_box(center, half);
                }
            }
        }
        Shape::Cylinder { center, radius, height } => {
            let base = Vec3::new(center.x, 0.0, center.y);
            match kind {
                K::Tree => {
                    b.geo(key(Part::Accent, 0), at).add_frustum(base, radius, radius * 0.6, height * 0.8, 7, true, false);
                    let cr = (2.6 + radius * 2.0) * (0.85 + 0.3 * jitter(1));
                    let cy = height * 0.72;
                    let c = b.geo(key(Part::Canopy, v3), at);
                    c.add_ellipsoid(base + Vec3::Y * cy, Vec3::new(cr, height * 0.3, cr), 9, 6, false);
                    let off = Vec3::new(jitter(2) - 0.5, 0.0, jitter(3) - 0.5) * cr;
                    c.add_ellipsoid(base + off + Vec3::Y * (cy + height * 0.18), Vec3::new(cr * 0.65, height * 0.2, cr * 0.65), 7, 5, false);
                }
                K::Pine => {
                    let trunk_h = height * 0.3;
                    b.geo(key(Part::Accent, 0), at).add_cylinder(base, radius, trunk_h + 1.0, 6, false, false);
                    let total = height + 1.5 + jitter(1) * 2.0;
                    let cr = 2.2 + radius * 1.5;
                    let c = b.geo(key(Part::Canopy, 0), at);
                    let tiers = 3;
                    for k in 0..tiers {
                        let f = k as f32 / tiers as f32;
                        let y0 = trunk_h + (total - trunk_h) * f * 0.6;
                        let th = if k == tiers - 1 { total - y0 } else { (total - y0) * 0.55 };
                        c.add_frustum(base + Vec3::Y * y0, cr * (1.0 - f * 0.35), 0.0, th, 8, false, true);
                    }
                }
                K::Palm => {
                    let ph = height.max(4.0) + 1.5 + jitter(1) * 2.0;
                    let lean = Vec3::new(jitter(2) - 0.5, 0.0, jitter(3) - 0.5) * 0.8;
                    b.geo(key(Part::Accent, 0), at).add_frustum(base, radius, radius * 0.6, ph, 6, true, false);
                    let top = base + Vec3::Y * ph + lean;
                    let c = b.geo(key(Part::Canopy, 0), at);
                    let n = 7;
                    for k in 0..n {
                        let yaw = k as f32 / n as f32 * TAU + jitter(4);
                        let rot = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(0.35);
                        let off = rot * Vec3::new(0.0, 0.0, 1.5);
                        c.add_box_rot(top + off - Vec3::Y * 0.25, Vec3::new(0.35, 0.04, 1.6), rot, false);
                    }
                    c.add_ellipsoid(top, Vec3::splat(0.45), 6, 4, false);
                }
                K::Rock => {
                    let g = b.geo(key(Part::Main, 0), at);
                    g.add_ellipsoid(base, Vec3::new(radius * 1.05, height, radius * (0.9 + 0.2 * jitter(1))), 8, 6, true);
                }
                K::Column => {
                    let g = b.geo(key(Part::Main, 0), at);
                    g.add_cylinder(base, radius, height, 10, false, false);
                    let cap = radius * 1.35;
                    g.add_box(base + Vec3::Y * (height - 0.2), Vec3::new(cap, 0.2, cap));
                    g.add_box(base + Vec3::Y * 0.2, Vec3::new(cap, 0.2, cap));
                }
                K::Dome => {
                    let wall_h = (height - radius).max(height * 0.25);
                    b.geo(key(Part::Accent, 0), at).add_cylinder(base, radius, wall_h, 20, false, false);
                    b.geo(key(Part::Main, 0), at).add_ellipsoid(base + Vec3::Y * wall_h, Vec3::new(radius, height - wall_h, radius), 20, 8, true);
                    b.geo(key(Part::Glow, 0), at).add_cylinder(base + Vec3::Y * (wall_h - 0.1), radius + 0.05, 0.2, 20, false, false);
                }
                K::Radome => {
                    let leg_h = height * 0.3;
                    b.geo(key(Part::Accent, 0), at).add_cylinder(base, radius * 0.45, leg_h + radius * 0.2, 12, false, false);
                    let sr = (height - leg_h) * 0.5;
                    b.geo(key(Part::Main, 0), at).add_ellipsoid(base + Vec3::Y * (leg_h + sr), Vec3::new(radius, sr, radius), 18, 12, false);
                    b.geo(key(Part::Glow, 0), at).add_ellipsoid(base + Vec3::Y * (height + 0.3), Vec3::splat(0.3), 6, 4, false);
                }
                K::Spire => {
                    b.geo(key(Part::Main, 0), at).add_frustum(base, radius, radius * 0.75, height, 16, true, false);
                    let g = b.geo(key(Part::Glow, 0), at);
                    let rings = (height / 14.0) as i32;
                    for k in 1..=rings {
                        let y = k as f32 * 14.0;
                        let r = radius + (radius * 0.75 - radius) * (y / height) + 0.08;
                        g.add_cylinder(base + Vec3::Y * y, r, 0.35, 16, false, false);
                    }
                    g.add_frustum(base + Vec3::Y * height, radius * 0.6, 0.0, radius * 5.0, 8, false, false);
                }
                K::IceBlock => {
                    b.geo(key(Part::Main, 0), at).add_frustum(base, radius, radius * 0.8, height, 6, true, false);
                }
                _ => {
                    b.geo(key(Part::Main, 0), at).add_cylinder(base, radius, height, 12, true, false);
                }
            }
        }
    }
}

/// Four-sided pyramid with an axis-aligned square base (corner radius `r`).
fn add_square_pyramid(g: &mut Geo, base: Vec3, r: f32, height: f32) {
    let apex = base + Vec3::Y * height;
    let c = r / std::f32::consts::SQRT_2;
    let corners = [Vec3::new(c, 0.0, c), Vec3::new(-c, 0.0, c), Vec3::new(-c, 0.0, -c), Vec3::new(c, 0.0, -c)];
    for k in 0..4 {
        let a = base + corners[k];
        let b2 = base + corners[(k + 1) % 4];
        let n = (b2 - a).cross(apex - a).normalize();
        let n = if n.dot((a + b2) * 0.5 - base) < 0.0 { -n } else { n };
        let ia = g.push(a, n, Vec2::new(0.0, 1.0));
        let ib = g.push(b2, n, Vec2::new(1.0, 1.0));
        let ic = g.push(apex, n, Vec2::new(0.5, 0.0));
        g.tri(ia, ib, ic, n);
    }
}

// ---------- ground ----------

const BLEND_OFFS: [(f32, f32); 9] = [(0.0, 0.0), (9.0, 0.0), (-9.0, 0.0), (0.0, 9.0), (0.0, -9.0), (6.4, 6.4), (-6.4, 6.4), (6.4, -6.4), (-6.4, -6.4)];

fn ground_mesh(map: &WorldMap, seed: u32) -> Mesh {
    let n = (2.0 * MAP_HALF / GROUND_TILE).round() as usize;
    let row = n + 1;
    let to_world = |i: usize| -MAP_HALF + i as f32 * GROUND_TILE;

    // Concrete lots/sidewalks around Loop buildings (pad 1.5 m, keeping the avenue
    // corridors clear) plus baked contact occlusion under every ground obstacle.
    let mut sidewalk = vec![false; row * row];
    let mut occlusion = vec![0f32; row * row];
    for o in &map.obstacles {
        if o.shape.y_range().0 > 0.5 {
            continue;
        }
        let (min, max) = o.shape.footprint_aabb();
        let pad = 3.0;
        let i0 = (((min.x - pad + MAP_HALF) / GROUND_TILE).floor().max(0.0)) as usize;
        let i1 = ((((max.x + pad + MAP_HALF) / GROUND_TILE).ceil()) as usize).min(n);
        let j0 = (((min.y - pad + MAP_HALF) / GROUND_TILE).floor().max(0.0)) as usize;
        let j1 = ((((max.y + pad + MAP_HALF) / GROUND_TILE).ceil()) as usize).min(n);
        let building = o.biome == Biome::Loop && matches!(o.kind, ObstacleKind::Skyscraper | ObstacleKind::Spire);
        for j in j0..=j1 {
            for i in i0..=i1 {
                let p = Vec2::new(to_world(i), to_world(j));
                let idx = j * row + i;
                let dist = o.shape.footprint_distance(p);
                let shade = 0.43 * (1. - (dist / 3.0).clamp(0., 1.)).powi(2);
                occlusion[idx] = occlusion[idx].max(shade);
                // Sidewalks only within 1.5 m of Loop buildings, never on the avenues.
                let on_avenue = p.x.abs() < 4.6 || p.y.abs() < 4.6;
                if building && dist < 1.5 && !on_avenue {
                    sidewalk[idx] = true;
                }
            }
        }
    }

    let mut g = Geo::with_colors();
    for j in 0..row {
        for i in 0..row {
            let p = Vec2::new(to_world(i), to_world(j));
            // Warp biome sampling with large-scale noise, ramping in beyond the river
            // so biome borders meander instead of following the geometric wedges.
            let r0 = p.length();
            let wt = ((r0 - (RIVER_OUTER + 12.)) / 25.).clamp(0., 1.);
            let wt = wt * wt * (3.0 - 2.0 * wt);
            let warp = (Vec2::new(value_noise(p, 29., 401), value_noise(p, 33., 402)) - Vec2::splat(0.5)) * 24. * wt;
            let pw = p + warp;
            let mut weights = [0u8; 5];
            for (dx, dz) in BLEND_OFFS {
                let b = biome_at(pw + Vec2::new(dx, dz));
                weights[BIOMES.iter().position(|x| *x == b).unwrap_or(0)] += 1;
            }
            let mut c = Vec3::ZERO;
            for (k, w) in weights.iter().enumerate() {
                if *w > 0 {
                    c += detail_color(BIOMES[k], p, seed, sidewalk[j * row + i]) * (*w as f32 / BLEND_OFFS.len() as f32);
                }
            }
            let r = p.length();
            if (RIVER_INNER - 1.5..=RIVER_OUTER + 1.5).contains(&r) {
                c = c.lerp(srgb(0.12, 0.11, 0.09), 0.8);
            }
            c *= 1.0 - occlusion[j * row + i];
            g.color = [c.x, c.y, c.z, 1.0];
            g.push(p.extend(0.0).xzy(), Vec3::Y, p / 9.0);
        }
    }
    for j in 0..n {
        for i in 0..n {
            let a = (j * row + i) as u32;
            g.quad(a, a + 1, a + row as u32 + 1, a + row as u32, Vec3::Y);
        }
    }
    g.into_mesh()
}

fn detail_color(b: Biome, p: Vec2, seed: u32, sidewalk: bool) -> Vec3 {
    let n1 = value_noise(p, 23.0, seed);
    let n2 = value_noise(p, 6.5, seed.wrapping_add(1));
    let n3 = value_noise(p, 61.0, seed.wrapping_add(2));
    match b {
        Biome::Loop => {
            let r = p.length();
            if r < PLAZA_RADIUS {
                // Blue granite plaza stone with large-scale mottling.
                let granite = srgb(0.30, 0.33, 0.42).lerp(srgb(0.42, 0.46, 0.56), n1);
                granite.lerp(srgb(0.22, 0.24, 0.31), n3 * 0.55) * (0.92 + 0.12 * n2)
            } else if sidewalk {
                srgb(0.30, 0.31, 0.36) * (0.9 + 0.15 * n2)
            } else {
                // Slate blue asphalt with faint tonal variation.
                srgb(0.21, 0.235, 0.29) * (0.82 + 0.3 * n1 + 0.1 * n2)
            }
        }
        Biome::Forest => {
            // Dark petrol moss lifting to yellow-green fern, with burnt leaf litter patches.
            let moss = srgb(0.05, 0.16, 0.15).lerp(srgb(0.13, 0.30, 0.20), n1);
            let fern = srgb(0.42, 0.50, 0.13);
            let c = moss.lerp(fern, ((n3 - 0.45) * 2.2).clamp(0.0, 1.0) * 0.7);
            c.lerp(srgb(0.32, 0.17, 0.07), ((n2 - 0.66) * 4.0).clamp(0.0, 1.0) * 0.8)
        }
        Biome::Snow => {
            let c = srgb(0.72, 0.80, 0.89).lerp(srgb(0.94, 0.96, 0.99), n1);
            let ice = srgb(0.45, 0.80, 0.82);
            c.lerp(ice, ((n2 - 0.66) * 3.5).clamp(0.0, 1.0) * 0.8)
        }
        Biome::Desert => {
            // Terracotta lowlands rippling up to pale honey drifts.
            let band = ((p.x * 0.55 + p.y * 0.25) / 7.0 + n1 * 5.0).sin() * 0.5 + 0.5;
            let c = srgb(0.58, 0.30, 0.16).lerp(srgb(0.87, 0.74, 0.50), band * 0.6 + n2 * 0.4);
            c.lerp(srgb(0.50, 0.24, 0.12), n3 * 0.3)
        }
        Biome::Wasteland => {
            // Charcoal ash veined with rusty oxide.
            let c = srgb(0.14, 0.13, 0.13).lerp(srgb(0.26, 0.25, 0.25), n1);
            let scorch = ((n2 - 0.7) * 3.0).clamp(0.0, 1.0);
            let rust = ((n3 - 0.55) * 2.8).clamp(0.0, 1.0);
            c.lerp(srgb(0.07, 0.06, 0.06), scorch).lerp(srgb(0.45, 0.20, 0.08), rust * 0.65)
        }
    }
}
