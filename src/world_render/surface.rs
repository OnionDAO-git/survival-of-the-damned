//! Procedural ground-surface detail: tiling grain texture, painted street markings,
//! the ring-canal water mesh and per-biome ground clutter (grass, sastrugi, shale...).

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::image::ImageFilterMode;
use bevy::prelude::*;
use sotd_shared::consts::*;
use sotd_shared::map::{Biome, WorldMap, biome_at};
use sotd_shared::rng::SplitMix64;

use super::geo::Geo;
use super::kit::make_image;
use super::palette::{hash2, hash_u32, srgb};

/// Seamless tiling grayscale grain (asphalt/stone micro-texture), tiles every 9 m on the ground.
pub(super) fn grain() -> Image {
    let n = 256u32;
    // Periodic bilinear value-noise octave: `cells` lattice cells across the texture,
    // lattice indices wrapped with rem_euclid so opposite edges match.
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
    let mut data = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let a = oct(x, y, 4);
            let b = oct(x, y, 16);
            let c = oct(x, y, 64);
            let d = oct(x, y, 128);
            let v = (192. + 32. * a + 23. * b + 25. * c + 14. * d - if c < 0.18 { 22. } else { 0. }).min(255.) as u8;
            data.extend([v, v, v, 255]);
        }
    }
    make_image(n, n, data, ImageFilterMode::Linear)
}

// ---------- streets: plaza compass rose + painted road markings ----------

fn paint(g: &mut Geo, c: Vec3) {
    g.color = [c.x, c.y, c.z, 1.0];
}

