//! Procedural ground-surface detail: tiling grain texture, painted street markings,
//! the ring-canal water mesh and per-biome ground clutter (grass, sastrugi, shale...).

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::image::ImageFilterMode;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use sotd_shared::consts::*;
use sotd_shared::map::{Biome, WorldMap, biome_at};
use sotd_shared::rng::SplitMix64;

use super::geo::Geo;
use super::kit::make_image;
use super::palette::{hash2, srgb};

/// Precomputed periodic bilinear value-noise octave over a power-of-two lattice.
struct GrainOctave {
    cells: usize,
    grid: Vec<f32>,
    samples: [(usize, usize, f32); 256],
}

impl GrainOctave {
    fn new(cells: usize) -> Self {
        debug_assert!(cells.is_power_of_two());
        let mut grid = Vec::with_capacity(cells * cells);
        for ay in 0..cells {
            for ax in 0..cells {
                grid.push(hash2(ax as i32, ay as i32, 77));
            }
        }
        let mask = cells - 1;
        let scale = cells as f32 / 256.0;
        let samples = std::array::from_fn(|i| {
            let f = i as f32 * scale;
            let idx = f.floor() as usize;
            let t = f - idx as f32;
            let s = t * t * (3.0 - 2.0 * t);
            (idx & mask, (idx + 1) & mask, s)
        });
        Self { cells, grid, samples }
    }

    #[inline]
    fn row(&self, y: usize) -> (&[f32], &[f32], f32) {
        let (iy0, iy1, sy) = self.samples[y];
        let r0 = iy0 * self.cells;
        let r1 = iy1 * self.cells;
        (&self.grid[r0..r0 + self.cells], &self.grid[r1..r1 + self.cells], sy)
    }

    #[inline]
    fn sample_row(&self, row0: &[f32], row1: &[f32], sy: f32, x: usize) -> f32 {
        let (ix0, ix1, sx) = self.samples[x];
        let a = row0[ix0];
        let b = row0[ix1];
        let c = row1[ix0];
        let d = row1[ix1];
        let top = a + (b - a) * sx;
        let bot = c + (d - c) * sx;
        top + (bot - top) * sy
    }
}

/// Seamless tiling grayscale grain (asphalt/stone micro-texture), tiles every 9 m on the ground.
pub(super) fn grain() -> Image {
    let n = 256usize;
    let oct_a = GrainOctave::new(4);
    let oct_b = GrainOctave::new(16);
    let oct_c = GrainOctave::new(64);
    let oct_d = GrainOctave::new(128);

    let mut data = Vec::with_capacity(n * n * 4);
    for y in 0..n {
        let (a0, a1, asy) = oct_a.row(y);
        let (b0, b1, bsy) = oct_b.row(y);
        let (c0, c1, csy) = oct_c.row(y);
        let (d0, d1, dsy) = oct_d.row(y);
        for x in 0..n {
            let a = oct_a.sample_row(a0, a1, asy, x);
            let b = oct_b.sample_row(b0, b1, bsy, x);
            let c = oct_c.sample_row(c0, c1, csy, x);
            let d = oct_d.sample_row(d0, d1, dsy, x);
            let v = (192. + 32. * a + 23. * b + 25. * c + 14. * d - if c < 0.18 { 22. } else { 0. }).min(255.) as u8;
            data.extend_from_slice(&[v, v, v, 255]);
        }
    }
    make_image(n as u32, n as u32, data, ImageFilterMode::Linear)
}

// ---------- pre-allocated vertex-colored mesh builder ----------

const BOX_FACES: [(Vec3, Vec3, Vec3); 6] = [
    (Vec3::X, Vec3::NEG_Z, Vec3::Y),
    (Vec3::NEG_X, Vec3::Z, Vec3::Y),
    (Vec3::Z, Vec3::X, Vec3::Y),
    (Vec3::NEG_Z, Vec3::NEG_X, Vec3::Y),
    (Vec3::Y, Vec3::X, Vec3::NEG_Z),
    (Vec3::NEG_Y, Vec3::X, Vec3::Z),
];

const QUAD_SIGNS: [(f32, f32); 4] = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];

struct ColorMesh {
    pos: Vec<[f32; 3]>,
    nrm: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
    color: [f32; 4],
}

impl ColorMesh {
    fn with_capacity(verts: usize, indices: usize) -> Self {
        Self {
            pos: Vec::with_capacity(verts),
            nrm: Vec::with_capacity(verts),
            uv: Vec::with_capacity(verts),
            col: Vec::with_capacity(verts),
            idx: Vec::with_capacity(indices),
            color: [1.0; 4],
        }
    }

