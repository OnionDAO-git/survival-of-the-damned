use bevy::prelude::*;

use crate::consts::*;
use crate::rng::SplitMix64;

mod prefabs;
mod settlements;
pub use settlements::PrefabPlacement;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Biome {
    Loop,
    Snow,
    Desert,
    Forest,
    Wasteland,
}

/// Visual/semantic tag used by the client renderer to pick meshes and materials.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ObstacleKind {
    Skyscraper,
    Spire,
    Bridge,
    Wall,
    Tree,
    Pine,
    Rock,
    Column,
    Temple,
    IceBlock,
    Dome,
    Radome,
    Palm,
    Pyramid,
    Sphinx,
    Ruin,
    Car,
    Bunker,
    Crate,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// Axis-aligned box. `center.y == half.y` for boxes resting on the ground.
    Box { center: Vec3, half: Vec3 },
    /// Vertical cylinder standing on the ground (base y = 0).
    Cylinder { center: Vec2, radius: f32, height: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Obstacle {
    pub shape: Shape,
    pub kind: ObstacleKind,
    pub biome: Biome,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Landmark {
    pub name: &'static str,
    pub pos: Vec2,
    pub biome: Biome,
}

/// Deterministic procedural arena. Generated identically on client and server from `seed`.
#[derive(Resource, Clone, Debug)]
pub struct WorldMap {
    pub seed: u64,
    pub obstacles: Vec<Obstacle>,
    pub landmarks: Vec<Landmark>,
    /// First generated wasteland crater; kept outside the normal random loot anchor pool.
    pub ground_zero: Vec2,
    pub prefabs: Vec<PrefabPlacement>,
    /// Collision proxies rendered via `prefabs`, not standalone obstacles.
    pub prefab_obstacles: std::ops::Range<usize>,
    /// Uniform `GRID_CELL` XZ grid of obstacle indices. Layout is private to the sim.
    pub(crate) grid: ObstacleGrid,
}

pub const GRID_CELL: f32 = 20.0;

#[derive(Clone, Debug, Default)]
pub(crate) struct ObstacleGrid {
    pub(crate) cells: Vec<Vec<u32>>,
    pub(crate) dim: usize,
}

impl ObstacleGrid {
    fn new() -> Self {
        let dim = ((2.0 * MAP_HALF) / GRID_CELL).ceil() as usize;
        Self { cells: vec![Vec::new(); dim * dim], dim }
    }

    /// Grid cell coordinate (clamped) for a world-space X or Z coordinate.
    pub(crate) fn coord(&self, v: f32) -> usize {
        let c = ((v + MAP_HALF) / GRID_CELL).floor();
        if c.is_nan() || c < 0.0 {
            0
        } else {
            (c as usize).min(self.dim.saturating_sub(1))
        }
    }

    pub(crate) fn cell(&self, ix: usize, iz: usize) -> &[u32] {
        &self.cells[iz * self.dim + ix]
    }

    fn insert(&mut self, idx: u32, min: Vec2, max: Vec2) {
        let (x0, x1) = (self.coord(min.x), self.coord(max.x));
        let (z0, z1) = (self.coord(min.y), self.coord(max.y));
        for iz in z0..=z1 {
            for ix in x0..=x1 {
                self.cells[iz * self.dim + ix].push(idx);
            }
        }
    }
}

impl Shape {
    /// XZ bounding rectangle of the footprint (min, max) where `.y` is world Z.
    pub fn footprint_aabb(&self) -> (Vec2, Vec2) {
        match *self {
            Shape::Box { center, half } => {
                let c = Vec2::new(center.x, center.z);
                let h = Vec2::new(half.x, half.z);
                (c - h, c + h)
            }
            Shape::Cylinder { center, radius, .. } => {
                (center - Vec2::splat(radius), center + Vec2::splat(radius))
            }
        }
    }

    /// Distance from `p` (XZ) to the footprint; 0 when inside.
    pub fn footprint_distance(&self, p: Vec2) -> f32 {
        match *self {
            Shape::Box { .. } => {
                let (mn, mx) = self.footprint_aabb();
                rect_distance(mn, mx, p)
            }
            Shape::Cylinder { center, radius, .. } => (p.distance(center) - radius).max(0.0),
        }
    }

    /// Vertical extent (min_y, max_y).
    pub fn y_range(&self) -> (f32, f32) {
        match *self {
            Shape::Box { center, half } => (center.y - half.y, center.y + half.y),
            Shape::Cylinder { height, .. } => (0.0, height),
        }
    }

    /// (min, max) distance of the footprint from the world origin.
    pub fn radial_range(&self) -> (f32, f32) {
        match *self {
            Shape::Box { .. } => {
                let (mn, mx) = self.footprint_aabb();
                let far = Vec2::new(mn.x.abs().max(mx.x.abs()), mn.y.abs().max(mx.y.abs()));
                (rect_distance(mn, mx, Vec2::ZERO), far.length())
            }
            Shape::Cylinder { center, radius, .. } => {
                let d = center.length();
                ((d - radius).max(0.0), d + radius)
            }
        }
    }

    /// True if the two footprints come closer than `margin`.
    pub fn footprints_overlap(&self, other: &Shape, margin: f32) -> bool {
        match (*self, *other) {
            (Shape::Cylinder { center: a, radius: ra, .. }, Shape::Cylinder { center: b, radius: rb, .. }) => {
                a.distance(b) < ra + rb + margin
            }
            (Shape::Cylinder { center, radius, .. }, b @ Shape::Box { .. })
            | (b @ Shape::Box { .. }, Shape::Cylinder { center, radius, .. }) => {
                b.footprint_distance(center) < radius + margin
            }
            (a @ Shape::Box { .. }, b @ Shape::Box { .. }) => {
                let (amn, amx) = a.footprint_aabb();
                let (bmn, bmx) = b.footprint_aabb();
                amn.x < bmx.x + margin
                    && bmn.x < amx.x + margin
                    && amn.y < bmx.y + margin
                    && bmn.y < amx.y + margin
            }
        }
    }
}

fn rect_distance(mn: Vec2, mx: Vec2, p: Vec2) -> f32 {
    let q = p.clamp(mn, mx);
    p.distance(q)
}

fn rects_overlap(amn: Vec2, amx: Vec2, bmn: Vec2, bmx: Vec2) -> bool {
    amn.x < bmx.x && bmn.x < amx.x && amn.y < bmx.y && bmn.y < amx.y
}

/// True if a circle of `radius` at `p` touches the blocking part of the river.
pub fn river_blocks_circle(p: Vec2, radius: f32) -> bool {
    let r = p.length();
    if r < RIVER_INNER - radius || r > RIVER_OUTER + radius {
        return false;
    }
    let on_deck = p.x.abs() <= BRIDGE_HALF_WIDTH - radius || p.y.abs() <= BRIDGE_HALF_WIDTH - radius;
    !on_deck
}

/// Deterministic sin/cos using only IEEE-exact arithmetic (no platform libm), so map generation is
/// bit-identical on native and wasm.
pub fn det_sin_cos(angle: f32) -> (f32, f32) {
    const TAU: f64 = std::f64::consts::TAU;
    let a = angle as f64;
    let x = a - (a / TAU).round() * TAU;
    let x2 = x * x;
    // Taylor series to x^21 (|x| <= pi): error far below f32 precision.
    let mut s = 0.0f64;
    let mut c = 0.0f64;
    let mut ts = x;
    let mut tc = 1.0f64;
    for n in 0..11 {
        s += ts;
        c += tc;
        let k = (2 * n + 2) as f64;
        ts *= -x2 / (k * (k + 1.0));
        tc *= -x2 / ((k - 1.0) * k);
    }
    (s as f32, c as f32)
}

/// Half-width of the kept-clear avenues along the axes (Loop avenues + bridge approaches).
const AVENUE_HALF: f32 = 7.0;
/// Outer extent of the kept-clear axis corridors.
const AVENUE_REACH: f32 = 157.0;
/// Skyscrapers must lie fully inside this radius.
const CITY_RADIUS: f32 = 66.0;

struct Builder {
    obstacles: Vec<Obstacle>,
    grid: ObstacleGrid,
    keepouts: Vec<(Vec2, f32)>,
}

impl Builder {
    fn force(&mut self, shape: Shape, kind: ObstacleKind) {
        let (mn, mx) = shape.footprint_aabb();
        let c = (mn + mx) * 0.5;
        let idx = self.obstacles.len() as u32;
        self.obstacles.push(Obstacle { shape, kind, biome: biome_at(c) });
        self.grid.insert(idx, mn, mx);
    }

    fn fits(&self, shape: &Shape, margin: f32) -> bool {
        let (mn, mx) = shape.footprint_aabb();
        let lim = MAP_HALF - 1.0;
        if mn.x < -lim || mn.y < -lim || mx.x > lim || mx.y > lim {
            return false;
        }
        let (rmin, rmax) = shape.radial_range();
        if !(rmax < RIVER_INNER - 1.0 || rmin > RIVER_OUTER + 1.0) {
            return false;
        }
        if rmin < PLAZA_RADIUS + 1.0 {
            return false;
        }
        let a = Vec2::new(AVENUE_HALF, AVENUE_REACH);
        let b = Vec2::new(AVENUE_REACH, AVENUE_HALF);
        if rects_overlap(mn, mx, -a, a) || rects_overlap(mn, mx, -b, b) {
            return false;
        }
        if settlements::on_cross_street(mn, mx) {
            return false;
        }
        if self.keepouts.iter().any(|(c, r)| shape.footprint_distance(*c) < *r) {
            return false;
        }
        let g = &self.grid;
        let (x0, x1) = (g.coord(mn.x - margin), g.coord(mx.x + margin));
        let (z0, z1) = (g.coord(mn.y - margin), g.coord(mx.y + margin));
        for iz in z0..=z1 {
            for ix in x0..=x1 {
                for &i in g.cell(ix, iz) {
                    if shape.footprints_overlap(&self.obstacles[i as usize].shape, margin) {
                        return false;
                    }
                }
            }
        }
        true
    }

    fn try_place(&mut self, shape: Shape, kind: ObstacleKind, margin: f32) -> bool {
        if self.fits(&shape, margin) {
            self.force(shape, kind);
            true
        } else {
            false
        }
    }
}

fn ground_box(x: f32, z: f32, hx: f32, h: f32, hz: f32) -> Shape {
    Shape::Box { center: Vec3::new(x, h * 0.5, z), half: Vec3::new(hx, h * 0.5, hz) }
}

fn cyl(x: f32, z: f32, radius: f32, height: f32) -> Shape {
    Shape::Cylinder { center: Vec2::new(x, z), radius, height }
}

/// Small cover piece (crate or short wall) at `p`.
fn cover_piece(rng: &mut SplitMix64, p: Vec2) -> (Shape, ObstacleKind) {
    if rng.chance(0.55) {
        let h = rng.range_f32(0.6, 0.9);
        (ground_box(p.x, p.y, h, 2.0 * h, h), ObstacleKind::Crate)
    } else {
        let len = rng.range_f32(1.5, 4.0);
        let height = rng.range_f32(1.6, 3.0);
        if rng.chance(0.5) {
            (ground_box(p.x, p.y, len, height, 0.25), ObstacleKind::Wall)
        } else {
            (ground_box(p.x, p.y, 0.25, height, len), ObstacleKind::Wall)
        }
    }
}

/// Uniform random point in the outer area belonging to `biome`.
fn sample_outer(rng: &mut SplitMix64, biome: Biome) -> Vec2 {
    let lim = MAP_HALF - 2.0;
    loop {
        let p = Vec2::new(rng.range_f32(-lim, lim), rng.range_f32(-lim, lim));
        if p.length() > RIVER_OUTER + 2.0 && biome_at(p) == biome {
            return p;
        }
    }
}

fn jitter(rng: &mut SplitMix64, p: Vec2, amount: f32) -> Vec2 {
    p + Vec2::new(rng.range_f32(-amount, amount), rng.range_f32(-amount, amount))
}

impl WorldMap {
    pub fn generate(seed: u64) -> Self {
        let mut rng = SplitMix64::new(seed ^ 0x0507_D3A9_u64.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let mut b = Builder { obstacles: Vec::new(), grid: ObstacleGrid::new(), keepouts: Vec::new() };
        let mut landmarks = Vec::new();

        // ---- Loop: Crown Spire ----
        b.force(cyl(0.0, 0.0, 2.0, 60.0), ObstacleKind::Spire);
        landmarks.push(Landmark { name: "Crown Spire", pos: Vec2::ZERO, biome: Biome::Loop });

        // ---- Bridge railings ----
        let mid = (RIVER_INNER + RIVER_OUTER) * 0.5;
        let half_len = (RIVER_OUTER - RIVER_INNER) * 0.5 + 0.5;
        let rail_h = 1.1;
        let rail_t = 0.15;
        for s in [-1.0f32, 1.0] {
            for side in [-1.0f32, 1.0] {
                let off = side * BRIDGE_HALF_WIDTH;
                b.force(ground_box(s * mid, off, half_len, rail_h, rail_t), ObstacleKind::Bridge);
                b.force(ground_box(off, s * mid, rail_t, rail_h, half_len), ObstacleKind::Bridge);
            }
        }

        // ---- Landmarks (forced composites) ----
        Self::build_landmarks(&mut b, &mut rng, &mut landmarks);
        let start = b.obstacles.len();
        let prefabs = settlements::build(&mut b);
        let prefab_obstacles = start..b.obstacles.len();

        // ---- Loop city ----
        let lots = [(8.0f32, 19.0f32), (27.0, 38.0), (46.0, 57.0)];
        for sx in [-1.0f32, 1.0] {
            for sz in [-1.0f32, 1.0] {
                for &(ax0, ax1) in &lots {
                    for &(az0, az1) in &lots {
                        let mut hx = rng.range_f32(4.0, 5.5);
                        let mut hz = rng.range_f32(4.0, 5.5);
                        let jx = rng.next_f32();
                        let jz = rng.next_f32();
                        let height_roll = rng.next_f32();
                        for _ in 0..6 {
                            let cx = ax0 + hx + (ax1 - ax0 - 2.0 * hx) * jx;
                            let cz = az0 + hz + (az1 - az0 - 2.0 * hz) * jz;
                            let c = Vec2::new(sx * cx, sz * cz);
                            let r = c.length();
                            let height = (80.0 - (r - 20.0) * 0.9).clamp(20.0, 80.0) * (0.55 + 0.45 * height_roll);
                            let shape = ground_box(c.x, c.y, hx, height.max(20.0), hz);
                            let (_, rmax) = shape.radial_range();
                            if rmax < CITY_RADIUS && b.try_place(shape, ObstacleKind::Skyscraper, 3.0) {
                                break;
                            }
                            hx = (hx - 0.5).max(4.0);
                            hz = (hz - 0.5).max(4.0);
                        }
                    }
                }
            }
        }
        // Street cover in the Loop.
        let mut placed = 0;
        for _ in 0..600 {
            if placed >= 26 {
                break;
            }
            let p = rng.in_disk_det(CITY_RADIUS);
            let (shape, kind) = cover_piece(&mut rng, p);
            let (_, rmax) = shape.radial_range();
            if rmax < CITY_RADIUS && b.try_place(shape, kind, 2.0) {
                placed += 1;
            }
        }

        // ---- Wasteland crater rings ----
        let mut ground_zero = Vec2::ZERO;
        for i in 0..14 {
            let c = sample_outer(&mut rng, Biome::Wasteland);
            if i == 0 { ground_zero = c; }
            let ring = rng.range_f32(5.0, 9.0);
            let n = rng.range_u32(8, 13);
            let a0 = rng.range_f32(0.0, std::f32::consts::TAU);
            for k in 0..n {
                let (s, co) = det_sin_cos(a0 + k as f32 * std::f32::consts::TAU / n as f32);
                let p = c + Vec2::new(co, s) * ring;
                let h = rng.range_f32(0.6, 1.4);
                let shape = ground_box(p.x, p.y, rng.range_f32(0.7, 1.3), 2.0 * h, rng.range_f32(0.7, 1.3));
                b.try_place(shape, ObstacleKind::Rock, 0.6);
            }
        }

        // ---- Outer biome scatter ----
        Self::scatter(&mut b, &mut rng, Biome::Forest, 1000, 9000);
        Self::scatter(&mut b, &mut rng, Biome::Snow, 340, 5000);
        Self::scatter(&mut b, &mut rng, Biome::Desert, 380, 5000);
        Self::scatter(&mut b, &mut rng, Biome::Wasteland, 380, 5000);

        WorldMap { seed, obstacles: b.obstacles, landmarks, ground_zero, prefabs, prefab_obstacles, grid: b.grid }
    }

    fn scatter(b: &mut Builder, rng: &mut SplitMix64, biome: Biome, target: usize, attempts: usize) {
        use ObstacleKind as K;
        let mut placed = 0;
        for _ in 0..attempts {
            if placed >= target {
                break;
            }
            let p = sample_outer(rng, biome);
            let (shape, kind, margin) = match biome {
                Biome::Forest => match rng.weighted(&[44, 40, 9, 7]) {
                    0 => (cyl(p.x, p.y, rng.range_f32(0.4, 0.6), rng.range_f32(8.0, 14.0)), K::Tree, 1.3),
                    1 => (cyl(p.x, p.y, rng.range_f32(0.4, 0.6), rng.range_f32(8.0, 14.0)), K::Pine, 1.3),
                    2 => {
                        let h = rng.range_f32(1.0, 2.6);
                        (ground_box(p.x, p.y, rng.range_f32(0.8, 2.0), h, rng.range_f32(0.8, 2.0)), K::Rock, 1.3)
                    }
                    _ => {
                        let (s, k) = cover_piece(rng, p);
                        (s, k, 1.5)
                    }
                },
                Biome::Snow => match rng.weighted(&[70, 10, 20]) {
                    0 => {
                        let h = rng.range_f32(1.5, 4.0);
                        (ground_box(p.x, p.y, rng.range_f32(1.0, 3.0), h, rng.range_f32(1.0, 3.0)), K::IceBlock, 2.0)
                    }
                    1 => (cyl(p.x, p.y, rng.range_f32(4.0, 6.0), 4.0), K::Dome, 3.0),
                    _ => {
                        let (s, k) = cover_piece(rng, p);
                        (s, k, 1.5)
                    }
                },
                Biome::Desert => match rng.weighted(&[55, 30, 15]) {
                    0 => (cyl(p.x, p.y, rng.range_f32(0.35, 0.5), rng.range_f32(6.0, 10.0)), K::Palm, 1.5),
                    1 => {
                        let len = rng.range_f32(1.5, 5.0);
                        let h = rng.range_f32(2.0, 4.0);
                        let s = if rng.chance(0.5) {
                            ground_box(p.x, p.y, len, h, 0.4)
                        } else {
                            ground_box(p.x, p.y, 0.4, h, len)
                        };
                        (s, K::Ruin, 2.0)
                    }
                    _ => {
                        let (s, k) = cover_piece(rng, p);
                        (s, k, 1.5)
                    }
                },
                Biome::Wasteland => match rng.weighted(&[30, 40, 30]) {
                    0 => {
                        let h = if rng.chance(0.2) { rng.range_f32(18.0, 32.0) } else { rng.range_f32(4.0, 12.0) };
                        (ground_box(p.x, p.y, rng.range_f32(3.0, 8.0), h, rng.range_f32(3.0, 8.0)), K::Ruin, 3.0)
                    }
                    1 => {
                        let s = if rng.chance(0.5) {
                            ground_box(p.x, p.y, 2.2, 1.5, 1.0)
                        } else {
                            ground_box(p.x, p.y, 1.0, 1.5, 2.2)
                        };
                        (s, K::Car, 1.5)
                    }
                    _ => {
                        let (s, k) = cover_piece(rng, p);
                        (s, k, 1.5)
                    }
                },
                Biome::Loop => unreachable!("scatter is only used for outer biomes"),
            };
            if b.try_place(shape, kind, margin) {
                placed += 1;
            }
        }
    }

    fn build_landmarks(b: &mut Builder, rng: &mut SplitMix64, landmarks: &mut Vec<Landmark>) {
        use ObstacleKind as K;

        // Forest: Sunken Doric Temple.
        let t = jitter(rng, Vec2::new(-180.0, 40.0), 8.0);
        let (thx, thz) = (12.0, 8.0);
        b.force(ground_box(t.x, t.y, thx, 1.2, thz), K::Temple);
        for i in 0..6 {
            let x = t.x - thx + 1.2 + i as f32 * (2.0 * thx - 2.4) / 5.0;
            b.force(cyl(x, t.y - thz + 1.2, 0.8, 10.0), K::Column);
            b.force(cyl(x, t.y + thz - 1.2, 0.8, 10.0), K::Column);
        }
        for i in 1..3 {
            let z = t.y - thz + 1.2 + i as f32 * (2.0 * thz - 2.4) / 3.0;
            b.force(cyl(t.x - thx + 1.2, z, 0.8, 10.0), K::Column);
            b.force(cyl(t.x + thx - 1.2, z, 0.8, 10.0), K::Column);
        }
        b.force(
            Shape::Box { center: Vec3::new(t.x, 10.5, t.y), half: Vec3::new(thx + 0.5, 0.5, thz + 0.5) },
            K::Temple,
        );
        b.keepouts.push((t, 18.0));
        landmarks.push(Landmark { name: "Sunken Doric Temple", pos: t, biome: Biome::Forest });

        // Forest: Ranger Lookout Tower (walk under the cabin between the legs).
        let l = jitter(rng, Vec2::new(-235.0, -75.0), 8.0);
        for (dx, dz) in [(-2.0, -2.0), (2.0, -2.0), (-2.0, 2.0), (2.0, 2.0)] {
            b.force(cyl(l.x + dx, l.y + dz, 0.3, 13.0), K::Column);
        }
        b.force(
            Shape::Box { center: Vec3::new(l.x, 14.5, l.y), half: Vec3::new(2.6, 1.5, 2.6) },
            K::Wall,
        );
        b.keepouts.push((l, 6.0));
        landmarks.push(Landmark { name: "Ranger Lookout Tower", pos: l, biome: Biome::Forest });

        // Snow: Arctic Radome Array.
        let r = jitter(rng, Vec2::new(40.0, -200.0), 8.0);
        for (dx, dz) in [(-16.0, 4.0), (0.0, -10.0), (16.0, 4.0)] {
            b.force(cyl(r.x + dx, r.y + dz, 6.0, 10.0), K::Radome);
        }
        let f = 30.0;
        for s in [-1.0f32, 1.0] {
            // Fence with a gate gap in the middle of each side.
            let seg = (f - 5.0) * 0.5;
            let off = 5.0 + seg;
            b.force(ground_box(r.x - off, r.y + s * f, seg, 3.0, 0.4), K::Wall);
            b.force(ground_box(r.x + off, r.y + s * f, seg, 3.0, 0.4), K::Wall);
            b.force(ground_box(r.x + s * f, r.y - off, 0.4, 3.0, seg), K::Wall);
            b.force(ground_box(r.x + s * f, r.y + off, 0.4, 3.0, seg), K::Wall);
        }
        b.keepouts.push((r, 34.0));
        landmarks.push(Landmark { name: "Arctic Radome Array", pos: r, biome: Biome::Snow });

        // Desert: Great Pyramid (5 stacked steps, 40 m base).
        let p = jitter(rng, Vec2::new(-45.0, 205.0), 8.0);
        for i in 0..5 {
            let h = 20.0 - 3.5 * i as f32;
            b.force(
                Shape::Box { center: Vec3::new(p.x, 2.0 + 4.0 * i as f32, p.y), half: Vec3::new(h, 2.0, h) },
                K::Pyramid,
            );
        }
        b.keepouts.push((p, 26.0));
        landmarks.push(Landmark { name: "Great Pyramid", pos: p, biome: Biome::Desert });

        // Desert: Guardian Sphinx (body + raised head, facing north).
        let s = jitter(rng, Vec2::new(25.0, 160.0), 6.0);
        b.force(ground_box(s.x, s.y, 3.0, 7.0, 8.0), K::Sphinx);
        b.force(ground_box(s.x - 2.0, s.y - 10.0, 0.8, 1.6, 2.0), K::Sphinx);
        b.force(ground_box(s.x + 2.0, s.y - 10.0, 0.8, 1.6, 2.0), K::Sphinx);
        b.force(
            Shape::Box { center: Vec3::new(s.x, 9.0, s.y - 6.0), half: Vec3::new(2.0, 2.0, 2.0) },
            K::Sphinx,
        );
        b.keepouts.push((s, 14.0));
        landmarks.push(Landmark { name: "Guardian Sphinx", pos: s, biome: Biome::Desert });

        // Wasteland: Sector-4 Fallout Bunker.
        let k = jitter(rng, Vec2::new(200.0, -50.0), 8.0);
        b.force(ground_box(k.x, k.y, 9.0, 5.0, 6.0), K::Bunker);
        b.force(ground_box(k.x, k.y - 7.5, 2.5, 3.0, 1.5), K::Bunker);
        b.force(ground_box(k.x - 6.0, k.y + 3.0, 0.8, 7.0, 0.8), K::Bunker);
        b.force(ground_box(k.x + 6.0, k.y + 3.0, 0.8, 7.0, 0.8), K::Bunker);
        // Sandbag walls guarding the entrance.
        b.force(ground_box(k.x - 6.0, k.y - 13.0, 3.0, 1.3, 0.5), K::Wall);
        b.force(ground_box(k.x + 6.0, k.y - 13.0, 3.0, 1.3, 0.5), K::Wall);
        b.force(ground_box(k.x - 13.0, k.y, 0.5, 1.3, 4.0), K::Wall);
        b.force(ground_box(k.x + 13.0, k.y, 0.5, 1.3, 4.0), K::Wall);
        b.keepouts.push((k, 18.0));
        landmarks.push(Landmark { name: "Sector-4 Fallout Bunker", pos: k, biome: Biome::Wasteland });
    }

    /// Builds a map from an explicit obstacle list (tests, tools). The grid is built from scratch.
    pub fn from_obstacles(seed: u64, obstacles: Vec<Obstacle>, landmarks: Vec<Landmark>) -> Self {
        let mut grid = ObstacleGrid::new();
        for (i, o) in obstacles.iter().enumerate() {
            let (mn, mx) = o.shape.footprint_aabb();
            grid.insert(i as u32, mn, mx);
        }
        WorldMap { seed, obstacles, landmarks, ground_zero: Vec2::ZERO, prefabs: Vec::new(), prefab_obstacles: 0..0, grid }
    }

    /// Indices of obstacles whose XZ footprint may overlap the circle (from the grid, may include
    /// false positives, never false negatives).
    pub fn obstacles_near(&self, center: Vec2, radius: f32) -> Vec<usize> {
        let g = &self.grid;
        let mut out = Vec::new();
        if g.dim == 0 {
            return out;
        }
        let (x0, x1) = (g.coord(center.x - radius), g.coord(center.x + radius));
        let (z0, z1) = (g.coord(center.y - radius), g.coord(center.y + radius));
        for iz in z0..=z1 {
            for ix in x0..=x1 {
                out.extend(g.cell(ix, iz).iter().map(|&i| i as usize));
            }
        }
        if (x1 > x0) || (z1 > z0) {
            out.sort_unstable();
            out.dedup();
        }
        out
    }

    /// Random walkable spot satisfying `filter`, never overlapping obstacles, river or walls
    /// (PLAYER_RADIUS + margin).
    pub fn find_open_spot(&self, rng: &mut SplitMix64, filter: impl Fn(Vec2) -> bool) -> Vec2 {
        let clear = PLAYER_RADIUS + 0.5;
        let lim = MAP_HALF - 1.0 - clear;
        for _ in 0..10_000 {
            let p = Vec2::new(rng.range_f32(-lim, lim), rng.range_f32(-lim, lim));
            if self.is_open_spot(p, clear) && filter(p) {
                return p;
            }
        }
        panic!("WorldMap::find_open_spot: no open spot satisfying the filter after 10000 tries (seed {})", self.seed);
    }

    /// True if a circle of `clear` at `p` is inside the walls, off the river and clear of every
    /// obstacle footprint.
    pub fn is_open_spot(&self, p: Vec2, clear: f32) -> bool {
        let lim = MAP_HALF - clear;
        if p.x.abs() > lim || p.y.abs() > lim || river_blocks_circle(p, clear) {
            return false;
        }
        self.obstacles_near(p, clear)
            .into_iter()
            .all(|i| self.obstacles[i].shape.footprint_distance(p) >= clear)
    }
}

trait DetDisk {
    fn in_disk_det(&mut self, radius: f32) -> Vec2;
}

impl DetDisk for SplitMix64 {
    /// Like `in_disk` but via rejection sampling (no libm trig).
    fn in_disk_det(&mut self, radius: f32) -> Vec2 {
        loop {
            let p = Vec2::new(self.range_f32(-1.0, 1.0), self.range_f32(-1.0, 1.0));
            if p.length_squared() <= 1.0 {
                return p * radius;
            }
        }
    }
}

/// Loop for r < LOOP_RADIUS, otherwise the biome of the dominant axis:
/// -Z Snow (north), +Z Desert (south), -X Forest (west), +X Wasteland (east).
pub fn biome_at(p: Vec2) -> Biome {
    if p.length() < LOOP_RADIUS {
        Biome::Loop
    } else if p.y.abs() >= p.x.abs() {
        if p.y < 0.0 { Biome::Snow } else { Biome::Desert }
    } else if p.x < 0.0 {
        Biome::Forest
    } else {
        Biome::Wasteland
    }
}

/// True where the river ring blocks walking (bridges along the ±X/±Z axes are walkable).
pub fn in_river(p: Vec2) -> bool {
    let r = p.length();
    let on_bridge = p.x.abs() <= BRIDGE_HALF_WIDTH || p.y.abs() <= BRIDGE_HALF_WIDTH;
    (RIVER_INNER..=RIVER_OUTER).contains(&r) && !on_bridge
}