/// Brass/ivory compass rose on the plaza plus worn lane paint on the four cardinal avenues
/// (continuing over the bridge decks). One merged opaque mesh, y-staggered to avoid z-fighting.
pub(super) fn streets() -> Geo {
    let mut g = Geo::with_colors();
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
        paint(&mut g, if k % 2 == 0 { brass } else { brass_dark });
        g.add_annulus(Vec3::Y * (0.020 + k as f32 * 0.004), r - w * 0.5, r + w * 0.5, 128);
    }
    // 64 radial graduations between the rings; every 4th is longer.
    for k in 0..64u32 {
        let a = k as f32 / 64.0 * TAU;
        let long = k % 4 == 0;
        let len = if long { 2.1 } else { 1.1 };
        let rc = 10.0;
        let dir = Vec3::new(a.cos(), 0.0, a.sin());
        paint(&mut g, if long { brass } else { brass_dark });
        let rot = Quat::from_rotation_y(FRAC_PI_2 - a);
        g.add_box_rot(dir * rc + Vec3::Y * 0.037, Vec3::new(0.045, 0.012, len * 0.5), rot, false);
    }
    // Four long tapered cardinal compass diamonds, two-tone brass/ivory split along the axis.
    for card in 0..4u32 {
        let a = card as f32 * FRAC_PI_2;
        let u = Vec3::new(a.cos(), 0.0, a.sin());
        let v = Vec3::new(-u.z, 0.0, u.x);
        let y = 0.044 + card as f32 * 0.004;
        let inner = u * 2.1 + Vec3::Y * y;
        let tip = u * 13.7 + Vec3::Y * y;
        let mid = u * 4.6 + Vec3::Y * y;
        let l = mid + v * 0.62;
        let r = mid - v * 0.62;
        for (side, col) in [(l, brass), (r, ivory)] {
            paint(&mut g, col);
            let ia = g.push(inner, Vec3::Y, Vec2::ZERO);
            let ib = g.push(side, Vec3::Y, Vec2::ZERO);
            let ic = g.push(tip, Vec3::Y, Vec2::ZERO);
            g.tri(ia, ib, ic, Vec3::Y);
        }
        // Small brass tail triangle behind the center for the classic rose look.
        paint(&mut g, brass_dark);
        let back = -u * 1.4 + Vec3::Y * y;
        let bl = (-u * 3.2) + v * 0.34 + Vec3::Y * y;
        let br = (-u * 3.2) - v * 0.34 + Vec3::Y * y;
        let ia = g.push(back, Vec3::Y, Vec2::ZERO);
        let ib = g.push(bl, Vec3::Y, Vec2::ZERO);
        let ic = g.push(br, Vec3::Y, Vec2::ZERO);
        g.tri(ia, ib, ic, Vec3::Y);
    }

    // ---- cardinal avenues ----
    for (dir, side) in [(Vec3::X, Vec3::Z), (Vec3::NEG_X, Vec3::Z), (Vec3::Z, Vec3::X), (Vec3::NEG_Z, Vec3::X)] {
        let dir2 = dir.xz();
        // Worn ochre center dashes, r 21..64 every 5 m.
        let mut r = 21.0f32;
        while r < 64.0 {
            let h = hash_u32((r * 7.0) as u32 ^ (dir2.x as u32) << 4 ^ (dir2.y as u32) << 9);
            if h % 5 != 0 {
                // Some dashes worn away entirely; survivors vary in brightness.
                let fade = 0.55 + 0.45 * ((h >> 8) & 0xff) as f32 / 255.0;
                paint(&mut g, ochre * fade);
                let half = dir.abs() * 1.35 + side * 0.08 + Vec3::Y * 0.012;
                g.add_box(dir * r + Vec3::Y * 0.024, half);
            }
            r += 5.0;
        }
        // Offwhite edge paint at +/- 4.3 m, r 21..64, broken into segments with worn gaps.
        for s in [-1.0f32, 1.0] {
            let mut r0 = 21.0f32;
            while r0 < 64.0 {
                let h = hash_u32((r0 * 13.0) as u32 ^ (s * 31.0) as u32 ^ (dir2.x as u32) << 3);
                let seg = 6.0 + ((h >> 4) & 0xf) as f32 * 0.4;
                let fade = 0.5 + 0.5 * ((h >> 12) & 0xff) as f32 / 255.0;
                paint(&mut g, offwhite * fade);
                let mid = r0 + seg * 0.5;
                if mid < 64.0 {
                    let half = dir.abs() * (seg * 0.5) + side * 0.07 + Vec3::Y * 0.012;
                    g.add_box(dir * mid + side * (4.3 * s) + Vec3::Y * 0.022, half);
                }
                r0 += seg + 2.5 + (h % 3) as f32;
            }
        }
        // Zebra crossings at r 18 and r 64: bars across the road width.
        for zr in [18.0f32, 64.0] {
            let mut w = -4.0f32;
            while w <= 4.0 {
                paint(&mut g, offwhite * 0.85);
                let half = dir.abs() * 0.9 + side * 0.26 + Vec3::Y * 0.012;
                g.add_box(dir * zr + side * w + Vec3::Y * 0.026, half);
                w += 1.0;
            }
        }
        // On the bridge deck (top at y = 0.1): continue center dashes + edge paint at y .11,
        // hazard stripes at both ends, rail post caps along the edges.
        for r in [73.5f32, 78.5] {
            paint(&mut g, ochre * 0.9);
            let half = dir.abs() * 1.35 + side * 0.08 + Vec3::Y * 0.012;
            g.add_box(dir * r + Vec3::Y * 0.112, half);
        }
        for s in [-1.0f32, 1.0] {
            paint(&mut g, offwhite * 0.8);
            let half = dir.abs() * 8.0 + side * 0.07 + Vec3::Y * 0.012;
            g.add_box(dir * 76.0 + side * (4.3 * s) + Vec3::Y * 0.111, half);
            // Rail posts + slightly larger caps.
            let mut r = 69.0f32;
            while r <= 83.5 {
                paint(&mut g, hazard_d);
                let post = dir.abs() * 0.05 + side * 0.18 + Vec3::Y * 0.48;
                g.add_box(dir * r + side * (5.0 * s) + Vec3::Y * 0.58, post);
                paint(&mut g, brass);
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
                paint(&mut g, if flip { hazard_y } else { hazard_d });
                flip = !flip;
                let half = dir.abs() * 0.5 + side * 0.45 + Vec3::Y * 0.012;
                g.add_box(dir * end + side * w + Vec3::Y * 0.113, half);
                w += 0.9;
            }
        }
    }
    g
}

// ---------- canal water ----------