    fn empty() -> Self {
        Self {
            pos: Vec::new(),
            nrm: Vec::new(),
            uv: Vec::new(),
            col: Vec::new(),
            idx: Vec::new(),
            color: [1.0; 4],
        }
    }

    #[inline]
    fn ensure_capacity(&mut self, verts: usize, indices: usize) {
        if self.pos.capacity() == 0 {
            self.pos.reserve(verts);
            self.nrm.reserve(verts);
            self.uv.reserve(verts);
            self.col.reserve(verts);
            self.idx.reserve(indices);
        }
    }

    #[inline]
    fn is_empty(&self) -> bool {
        self.idx.is_empty()
    }

    fn into_mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nrm)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
            .with_inserted_indices(Indices::U32(self.idx))
    }
}

trait ColorSink {
    fn ensure_capacity(&mut self, _verts: usize, _indices: usize) {}
    fn set_color(&mut self, c: [f32; 4]);
    fn push(&mut self, p: Vec3, n: Vec3, uv: Vec2) -> u32;
    fn tri(&mut self, a: u32, b: u32, c: u32, n: Vec3);
    fn tri_known(&mut self, a: u32, b: u32, c: u32, n: Vec3);
    fn tri_double_sided(&mut self, a: u32, b: u32, c: u32, n: Vec3);
    fn quad_known(&mut self, a: u32, b: u32, c: u32, d: u32, n: Vec3);
    fn add_box(&mut self, center: Vec3, half: Vec3);
    fn add_box_rot(&mut self, center: Vec3, half: Vec3, rot: Quat, world_uv: bool);
    fn add_annulus(&mut self, center: Vec3, r_in: f32, r_out: f32, segs: u32);
}

impl ColorSink for ColorMesh {
    #[inline]
    fn ensure_capacity(&mut self, verts: usize, indices: usize) {
        ColorMesh::ensure_capacity(self, verts, indices);
    }

    #[inline]
    fn set_color(&mut self, c: [f32; 4]) {
        self.color = c;
    }

    #[inline]
    fn push(&mut self, p: Vec3, n: Vec3, uv: Vec2) -> u32 {
        let i = self.pos.len() as u32;
        self.pos.push(p.to_array());
        self.nrm.push(n.to_array());
        self.uv.push(uv.to_array());
        self.col.push(self.color);
        i
    }

    #[inline]
    fn tri(&mut self, a: u32, b: u32, c: u32, n: Vec3) {
        let pa = Vec3::from(self.pos[a as usize]);
        let pb = Vec3::from(self.pos[b as usize]);
        let pc = Vec3::from(self.pos[c as usize]);
        let face = (pb - pa).cross(pc - pa);
        if face.length_squared() < 1e-12 {
            return;
        }
        if face.dot(n) >= 0.0 {
            self.idx.extend_from_slice(&[a, b, c]);
        } else {
            self.idx.extend_from_slice(&[a, c, b]);
        }
    }

    #[inline]
    fn tri_known(&mut self, a: u32, b: u32, c: u32, _n: Vec3) {
        self.idx.extend_from_slice(&[a, b, c]);
    }

    #[inline]
    fn tri_double_sided(&mut self, a: u32, b: u32, c: u32, _n: Vec3) {
        self.idx.extend_from_slice(&[a, b, c, a, c, b]);
    }

    #[inline]
    fn quad_known(&mut self, a: u32, b: u32, c: u32, d: u32, _n: Vec3) {
        self.idx.extend_from_slice(&[a, b, c, a, c, d]);
    }

