//! Tiny CPU geometry builder used to merge many primitive shapes into a few meshes
//! (one per material and spatial chunk), keeping entity and draw counts low.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

#[derive(Default)]
pub struct Geo {
    pos: Vec<[f32; 3]>,
    nrm: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
    /// Vertex color applied to newly pushed vertices (only emitted if `use_colors`).
    pub color: [f32; 4],
    pub use_colors: bool,
}

impl Geo {
    pub fn new() -> Self {
        Self { color: [1.0; 4], ..default() }
    }

    pub fn with_colors() -> Self {
        Self { color: [1.0; 4], use_colors: true, ..default() }
    }

    pub fn is_empty(&self) -> bool {
        self.idx.is_empty()
    }

    pub fn push(&mut self, p: Vec3, n: Vec3, uv: Vec2) -> u32 {
        let i = self.pos.len() as u32;
        self.pos.push(p.to_array());
        self.nrm.push(n.to_array());
        self.uv.push(uv.to_array());
        if self.use_colors {
            self.col.push(self.color);
        }
        i
    }

    /// Triangle whose winding is fixed up so its face normal points along `n`.
    pub fn tri(&mut self, a: u32, b: u32, c: u32, n: Vec3) {
        let pa = Vec3::from(self.pos[a as usize]);
        let pb = Vec3::from(self.pos[b as usize]);
        let pc = Vec3::from(self.pos[c as usize]);
        let face = (pb - pa).cross(pc - pa);
        if face.length_squared() < 1e-12 {
            return;
        }
        if face.dot(n) >= 0.0 {
            self.idx.extend([a, b, c]);
        } else {
            self.idx.extend([a, c, b]);
        }
    }

    pub fn quad(&mut self, a: u32, b: u32, c: u32, d: u32, n: Vec3) {
        self.tri(a, b, c, n);
        self.tri(a, c, d, n);
    }

    /// Axis-aligned box with world-space UVs (1 uv unit = 1 m), handy for tiling textures.
    pub fn add_box(&mut self, center: Vec3, half: Vec3) {
        self.add_box_rot(center, half, Quat::IDENTITY, true);
    }