/// Ring-canal surface: 256 angular samples x radial bands, vertex-colored from irregular
/// turquoise shore highlights to a deep petrol central trough, with broken current glints.
pub(super) fn canal() -> Geo {
    let mut g = Geo::with_colors();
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
        let d = Vec2::new(a.cos(), a.sin());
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
            g.color = [c.x.min(1.0), c.y.min(1.0), c.z.min(1.0), 1.0];
            let p = d * r;
            g.push(Vec3::new(p.x, y, p.y), Vec3::Y, Vec2::new(p.x, p.y));
        }
    }
    for i in 0..segs {
        // The water runs continuously under the bridge decks (their tops sit above it).
        for b in 0..bands {
            let a0 = start_index(i) + b;
            let b0 = start_index(i + 1) + b;
            g.quad(a0, b0, b0 + 1, a0 + 1, Vec3::Y);
        }
    }
    g
}

// ---------- biome ground clutter ----------

fn vert(g: &mut Geo, p: Vec3, n: Vec3, c: Vec3) -> u32 {
    g.color = [c.x, c.y, c.z, 1.0];
    g.push(p, n, Vec2::ZERO)
}

/// One bent tapered grass blade: base edge -> mid point -> tip, both windings.
#[allow(clippy::too_many_arguments)]
fn blade(g: &mut Geo, base: Vec3, yaw: f32, h: f32, w: f32, lean: Vec3, root: Vec3, mid_c: Vec3, tip_c: Vec3) {
    let side = Vec3::new(yaw.cos(), 0.0, yaw.sin()) * (w * 0.5);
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
    for nn in [n, -n] {
        g.tri(ia, ib, im, nn);
        g.tri(ia, im, it, nn);
    }
}

/// Low asymmetric elongated wedge (solid, open bottom): back edge at `base`, tapering to a
/// ground tip at `base + dir*len`, ridge peak at `peak_t` along the length.
/// Faces shaded: windward light, flanks mid, lee dark.
fn wedge(g: &mut Geo, base: Vec3, dir: Vec3, len: f32, width: f32, height: f32, peak_t: f32, light: Vec3, mid_c: Vec3, dark: Vec3) {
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
    g.tri(i0, i1, ip, Vec3::Y);
    g.tri(i0, ip, it, Vec3::Y);
    g.tri(i1, it, ip, Vec3::Y);
}