    fn add_box(&mut self, center: Vec3, half: Vec3) {
        let color = self.color;
        for (n, u, v) in BOX_FACES {
            let (hn, hu, hv) = (n.dot(half).abs(), u.dot(half).abs(), v.dot(half).abs());
            let base = self.pos.len() as u32;
            let face_center = center + n * hn;
            let na = n.to_array();
            for (su, sv) in QUAD_SIGNS {
                let p = face_center + u * (hu * su) + v * (hv * sv);
                self.pos.push(p.to_array());
                self.nrm.push(na);
                self.uv.push([p.dot(u), -p.dot(v)]);
                self.col.push(color);
            }
            self.idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }

    fn add_box_rot(&mut self, center: Vec3, half: Vec3, rot: Quat, world_uv: bool) {
        let color = self.color;
        for (n, u, v) in BOX_FACES {
            let (hn, hu, hv) = (n.dot(half).abs(), u.dot(half).abs(), v.dot(half).abs());
            let wn = rot * n;
            let wu = rot * u;
            let wv = rot * v;
            let face_center = center + wn * hn;
            let na = wn.to_array();
            let base = self.pos.len() as u32;
            for (su, sv) in QUAD_SIGNS {
                let p = face_center + wu * (hu * su) + wv * (hv * sv);
                let uv = if world_uv {
                    [p.dot(wu), -p.dot(wv)]
                } else {
                    [(su + 1.0) * 0.5, (1.0 - sv) * 0.5]
                };
                self.pos.push(p.to_array());
                self.nrm.push(na);
                self.uv.push(uv);
                self.col.push(color);
            }
            self.idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }

    fn add_annulus(&mut self, center: Vec3, r_in: f32, r_out: f32, segs: u32) {
        let start = self.pos.len() as u32;
        let color = self.color;
        let inv = TAU / segs as f32;
        for i in 0..=segs {
            let (sa, ca) = (i as f32 * inv).sin_cos();
            let d = Vec3::new(ca, 0.0, sa);
            let pi = center + d * r_in;
            let po = center + d * r_out;
            self.pos.push(pi.to_array());
            self.nrm.push([0.0, 1.0, 0.0]);
            self.uv.push([pi.x, pi.z]);
            self.col.push(color);
            self.pos.push(po.to_array());
            self.nrm.push([0.0, 1.0, 0.0]);
            self.uv.push([po.x, po.z]);
            self.col.push(color);
        }
        for i in 0..segs {
            let k = start + i * 2;
            self.idx.extend_from_slice(&[k, k + 3, k + 1, k, k + 2, k + 3]);
        }
    }
}

impl ColorSink for Geo {
    #[inline]
    fn set_color(&mut self, c: [f32; 4]) {
        self.color = c;
    }

    #[inline]
    fn push(&mut self, p: Vec3, n: Vec3, uv: Vec2) -> u32 {
        Geo::push(self, p, n, uv)
    }

    #[inline]
    fn tri(&mut self, a: u32, b: u32, c: u32, n: Vec3) {
        Geo::tri(self, a, b, c, n);
    }

    #[inline]
    fn tri_known(&mut self, a: u32, b: u32, c: u32, n: Vec3) {
        Geo::tri(self, a, b, c, n);
    }

    #[inline]
    fn tri_double_sided(&mut self, a: u32, b: u32, c: u32, n: Vec3) {
        Geo::tri(self, a, b, c, n);
        Geo::tri(self, a, b, c, -n);
    }

    #[inline]
    fn quad_known(&mut self, a: u32, b: u32, c: u32, d: u32, n: Vec3) {
        Geo::quad(self, a, b, c, d, n);
    }

    #[inline]
    fn add_box(&mut self, center: Vec3, half: Vec3) {
        Geo::add_box(self, center, half);
    }

    #[inline]
    fn add_box_rot(&mut self, center: Vec3, half: Vec3, rot: Quat, world_uv: bool) {
        Geo::add_box_rot(self, center, half, rot, world_uv);
    }

    #[inline]
    fn add_annulus(&mut self, center: Vec3, r_in: f32, r_out: f32, segs: u32) {
        Geo::add_annulus(self, center, r_in, r_out, segs);
    }
}

// ---------- streets: plaza compass rose + painted road markings ----------

#[inline]
fn paint<S: ColorSink>(g: &mut S, c: Vec3) {
    g.set_color([c.x, c.y, c.z, 1.0]);
}

fn build_streets<S: ColorSink>(g: &mut S) {
    let brass = srgb(0.66, 0.50, 0.22);
    let brass_dark = srgb(0.45, 0.33, 0.14);
    let ivory = srgb(0.80, 0.76, 0.64);
    let ochre = srgb(0.72, 0.55, 0.16);
    let offwhite = srgb(0.78, 0.78, 0.72);
    let hazard_y = srgb(0.85, 0.62, 0.08);
    let hazard_d = srgb(0.10, 0.10, 0.11);

    // ---- compass plaza ----
    // Inlaid brass rings.
    for (k, (r, w)) in [(5.2f32, 0.10f32), (5.55, 0.14), (14.5, 0.18), (15.1, 0.22)].into_iter().enumerate() {
        paint(g, if k % 2 == 0 { brass } else { brass_dark });
        g.add_annulus(Vec3::Y * (0.020 + k as f32 * 0.004), r - w * 0.5, r + w * 0.5, 128);
    }
    // 64 radial graduations between the rings; every 4th is longer.
    for k in 0..64u32 {
        let a = k as f32 / 64.0 * TAU;
        let long = k % 4 == 0;
        let len = if long { 2.1 } else { 1.1 };
        let rc = 10.0;
        let (sa, ca) = a.sin_cos();
        let dir = Vec3::new(ca, 0.0, sa);
        paint(g, if long { brass } else { brass_dark });
        let rot = Quat::from_rotation_y(FRAC_PI_2 - a);
        g.add_box_rot(dir * rc + Vec3::Y * 0.037, Vec3::new(0.045, 0.012, len * 0.5), rot, false);
    }
    // Four long tapered cardinal compass diamonds, two-tone brass/ivory split along the axis.
    for card in 0..4u32 {
        let a = card as f32 * FRAC_PI_2;
        let (sa, ca) = a.sin_cos();
        let u = Vec3::new(ca, 0.0, sa);
        let v = Vec3::new(-u.z, 0.0, u.x);
        let y = 0.044 + card as f32 * 0.004;
        let inner = u * 2.1 + Vec3::Y * y;
        let tip = u * 13.7 + Vec3::Y * y;
        let mid = u * 4.6 + Vec3::Y * y;
        let l = mid + v * 0.62;
        let r = mid - v * 0.62;
        for (side, col) in [(l, brass), (r, ivory)] {
            paint(g, col);
            let ia = g.push(inner, Vec3::Y, Vec2::ZERO);
            let ib = g.push(side, Vec3::Y, Vec2::ZERO);
            let ic = g.push(tip, Vec3::Y, Vec2::ZERO);
            g.tri(ia, ib, ic, Vec3::Y);
        }
        // Small brass tail triangle behind the center for the classic rose look.
        paint(g, brass_dark);
        let back = -u * 1.4 + Vec3::Y * y;
        let bl = (-u * 3.2) + v * 0.34 + Vec3::Y * y;
        let br = (-u * 3.2) - v * 0.34 + Vec3::Y * y;
        let ia = g.push(back, Vec3::Y, Vec2::ZERO);
        let ib = g.push(bl, Vec3::Y, Vec2::ZERO);
        let ic = g.push(br, Vec3::Y, Vec2::ZERO);
        g.tri(ia, ib, ic, Vec3::Y);
    }

    // ---- bridges ----
    for (dir, side) in [(Vec3::X, Vec3::Z), (Vec3::NEG_X, Vec3::Z), (Vec3::Z, Vec3::X), (Vec3::NEG_Z, Vec3::X)] {
        // On the bridge deck (top at y = 0.1): continue center dashes + edge paint at y .11,
        // hazard stripes at both ends, rail post caps along the edges.
        for r in [73.5f32, 78.5] {
            paint(g, ochre * 0.9);
            let half = dir.abs() * 1.35 + side * 0.08 + Vec3::Y * 0.012;
            g.add_box(dir * r + Vec3::Y * 0.112, half);
        }
        for s in [-1.0f32, 1.0] {
            paint(g, offwhite * 0.8);
            let half = dir.abs() * 8.0 + side * 0.07 + Vec3::Y * 0.012;
            g.add_box(dir * 76.0 + side * (4.3 * s) + Vec3::Y * 0.111, half);
            // Rail posts + slightly larger caps.
            let mut r = 69.0f32;
            while r <= 83.5 {
                paint(g, hazard_d);
                let post = dir.abs() * 0.05 + side * 0.18 + Vec3::Y * 0.48;
                g.add_box(dir * r + side * (5.0 * s) + Vec3::Y * 0.58, post);
                paint(g, brass);
                let cap = dir.abs() * 0.09 + side * 0.19 + Vec3::Y * 0.05;
                g.add_box(dir * r + side * (5.0 * s) + Vec3::Y * 1.06, cap);
                r += 3.0;
            }
        }
        // Hazard stripes band across the deck ends (alternating amber/dark diagonal-ish teeth).
        for end in [68.6f32, 83.4] {
            let mut w = -4.6f32;
            let mut flip = false;
            while w <= 4.6 {
                paint(g, if flip { hazard_y } else { hazard_d });
                flip = !flip;
                let half = dir.abs() * 0.5 + side * 0.45 + Vec3::Y * 0.012;
                g.add_box(dir * end + side * w + Vec3::Y * 0.113, half);
                w += 0.9;
            }
        }
    }
}

/// Brass/ivory compass rose on the plaza and lane paint on the four bridge decks.
/// The city-road prefabs supply their own markings between the plaza and bridges.
#[allow(dead_code)]
pub(super) fn streets() -> Geo {
    let mut g = Geo::with_colors();
    build_streets(&mut g);
    g
}

/// Pre-allocated `Mesh` equivalent of `streets()`, avoiding repeated buffer growth.
pub(super) fn streets_mesh() -> Option<Mesh> {
    // 4 annuli (1032v/3072i) + 64 ticks (1536v/2304i) + 4 roses (36v/36i) + 184 bridge boxes (4416v/6624i)
    let mut g = ColorMesh::with_capacity(7_168, 12_288);
    build_streets(&mut g);
    (!g.is_empty()).then(|| g.into_mesh())
}

// ---------- canal water ----------

fn build_canal<S: ColorSink>(g: &mut S) {
    let segs = 256u32;
    let bands = 6u32;
    let r_in = RIVER_INNER - 0.3;
    let r_out = RIVER_OUTER + 0.3;
    let turquoise = srgb(0.10, 0.45, 0.44);
    let petrol = srgb(0.015, 0.09, 0.14);
    let glint_c = srgb(0.45, 0.75, 0.72);
    let y = 0.06;

    let row = bands + 1;
    let start_index = |i: u32| i * row;
    for i in 0..=segs {
        let a = i as f32 / segs as f32 * TAU;
        let (sa, ca) = a.sin_cos();
        let d = Vec2::new(ca, sa);
        let ii = (i % segs) as i32; // wrap so the seam vertices share noise inputs
        for b in 0..=bands {
            let t = b as f32 / bands as f32;
            // Irregular band placement: inner rings wobble radially.
            let wob = if b == 0 || b == bands { 0.0 } else { (hash2(ii, b as i32 * 7 + 3, 911) - 0.5) * 1.4 };
            let r = r_in + (r_out - r_in) * t + wob;
            let depth = 1.0 - (t - 0.5).abs() * 2.0; // 1 at the central trough
            // Turquoise shore highlights, broken up around the ring.
            let shore = (1.0 - depth).powf(1.4) * (0.45 + 0.55 * (a * 5.0 + t * 8.0).sin().abs());
            let mut c = petrol.lerp(turquoise, shore.clamp(0.0, 1.0));
            c = c.lerp(petrol, depth.powf(0.7) * 0.85);
            // Broken fine current glints streaming along the flow.
            let stream = (a * 90.0 + r * 1.7 + hash2(b as i32, ii, 313) * 4.0).sin() * 0.5 + 0.5;
            let sparkle = hash2(ii * 3 + 11, b as i32 * 5 + 1, 517);
            let glint = (stream * sparkle - 0.62).max(0.0) * 2.2;
            c += glint_c * glint * (0.3 + 0.7 * depth);
            g.set_color([c.x.min(1.0), c.y.min(1.0), c.z.min(1.0), 1.0]);
            let p = d * r;
            g.push(Vec3::new(p.x, y, p.y), Vec3::Y, Vec2::new(p.x, p.y));
        }
    }
    for i in 0..segs {
        // The water runs continuously under the bridge decks (their tops sit above it).
        for b in 0..bands {
            let a0 = start_index(i) + b;
            let b0 = start_index(i + 1) + b;
            g.quad_known(a0, b0, b0 + 1, a0 + 1, Vec3::Y);
        }
    }
}

/// Ring-canal surface: 256 angular samples x radial bands, vertex-colored from irregular
/// turquoise shore highlights to a deep petrol central trough, with broken current glints.
#[allow(dead_code)]
pub(super) fn canal() -> Geo {
    let mut g = Geo::with_colors();
    build_canal(&mut g);
    g
}

/// Pre-allocated `Mesh` equivalent of `canal()` (exact 1,799 verts / 9,216 indices).
pub(super) fn canal_mesh() -> Mesh {
    let mut g = ColorMesh::with_capacity(257 * 7, 256 * 6 * 6);
    build_canal(&mut g);
    g.into_mesh()
}

// ---------- biome ground clutter ----------

/// Keep decorative ground meshes clear of the towns beyond each bridge.
pub(super) fn near_town(p: Vec2) -> bool {
    let axes = p.abs();
    (82.0..158.0).contains(&axes.max_element()) && axes.min_element() < 39.0
}

#[inline]
fn vert<S: ColorSink>(g: &mut S, p: Vec3, n: Vec3, c: Vec3) -> u32 {
    g.set_color([c.x, c.y, c.z, 1.0]);
    g.push(p, n, Vec2::ZERO)
}

/// One bent tapered grass blade: base edge -> mid point -> tip, both windings.
#[allow(clippy::too_many_arguments)]
fn blade<S: ColorSink>(g: &mut S, base: Vec3, side_dir: Vec3, h: f32, w: f32, lean: Vec3, root: Vec3, mid_c: Vec3, tip_c: Vec3) {
    let side = side_dir * (w * 0.5);
    let a = base - side;
    let b = base + side;
    let m = base + Vec3::Y * (h * 0.55) + lean * (h * 0.35);
    let t = base + Vec3::Y * h + lean * h;
    let blade_dir = (t - base).normalize_or(Vec3::Y);
    let n = side.cross(blade_dir).normalize_or(Vec3::Y);
    let ia = vert(g, a, n, root);
    let ib = vert(g, b, n, root);
    let im = vert(g, m, n, mid_c);
    let it = vert(g, t, n, tip_c);
    g.tri_double_sided(ia, ib, im, n);
    g.tri_double_sided(ia, im, it, n);
}

/// Low asymmetric elongated wedge (solid, open bottom): back edge at `base`, tapering to a
/// ground tip at `base + dir*len`, ridge peak at `peak_t` along the length.
/// Faces shaded: windward light, flanks mid, lee dark.
#[allow(clippy::too_many_arguments)]
fn wedge<S: ColorSink>(g: &mut S, base: Vec3, dir: Vec3, len: f32, width: f32, height: f32, peak_t: f32, light: Vec3, mid_c: Vec3, dark: Vec3) {
    let perp = Vec3::new(-dir.z, 0.0, dir.x);
    let c0 = base - perp * (width * 0.5);
    let c1 = base + perp * (width * 0.5);
    let tip = base + dir * len;
    let peak = base + dir * (len * peak_t) + Vec3::Y * height;
    let back_n = (-dir + Vec3::Y * 0.6).normalize_or(Vec3::Y);
    let i0 = vert(g, c0, back_n, dark);
    let i1 = vert(g, c1, back_n, dark);
    let ip = vert(g, peak, Vec3::Y, light);
    let it = vert(g, tip, Vec3::Y, mid_c);
    g.tri_known(i0, i1, ip, Vec3::Y);
    g.tri_known(i0, ip, it, Vec3::Y);
    g.tri_known(i1, it, ip, Vec3::Y);
}

fn build_scatter<S: ColorSink>(map: &WorldMap, chunks: &mut [S]) {
    let chunks_dim = 8usize;
    let mut rng = SplitMix64::new(map.seed ^ 0x51A7);
    let edge = MAP_HALF - 6.0;
    let min_cluster_r_sq = (RIVER_OUTER + 8.0) * (RIVER_OUTER + 8.0);
    let min_site_r_sq = (RIVER_OUTER + 3.0) * (RIVER_OUTER + 3.0);

    // Biome palettes (linear).
    let fern_root = srgb(0.06, 0.14, 0.05);
    let fern_mid = srgb(0.20, 0.34, 0.08);
    let fern_tip = srgb(0.52, 0.55, 0.14);
    let litter = srgb(0.30, 0.16, 0.06);
    let litter_dark = srgb(0.16, 0.09, 0.04);
    let tuft_root = srgb(0.35, 0.24, 0.10);
    let tuft_tip = srgb(0.72, 0.58, 0.30);
    let tuft_mid = tuft_root.lerp(tuft_tip, 0.6);
    let ripple_light = srgb(0.85, 0.68, 0.42);
    let ripple_mid = srgb(0.66, 0.46, 0.26);
    let ripple_dark = srgb(0.45, 0.28, 0.14);
    let sas_light = srgb(0.90, 0.95, 1.0);
    let sas_mid = srgb(0.78, 0.87, 0.96);
    let sas_dark = srgb(0.62, 0.72, 0.86);
    let shale_light = srgb(0.38, 0.20, 0.10);
    let shale_mid = srgb(0.22, 0.13, 0.08);
    let shale_dark = srgb(0.10, 0.08, 0.07);

    // Precomputed prevailing wind per biome (xz, unit).
    let wind_forest = Vec3::new(0.8, 0.0, 0.35).normalize();
    let wind_desert = Vec3::new(0.9, 0.0, -0.4).normalize();
    let wind_snow = Vec3::new(-0.65, 0.0, 0.75).normalize();
    let wind_wasteland = Vec3::new(-0.8, 0.0, -0.5).normalize();
    let wind = |b: Biome| -> Vec3 {
        match b {
            Biome::Forest => wind_forest,
            Biome::Desert => wind_desert,
            Biome::Snow => wind_snow,
            Biome::Wasteland => wind_wasteland,
            Biome::Loop => Vec3::X,
        }
    };

    let chunk_of = |p: Vec2| -> usize {
        let cx = ((p.x + MAP_HALF) / 75.0).floor().clamp(0.0, 7.0) as usize;
        let cz = ((p.y + MAP_HALF) / 75.0).floor().clamp(0.0, 7.0) as usize;
        cz * chunks_dim + cx
    };

    let mut sites = 0u32;
    let mut attempts = 0u32;
    while sites < 5500 && attempts < 5200 {
        attempts += 1;
        // Cluster center.
        let c = Vec2::new(rng.range_f32(-edge, edge), rng.range_f32(-edge, edge));
        if c.length_squared() < min_cluster_r_sq {
            continue;
        }
        let cb = biome_at(c);
        if cb == Biome::Loop {
            continue;
        }
        let w = wind(cb);
        let perp = Vec3::new(-w.z, 0.0, w.x);
        let n_sites = 4 + rng.range_u32(0, 5);
        for _ in 0..n_sites {
            if sites >= 5500 {
                break;
            }
            let p = c + rng.in_disk(4.5);
            if p.length_squared() < min_site_r_sq || p.x.abs() > edge || p.y.abs() > edge {
                continue;
            }
            let b = biome_at(p);
            if b == Biome::Loop || near_town(p) || !map.is_open_spot(p, 0.25) {
                continue;
            }
            sites += 1;
            let g = &mut chunks[chunk_of(p)];
            let base = Vec3::new(p.x, 0.0, p.y);
            match b {
                Biome::Forest => {
                    g.ensure_capacity(3_600, 10_800);
                    if rng.chance(0.72) {
                        // Fan of 7-12 curved blades, dark roots to golden fern tips.
                        let blades = 7 + rng.range_u32(0, 6);
                        let fan_yaw = rng.range_f32(0.0, TAU);
                        for k in 0..blades {
                            let yaw = fan_yaw + (k as f32 / blades as f32 - 0.5) * 2.4 + rng.range_f32(-0.2, 0.2);
                            let h = rng.range_f32(0.16, 0.38);
                            let (sy, cy) = yaw.sin_cos();
                            let side_dir = Vec3::new(cy, 0.0, sy);
                            let lean = w * rng.range_f32(0.15, 0.5) + side_dir * 0.25;
                            let off = rng.in_disk(0.35);
                            blade(g, base + Vec3::new(off.x, 0.0, off.y), side_dir, h, 0.03, lean, fern_root, fern_mid, fern_tip);
                        }
                    } else {
                        // Burnt leaf litter: a few flat-ish dark shards.
                        for _ in 0..rng.range_u32(2, 5) {
                            let yaw = rng.range_f32(0.0, TAU);
                            let (sy, cy) = yaw.sin_cos();
                            let dir = Vec3::new(cy, 0.0, sy);
                            let off = rng.in_disk(0.5);
                            wedge(g, base + Vec3::new(off.x, 0.01, off.y), dir, rng.range_f32(0.2, 0.5), rng.range_f32(0.15, 0.3), rng.range_f32(0.02, 0.07), 0.5, litter, litter_dark, litter_dark);
                        }
                    }
                }
                Biome::Desert => {
                    g.ensure_capacity(1_200, 3_600);
                    if rng.chance(0.45) {
                        // Ochre wind-swept tufts, strongly raked along the wind.
                        let blades = 3 + rng.range_u32(0, 3);
                        for _ in 0..blades {
                            let yaw = rng.range_f32(0.0, TAU);
                            let h = rng.range_f32(0.12, 0.3);
                            let lean = w * rng.range_f32(0.5, 1.0);
                            let off = rng.in_disk(0.3);
                            let (sy, cy) = yaw.sin_cos();
                            let side_dir = Vec3::new(cy, 0.0, sy);
                            blade(g, base + Vec3::new(off.x, 0.0, off.y), side_dir, h, 0.02, lean, tuft_root, tuft_mid, tuft_tip);
                        }
                    } else {
                        // Elongated ripple ridge across the wind.
                        let yaw = rng.range_f32(-0.25, 0.25);
                        let dir = (perp * if rng.chance(0.5) { 1.0 } else { -1.0 } + w * yaw).normalize();
                        wedge(g, base, dir, rng.range_f32(2.0, 4.5), rng.range_f32(0.9, 1.6), rng.range_f32(0.05, 0.13), rng.range_f32(0.25, 0.45), ripple_light, ripple_mid, ripple_dark);
                    }
                }
                Biome::Snow => {
                    g.ensure_capacity(512, 1_280);
                    // Wind-carved sastrugi shard, tapered along the wind.
                    let yaw = rng.range_f32(-0.3, 0.3);
                    let dir = (w + perp * yaw).normalize();
                    let off = rng.in_disk(0.8);
                    wedge(
                        g,
                        base + Vec3::new(off.x, 0.0, off.y),
                        dir,
                        rng.range_f32(0.9, 2.6),
                        rng.range_f32(0.3, 0.7),
                        rng.range_f32(0.06, 0.22),
                        rng.range_f32(0.25, 0.45),
                        sas_light,
                        sas_mid,
                        sas_dark,
                    );
                }
                Biome::Wasteland => {
                    g.ensure_capacity(1_024, 2_560);
                    // Broken rusty shale: small angular wedges, chaotic orientation.
                    for _ in 0..rng.range_u32(1, 4) {
                        let yaw = rng.range_f32(0.0, TAU);
                        let (sy, cy) = yaw.sin_cos();
                        let dir = Vec3::new(cy, 0.0, sy);
                        let off = rng.in_disk(0.7);
                        wedge(g, base + Vec3::new(off.x, 0.0, off.y), dir, rng.range_f32(0.3, 1.1), rng.range_f32(0.2, 0.6), rng.range_f32(0.08, 0.3), rng.range_f32(0.3, 0.7), shale_light, shale_mid, shale_dark);
                    }
                }
                Biome::Loop => {}
            }
        }
    }
}

/// Per-biome ground clutter merged into 8x8 chunks of 75 m. Low (<= .38 m) silhouettes:
/// reads as surface texture, never as cover. Returns one `Geo` per chunk (row-major).
#[allow(dead_code)]
pub(super) fn scatter(map: &WorldMap) -> Vec<Geo> {
    let mut chunks = Vec::with_capacity(64);
    for _ in 0..64 {
        chunks.push(Geo::with_colors());
    }
    build_scatter(map, &mut chunks);
    chunks
}

/// Pre-allocated non-empty chunk `Mesh`es equivalent to `scatter(map)`.
pub(super) fn scatter_meshes(map: &WorldMap) -> Vec<Mesh> {
    let mut chunks = Vec::with_capacity(64);
    for _ in 0..64 {
        chunks.push(ColorMesh::empty());
    }
    build_scatter(map, &mut chunks);
    let mut meshes = Vec::with_capacity(chunks.len());
    for chunk in chunks {
        if !chunk.is_empty() {
            meshes.push(chunk.into_mesh());
        }
    }
    meshes
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;

    #[test]
    fn grain_matches_reference_formula_byte_for_byte() {
        let img = grain();
        let bytes = img.data.as_ref().expect("grain image has pixel data");
        let n = 256u32;
        let oct = |x: u32, y: u32, cells: u32| -> f32 {
            let fx = x as f32 / n as f32 * cells as f32;
            let fy = y as f32 / n as f32 * cells as f32;
            let (ix, iy) = (fx.floor() as i32, fy.floor() as i32);
            let (tx, ty) = (fx - fx.floor(), fy - fy.floor());
            let (sx, sy) = (tx * tx * (3.0 - 2.0 * tx), ty * ty * (3.0 - 2.0 * ty));
            let h = |ax: i32, ay: i32| hash2(ax.rem_euclid(cells as i32), ay.rem_euclid(cells as i32), 77);
            let (a, b, c, d) = (h(ix, iy), h(ix + 1, iy), h(ix, iy + 1), h(ix + 1, iy + 1));
            let top = a + (b - a) * sx;
            let bot = c + (d - c) * sx;
            top + (bot - top) * sy
        };
        let mut expected = Vec::with_capacity((n * n * 4) as usize);
        for y in 0..n {
            for x in 0..n {
                let a = oct(x, y, 4);
                let b = oct(x, y, 16);
                let c = oct(x, y, 64);
                let d = oct(x, y, 128);
                let v = (192. + 32. * a + 23. * b + 25. * c + 14. * d - if c < 0.18 { 22. } else { 0. }).min(255.) as u8;
                expected.extend([v, v, v, 255]);
            }
        }
        assert_eq!(bytes, &expected);
    }

    #[test]
    fn canal_and_streets_meshes_match_geo() {
        let canal_fast = canal_mesh();
        let canal_ref = canal().into_mesh();
        assert_eq!(canal_fast.count_vertices(), canal_ref.count_vertices());
        assert_eq!(canal_fast.indices().unwrap().len(), canal_ref.indices().unwrap().len());
        let Indices::U32(idx_fast) = canal_fast.indices().unwrap() else { panic!() };
        let Indices::U32(idx_ref) = canal_ref.indices().unwrap() else { panic!() };
        assert_eq!(idx_fast, idx_ref);

        let streets_fast = streets_mesh().unwrap();
        let streets_ref = streets().into_mesh();
        assert_eq!(streets_fast.count_vertices(), streets_ref.count_vertices());
        assert_eq!(streets_fast.indices().unwrap().len(), streets_ref.indices().unwrap().len());
        let Indices::U32(sf) = streets_fast.indices().unwrap() else { panic!() };
        let Indices::U32(sr) = streets_ref.indices().unwrap() else { panic!() };
        assert_eq!(sf, sr);
    }

    #[test]
    fn scatter_meshes_match_geo_chunks() {
        let map = WorldMap::generate(42);
        let fast = scatter_meshes(&map);
        let reference: Vec<Mesh> = scatter(&map).into_iter().filter(|g| !g.is_empty()).map(Geo::into_mesh).collect();
        assert_eq!(fast.len(), reference.len());
        for (a, b) in fast.iter().zip(reference.iter()) {
            assert_eq!(a.count_vertices(), b.count_vertices());
            let Some(VertexAttributeValues::Float32x3(pa)) = a.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!() };
            let Some(VertexAttributeValues::Float32x3(pb)) = b.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!() };
            assert_eq!(pa, pb);
        }
    }
}