    /// Box rotated by `rot`. `world_uv` projects UVs in meters along the face axes.
    pub fn add_box_rot(&mut self, center: Vec3, half: Vec3, rot: Quat, world_uv: bool) {
        const FACES: [(Vec3, Vec3, Vec3); 6] = [
            (Vec3::X, Vec3::NEG_Z, Vec3::Y),
            (Vec3::NEG_X, Vec3::Z, Vec3::Y),
            (Vec3::Z, Vec3::X, Vec3::Y),
            (Vec3::NEG_Z, Vec3::NEG_X, Vec3::Y),
            (Vec3::Y, Vec3::X, Vec3::NEG_Z),
            (Vec3::NEG_Y, Vec3::X, Vec3::Z),
        ];
        for (n, u, v) in FACES {
            let (hn, hu, hv) = (n.dot(half).abs(), u.dot(half).abs(), v.dot(half).abs());
            let wn = rot * n;
            let mut ids = [0u32; 4];
            for (k, (su, sv)) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].into_iter().enumerate() {
                let local = n * hn + u * (hu * su) + v * (hv * sv);
                let p = center + rot * local;
                let uv = if world_uv {
                    Vec2::new(p.dot(rot * u), -p.dot(rot * v))
                } else {
                    Vec2::new((su + 1.0) * 0.5, (1.0 - sv) * 0.5)
                };
                ids[k] = self.push(p, wn, uv);
            }
            self.quad(ids[0], ids[1], ids[2], ids[3], wn);
        }
    }

    /// Vertical cylinder from `base` up `height`. UV u = meters around, v = meters up.
    pub fn add_cylinder(&mut self, base: Vec3, radius: f32, height: f32, segs: u32, top_cap: bool, bottom_cap: bool) {
        self.add_frustum(base, radius, radius, height, segs, top_cap, bottom_cap);
    }

    /// Vertical truncated cone (r0 at the base, r1 at the top). r1 = 0 makes a cone.
    #[allow(clippy::too_many_arguments)]
    pub fn add_frustum(&mut self, base: Vec3, r0: f32, r1: f32, height: f32, segs: u32, top_cap: bool, bottom_cap: bool) {
        let slope = (r0 - r1) / height.max(1e-4);
        let start = self.pos.len() as u32;
        for i in 0..=segs {
            let a = i as f32 / segs as f32 * TAU;
            let d = Vec3::new(a.cos(), 0.0, a.sin());
            let n = (d + Vec3::Y * slope).normalize();
            let u = a * r0.max(r1);
            self.push(base + d * r0, n, Vec2::new(u, 0.0));
            self.push(base + d * r1 + Vec3::Y * height, n, Vec2::new(u, -height));
        }
        for i in 0..segs {
            let b0 = start + i * 2;
            let (t0, b1, t1) = (b0 + 1, b0 + 2, b0 + 3);
            let a = (i as f32 + 0.5) / segs as f32 * TAU;
            let n = Vec3::new(a.cos(), slope, a.sin());
            self.quad(b0, b1, t1, t0, n);
        }
        if top_cap && r1 > 0.0 {
            self.add_disc(base + Vec3::Y * height, r1, segs, Vec3::Y);
        }
        if bottom_cap {
            self.add_disc(base, r0, segs, Vec3::NEG_Y);
        }
    }

    /// Horizontal disc facing `n` (±Y).
    pub fn add_disc(&mut self, center: Vec3, radius: f32, segs: u32, n: Vec3) {
        let c = self.push(center, n, Vec2::new(center.x, center.z));
        let ring = self.pos.len() as u32;
        for i in 0..segs {
            let a = i as f32 / segs as f32 * TAU;
            let p = center + Vec3::new(a.cos(), 0.0, a.sin()) * radius;
            self.push(p, n, Vec2::new(p.x, p.z));
        }
        for i in 0..segs {
            self.tri(c, ring + i, ring + (i + 1) % segs, n);
        }
    }

    /// Flat horizontal annulus facing up.
    pub fn add_annulus(&mut self, center: Vec3, r_in: f32, r_out: f32, segs: u32) {
        let start = self.pos.len() as u32;
        for i in 0..=segs {
            let a = i as f32 / segs as f32 * TAU;
            let d = Vec3::new(a.cos(), 0.0, a.sin());
            let (pi, po) = (center + d * r_in, center + d * r_out);
            self.push(pi, Vec3::Y, Vec2::new(pi.x, pi.z));
            self.push(po, Vec3::Y, Vec2::new(po.x, po.z));
        }
        for i in 0..segs {
            let k = start + i * 2;
            self.quad(k, k + 1, k + 3, k + 2, Vec3::Y);
        }
    }

    /// UV ellipsoid. `upper_only` gives a dome (hemisphere, open at the bottom).
    pub fn add_ellipsoid(&mut self, center: Vec3, radii: Vec3, lon: u32, lat: u32, upper_only: bool) {
        let start = self.pos.len() as u32;
        let lat_max = if upper_only { FRAC_PI_2 } else { PI };
        for j in 0..=lat {
            let theta = j as f32 / lat as f32 * lat_max; // 0 = top pole
            for i in 0..=lon {
                let phi = i as f32 / lon as f32 * TAU;
                let unit = Vec3::new(theta.sin() * phi.cos(), theta.cos(), theta.sin() * phi.sin());
                let p = center + unit * radii;
                let n = (unit / radii).normalize_or(Vec3::Y);
                self.push(p, n, Vec2::new(i as f32 / lon as f32, j as f32 / lat as f32));
            }
        }
        let row = lon + 1;
        for j in 0..lat {
            for i in 0..lon {
                let a = start + j * row + i;
                let (b, c, d) = (a + 1, a + row + 1, a + row);
                let n = (Vec3::from(self.nrm[a as usize]) + Vec3::from(self.nrm[c as usize])).normalize_or(Vec3::Y);
                self.quad(a, b, c, d, n);
            }
        }
    }

    pub fn into_mesh(self) -> Mesh {
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nrm)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv);
        if self.use_colors {
            mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.col);
        }
        mesh.with_inserted_indices(Indices::U32(self.idx))
    }
}