/// Per-biome ground clutter merged into 8x8 chunks of 75 m. Low (<= .38 m) silhouettes:
/// reads as surface texture, never as cover. Returns one `Geo` per chunk (row-major).
pub(super) fn scatter(map: &WorldMap) -> Vec<Geo> {
    let chunks_dim = 8usize;
    let mut chunks: Vec<Geo> = (0..chunks_dim * chunks_dim).map(|_| Geo::with_colors()).collect();
    let mut rng = SplitMix64::new(map.seed ^ 0x51A7);
    let edge = MAP_HALF - 6.0;

    // Biome palettes (linear).
    let fern_root = srgb(0.06, 0.14, 0.05);
    let fern_mid = srgb(0.20, 0.34, 0.08);
    let fern_tip = srgb(0.52, 0.55, 0.14);
    let litter = srgb(0.30, 0.16, 0.06);
    let litter_dark = srgb(0.16, 0.09, 0.04);
    let tuft_root = srgb(0.35, 0.24, 0.10);
    let tuft_tip = srgb(0.72, 0.58, 0.30);
    let ripple_light = srgb(0.85, 0.68, 0.42);
    let ripple_mid = srgb(0.66, 0.46, 0.26);
    let ripple_dark = srgb(0.45, 0.28, 0.14);
    let sas_light = srgb(0.90, 0.95, 1.0);
    let sas_mid = srgb(0.78, 0.87, 0.96);
    let sas_dark = srgb(0.62, 0.72, 0.86);
    let shale_light = srgb(0.38, 0.20, 0.10);
    let shale_mid = srgb(0.22, 0.13, 0.08);
    let shale_dark = srgb(0.10, 0.08, 0.07);

    // Prevailing wind per biome (xz, unit-ish).
    let wind = |b: Biome| -> Vec3 {
        match b {
            Biome::Forest => Vec3::new(0.8, 0.0, 0.35),
            Biome::Desert => Vec3::new(0.9, 0.0, -0.4),
            Biome::Snow => Vec3::new(-0.65, 0.0, 0.75),
            Biome::Wasteland => Vec3::new(-0.8, 0.0, -0.5),
            Biome::Loop => Vec3::X,
        }
        .normalize()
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
        if c.length() < RIVER_OUTER + 8.0 {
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
            if p.length() < RIVER_OUTER + 3.0 || p.x.abs() > edge || p.y.abs() > edge {
                continue;
            }
            let b = biome_at(p);
            if b == Biome::Loop || !map.is_open_spot(p, 0.25) {
                continue;
            }
            sites += 1;
            let g = &mut chunks[chunk_of(p)];
            let base = Vec3::new(p.x, 0.0, p.y);
            match b {
                Biome::Forest => {
                    if rng.chance(0.72) {
                        // Fan of 7-12 curved blades, dark roots to golden fern tips.
                        let blades = 7 + rng.range_u32(0, 6);
                        let fan_yaw = rng.range_f32(0.0, TAU);
                        for k in 0..blades {
                            let yaw = fan_yaw + (k as f32 / blades as f32 - 0.5) * 2.4 + rng.range_f32(-0.2, 0.2);
                            let h = rng.range_f32(0.16, 0.38);
                            let lean = w * rng.range_f32(0.15, 0.5) + Vec3::new(yaw.cos(), 0.0, yaw.sin()) * 0.25;
                            let off = rng.in_disk(0.35);
                            blade(g, base + Vec3::new(off.x, 0.0, off.y), yaw, h, 0.03, lean, fern_root, fern_mid, fern_tip);
                        }
                    } else {
                        // Burnt leaf litter: a few flat-ish dark shards.
                        for _ in 0..rng.range_u32(2, 5) {
                            let yaw = rng.range_f32(0.0, TAU);
                            let dir = Vec3::new(yaw.cos(), 0.0, yaw.sin());
                            let off = rng.in_disk(0.5);
                            wedge(g, base + Vec3::new(off.x, 0.01, off.y), dir, rng.range_f32(0.2, 0.5), rng.range_f32(0.15, 0.3), rng.range_f32(0.02, 0.07), 0.5, litter, litter_dark, litter_dark);
                        }
                    }
                }
                Biome::Desert => {
                    if rng.chance(0.45) {
                        // Ochre wind-swept tufts, strongly raked along the wind.
                        let blades = 3 + rng.range_u32(0, 3);
                        for _ in 0..blades {
                            let yaw = rng.range_f32(0.0, TAU);
                            let h = rng.range_f32(0.12, 0.3);
                            let lean = w * rng.range_f32(0.5, 1.0);
                            let off = rng.in_disk(0.3);
                            blade(g, base + Vec3::new(off.x, 0.0, off.y), yaw, h, 0.02, lean, tuft_root, tuft_root.lerp(tuft_tip, 0.6), tuft_tip);
                        }
                    } else {
                        // Elongated ripple ridge across the wind.
                        let yaw = rng.range_f32(-0.25, 0.25);
                        let dir = (perp * if rng.chance(0.5) { 1.0 } else { -1.0 } + w * yaw).normalize();
                        wedge(g, base, dir, rng.range_f32(2.0, 4.5), rng.range_f32(0.9, 1.6), rng.range_f32(0.05, 0.13), rng.range_f32(0.25, 0.45), ripple_light, ripple_mid, ripple_dark);
                    }
                }
                Biome::Snow => {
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
                    // Broken rusty shale: small angular wedges, chaotic orientation.
                    for _ in 0..rng.range_u32(1, 4) {
                        let yaw = rng.range_f32(0.0, TAU);
                        let dir = Vec3::new(yaw.cos(), 0.0, yaw.sin());
                        let off = rng.in_disk(0.7);
                        wedge(g, base + Vec3::new(off.x, 0.0, off.y), dir, rng.range_f32(0.3, 1.1), rng.range_f32(0.2, 0.6), rng.range_f32(0.08, 0.3), rng.range_f32(0.3, 0.7), shale_light, shale_mid, shale_dark);
                    }
                }
                Biome::Loop => {}
            }
        }
    }
    chunks
}
