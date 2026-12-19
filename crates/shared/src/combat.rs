use bevy::prelude::*;

use crate::consts::*;
use crate::map::{Shape, WorldMap, GRID_CELL};
use crate::weapons::WeaponKind;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RayHit {
    pub dist: f32,
    pub point: Vec3,
}

/// First obstacle hit along the ray (boxes in 3D, cylinders with caps, ground plane y=0 and
/// boundary walls). The river does NOT block bullets. `dir` must be normalized.
/// Uses the map's spatial grid — never iterates every obstacle.
///
/// Solids: a ray starting inside an obstacle, below the ground or outside the walls hits at 0.
pub fn raycast_world(map: &WorldMap, origin: Vec3, dir: Vec3, max_dist: f32) -> Option<RayHit> {
    if max_dist.is_nan() || max_dist <= 0.0 || !origin.is_finite() || !dir.is_finite() {
        return None;
    }
    if origin.y <= 0.0 || origin.x.abs() >= MAP_HALF || origin.z.abs() >= MAP_HALF {
        return Some(RayHit { dist: 0.0, point: origin + dir * 0.0 });
    }
    let mut best = max_dist;
    let mut hit = false;
    let consider = |t: f32, best: &mut f32, hit: &mut bool| {
        if t >= 0.0 && t <= *best {
            *best = t;
            *hit = true;
        }
    };

    // Ground plane.
    if dir.y < 0.0 {
        consider(-origin.y / dir.y, &mut best, &mut hit);
    }
    // Boundary walls (infinitely tall planes).
    if dir.x > 0.0 {
        consider((MAP_HALF - origin.x) / dir.x, &mut best, &mut hit);
    } else if dir.x < 0.0 {
        consider((-MAP_HALF - origin.x) / dir.x, &mut best, &mut hit);
    }
    if dir.z > 0.0 {
        consider((MAP_HALF - origin.z) / dir.z, &mut best, &mut hit);
    } else if dir.z < 0.0 {
        consider((-MAP_HALF - origin.z) / dir.z, &mut best, &mut hit);
    }

    if best > 0.0 {
        let g = &map.grid;
        if g.dim > 0 {
            let dim = g.dim as i64;
            let gx = origin.x + MAP_HALF;
            let gz = origin.z + MAP_HALF;
            let mut ix = g.coord(origin.x) as i64;
            let mut iz = g.coord(origin.z) as i64;
            let axis = |d: f32, gpos: f32, i: i64| -> (i64, f32, f32) {
                if d > 0.0 {
                    (1, ((i + 1) as f32 * GRID_CELL - gpos) / d, GRID_CELL / d)
                } else if d < 0.0 {
                    (-1, (i as f32 * GRID_CELL - gpos) / d, -GRID_CELL / d)
                } else {
                    (0, f32::INFINITY, f32::INFINITY)
                }
            };
            let (sx, mut tmx, tdx) = axis(dir.x, gx, ix);
            let (sz, mut tmz, tdz) = axis(dir.z, gz, iz);

            // Precompute ray reciprocals and 2D horizontal terms once for all shapes along this ray.
            let has_box = [dir.x.abs() >= 1e-12, dir.y.abs() >= 1e-12, dir.z.abs() >= 1e-12];
            let inv_box = [
                if has_box[0] { 1.0 / dir.x } else { 0.0 },
                if has_box[1] { 1.0 / dir.y } else { 0.0 },
                if has_box[2] { 1.0 / dir.z } else { 0.0 },
            ];
            let d_xz = Vec2::new(dir.x, dir.z);
            let d_xz_len2 = d_xz.length_squared();
            let has_y_cyl = dir.y.abs() > 1e-12;

            // Zero-allocation DDA: re-testing the small fraction of obstacles straddling a cell
            // boundary is idempotent for `consider(t)` and far faster than heap-allocating +
            // scanning a `tested: Vec<u32>` on every raycast.
            loop {
                for &i in g.cell(ix as usize, iz as usize) {
                    let hit_t = match map.obstacles[i as usize].shape {
                        Shape::Box { center, half } => {
                            ray_box_precomp(origin, has_box, inv_box, center - half, center + half, best)
                        }
                        Shape::Cylinder { center, radius, height } => ray_vcylinder_precomp(
                            origin,
                            dir,
                            d_xz,
                            d_xz_len2,
                            has_y_cyl,
                            center,
                            radius,
                            0.0,
                            height,
                            best,
                        ),
                    };
                    if let Some(t) = hit_t {
                        consider(t, &mut best, &mut hit);
                        if best == 0.0 {
                            break;
                        }
                    }
                }
                let t_next = tmx.min(tmz);
                if best <= t_next {
                    break;
                }
                if tmx < tmz {
                    ix += sx;
                    tmx += tdx;
                } else {
                    iz += sz;
                    tmz += tdz;
                }
                if ix < 0 || iz < 0 || ix >= dim || iz >= dim {
                    break;
                }
            }
        }
    }

    hit.then(|| RayHit { dist: best, point: origin + dir * best })
}

/// Ray vs one obstacle shape (solid). Distance along the ray, if hit.
pub fn ray_shape(shape: &Shape, origin: Vec3, dir: Vec3) -> Option<f32> {
    match *shape {
        Shape::Box { center, half } => ray_box(origin, dir, center - half, center + half),
        Shape::Cylinder { center, radius, height } => ray_vcylinder(origin, dir, center, radius, 0.0, height),
    }
}

#[inline(always)]
fn ray_box_precomp(origin: Vec3, has: [bool; 3], inv: [f32; 3], mn: Vec3, mx: Vec3, max_t: f32) -> Option<f32> {
    let mut t0 = 0.0f32;
    let mut t1 = max_t;

    // Test X and Z slabs before Y: horizontal rays reject most arena obstacles on XZ.
    if has[0] {
        let ta = (mn.x - origin.x) * inv[0];
        let tb = (mx.x - origin.x) * inv[0];
        t0 = t0.max(ta.min(tb));
        t1 = t1.min(ta.max(tb));
        if t0 > t1 {
            return None;
        }
    } else if origin.x < mn.x || origin.x > mx.x {
        return None;
    }

    if has[2] {
        let ta = (mn.z - origin.z) * inv[2];
        let tb = (mx.z - origin.z) * inv[2];
        t0 = t0.max(ta.min(tb));
        t1 = t1.min(ta.max(tb));
        if t0 > t1 {
            return None;
        }
    } else if origin.z < mn.z || origin.z > mx.z {
        return None;
    }

    if has[1] {
        let ta = (mn.y - origin.y) * inv[1];
        let tb = (mx.y - origin.y) * inv[1];
        t0 = t0.max(ta.min(tb));
        t1 = t1.min(ta.max(tb));
        if t0 > t1 {
            return None;
        }
    } else if origin.y < mn.y || origin.y > mx.y {
        return None;
    }

    Some(t0)
}

/// Slab test. Returns the entry distance (0 if the origin is inside).
pub fn ray_box(origin: Vec3, dir: Vec3, mn: Vec3, mx: Vec3) -> Option<f32> {
    let has = [dir.x.abs() >= 1e-12, dir.y.abs() >= 1e-12, dir.z.abs() >= 1e-12];
    let inv = [
        if has[0] { 1.0 / dir.x } else { 0.0 },
        if has[1] { 1.0 / dir.y } else { 0.0 },
        if has[2] { 1.0 / dir.z } else { 0.0 },
    ];
    ray_box_precomp(origin, has, inv, mn, mx, f32::INFINITY)
}

#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn ray_vcylinder_precomp(
    origin: Vec3,
    dir: Vec3,
    d_xz: Vec2,
    a: f32,
    has_y: bool,
    c: Vec2,
    r: f32,
    y0: f32,
    y1: f32,
    max_t: f32,
) -> Option<f32> {
    let o = Vec2::new(origin.x, origin.z) - c;
    let r2 = r * r;
    let o2 = o.length_squared();

    if o2 <= r2 {
        if origin.y >= y0 && origin.y <= y1 {
            return Some(0.0);
        }
        if !has_y {
            return None;
        }
        let cap = if origin.y > y1 {
            if dir.y >= 0.0 {
                return None;
            }
            y1
        } else {
            if dir.y <= 0.0 {
                return None;
            }
            y0
        };
        let t = (cap - origin.y) / dir.y;
        return (t >= 0.0 && t <= max_t && (o + d_xz * t).length_squared() <= r2).then_some(t);
    }

    // Ray starts outside the infinite cylinder in XZ (o2 > r2).
    if a <= 1e-12 {
        return None;
    }
    let b = o.dot(d_xz);
    if b >= 0.0 {
        return None;
    }
    let cc = o2 - r2;
    let disc = b * b - a * cc;
    if disc < 0.0 {
        return None;
    }
    // Reject cylinders strictly beyond `max_t` without calling `sqrt`.
    let rem = -b - a * max_t;
    if rem > 0.0 && rem * rem > disc * (1.0 + 1e-4) {
        return None;
    }

    let t = (-b - disc.sqrt()) / a;
    if t < 0.0 || t > max_t {
        return None;
    }
    let y = origin.y + dir.y * t;
    if y >= y0 && y <= y1 {
        return Some(t);
    }
    // Missed side wall above or below; only the single reachable cap can be hit.
    if !has_y {
        return None;
    }
    let cap = if y > y1 {
        if dir.y >= 0.0 {
            return None;
        }
        y1
    } else {
        if dir.y <= 0.0 {
            return None;
        }
        y0
    };
    let t_cap = (cap - origin.y) / dir.y;
    (t_cap >= 0.0 && t_cap <= max_t && (o + d_xz * t_cap).length_squared() <= r2).then_some(t_cap)
}

/// Ray vs a solid vertical cylinder (XZ center `c`, radius `r`, y in [y0, y1]) with caps.
pub fn ray_vcylinder(origin: Vec3, dir: Vec3, c: Vec2, r: f32, y0: f32, y1: f32) -> Option<f32> {
    let d_xz = Vec2::new(dir.x, dir.z);
    ray_vcylinder_precomp(origin, dir, d_xz, d_xz.length_squared(), dir.y.abs() > 1e-12, c, r, y0, y1, f32::INFINITY)
}

/// Ray vs a player's hit cylinder (radius `PLAYER_HIT_RADIUS`, height `PLAYER_HEIGHT`, base at
/// `player_pos`). Returns (distance, headshot).
pub fn raycast_player(origin: Vec3, dir: Vec3, max_dist: f32, player_pos: Vec3) -> Option<(f32, bool)> {
    if max_dist.is_nan() || max_dist < 0.0 || !origin.is_finite() || !dir.is_finite() || !player_pos.is_finite() {
        return None;
    }
    let d_xz = Vec2::new(dir.x, dir.z);
    let t = ray_vcylinder_precomp(
        origin,
        dir,
        d_xz,
        d_xz.length_squared(),
        dir.y.abs() > 1e-12,
        Vec2::new(player_pos.x, player_pos.z),
        PLAYER_HIT_RADIUS,
        player_pos.y,
        player_pos.y + PLAYER_HEIGHT,
        max_dist,
    )?;
    let y = origin.y + dir.y * t;
    Some((t, y > player_pos.y + HEADSHOT_HEIGHT))
}

/// Resolve one pellet up to the first world obstruction or range limit.
/// Supply each player once (as in an ECS query). Only the Pipe Rifle penetrates.
pub fn shot_hits<T: Copy>(
    weapon: WeaponKind,
    origin: Vec3,
    dir: Vec3,
    limit: f32,
    targets: impl IntoIterator<Item = (T, Vec3)>,
) -> [Option<(T, f32, bool)>; 2] {
    let mut hits: [Option<(T, f32, bool)>; 2] = [None, None];
    if limit.is_nan() || limit < 0.0 || !origin.is_finite() || !dir.is_finite() {
        return hits;
    }
    let penetrates = weapon == WeaponKind::Sniper;
    let d_xz = Vec2::new(dir.x, dir.z);
    let d_xz_len2 = d_xz.length_squared();
    let has_y = dir.y.abs() > 1e-12;
    let mut cur_limit = limit;

    for (id, pos) in targets {
        if !pos.is_finite() {
            continue;
        }
        let Some(dist) = ray_vcylinder_precomp(
            origin,
            dir,
            d_xz,
            d_xz_len2,
            has_y,
            Vec2::new(pos.x, pos.z),
            PLAYER_HIT_RADIUS,
            pos.y,
            pos.y + PLAYER_HEIGHT,
            cur_limit,
        ) else {
            continue;
        };
        let head = origin.y + dir.y * dist > pos.y + HEADSHOT_HEIGHT;
        let hit = Some((id, dist, head));
        if hits[0].is_none_or(|(_, d, _)| dist <= d) {
            if penetrates {
                hits[1] = hits[0];
            }
            hits[0] = hit;
        } else if penetrates && hits[1].is_none_or(|(_, d, _)| dist <= d) {
            hits[1] = hit;
        }
        cur_limit = if penetrates {
            hits[1].map_or(limit, |(_, d, _)| d)
        } else {
            hits[0].map_or(limit, |(_, d, _)| d)
        };
    }
    hits
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::SplitMix64;

    fn aligned_targets() -> [(u8, Vec3); 3] {
        [(3, Vec3::X * 15.0), (1, Vec3::X * 5.0), (2, Vec3::X * 10.0)]
    }

    #[test]
    fn shot_hits_sniper_nearest_two_in_order() {
        let hits = shot_hits(WeaponKind::Sniper, Vec3::Y, Vec3::X, 20.0, aligned_targets());
        assert_eq!(hits.map(|hit| hit.map(|h| h.0)), [Some(1), Some(2)]);
    }

    #[test]
    fn shot_hits_sniper_stops_at_obstruction() {
        let hits = shot_hits(WeaponKind::Sniper, Vec3::Y, Vec3::X, 7.0, aligned_targets());
        assert_eq!(hits.map(|hit| hit.map(|h| h.0)), [Some(1), None]);
    }

    #[test]
    fn shot_hits_ordinary_rifle_nearest_only() {
        let hits = shot_hits(WeaponKind::Rifle, Vec3::Y, Vec3::X, 20.0, aligned_targets());
        assert_eq!(hits.map(|hit| hit.map(|h| h.0)), [Some(1), None]);
    }

    /// Unoptimized reference ray vs vertical cylinder for bit-exactness verification.
    fn ref_ray_vcylinder(origin: Vec3, dir: Vec3, c: Vec2, r: f32, y0: f32, y1: f32) -> Option<f32> {
        let o = Vec2::new(origin.x, origin.z) - c;
        let d = Vec2::new(dir.x, dir.z);
        let r2 = r * r;
        if o.length_squared() <= r2 && origin.y >= y0 && origin.y <= y1 {
            return Some(0.0);
        }
        let mut best: Option<f32> = None;
        let mut take = |t: f32| {
            if t >= 0.0 && best.is_none_or(|b| t < b) {
                best = Some(t);
            }
        };
        let a = d.length_squared();
        if a > 1e-12 {
            let b = o.dot(d);
            let cc = o.length_squared() - r2;
            let disc = b * b - a * cc;
            if disc >= 0.0 {
                let t = (-b - disc.sqrt()) / a;
                let y = origin.y + dir.y * t;
                if t >= 0.0 && y >= y0 && y <= y1 {
                    take(t);
                }
            }
        }
        if dir.y.abs() > 1e-12 {
            for cap in [y0, y1] {
                let t = (cap - origin.y) / dir.y;
                if t >= 0.0 && (o + d * t).length_squared() <= r2 {
                    take(t);
                }
            }
        }
        best
    }

    /// Unoptimized reference `raycast_world` using `tested: Vec<u32>` and `ray_shape`.
    fn ref_raycast_world(map: &WorldMap, origin: Vec3, dir: Vec3, max_dist: f32) -> Option<RayHit> {
        if max_dist.is_nan() || max_dist <= 0.0 || !origin.is_finite() || !dir.is_finite() {
            return None;
        }
        let mut best = max_dist;
        let mut hit = false;
        let consider = |t: f32, best: &mut f32, hit: &mut bool| {
            if t >= 0.0 && t <= *best {
                *best = t;
                *hit = true;
            }
        };
        if origin.y <= 0.0 {
            consider(0.0, &mut best, &mut hit);
        } else if dir.y < 0.0 {
            consider(-origin.y / dir.y, &mut best, &mut hit);
        }
        for (o, d) in [(origin.x, dir.x), (origin.z, dir.z)] {
            if o.abs() >= MAP_HALF {
                consider(0.0, &mut best, &mut hit);
            } else if d > 0.0 {
                consider((MAP_HALF - o) / d, &mut best, &mut hit);
            } else if d < 0.0 {
                consider((-MAP_HALF - o) / d, &mut best, &mut hit);
            }
        }
        if best > 0.0 && map.grid.dim > 0 {
            let g = &map.grid;
            let dim = g.dim as i64;
            let gx = origin.x + MAP_HALF;
            let gz = origin.z + MAP_HALF;
            let mut ix = g.coord(origin.x) as i64;
            let mut iz = g.coord(origin.z) as i64;
            let axis = |d: f32, gpos: f32, i: i64| -> (i64, f32, f32) {
                if d > 0.0 {
                    (1, ((i + 1) as f32 * GRID_CELL - gpos) / d, GRID_CELL / d)
                } else if d < 0.0 {
                    (-1, (i as f32 * GRID_CELL - gpos) / d, -GRID_CELL / d)
                } else {
                    (0, f32::INFINITY, f32::INFINITY)
                }
            };
            let (sx, mut tmx, tdx) = axis(dir.x, gx, ix);
            let (sz, mut tmz, tdz) = axis(dir.z, gz, iz);
            let mut tested: Vec<u32> = Vec::new();
            loop {
                for &i in g.cell(ix as usize, iz as usize) {
                    if tested.contains(&i) {
                        continue;
                    }
                    tested.push(i);
                    let t = match map.obstacles[i as usize].shape {
                        Shape::Box { center, half } => ray_box(origin, dir, center - half, center + half),
                        Shape::Cylinder { center, radius, height } => {
                            ref_ray_vcylinder(origin, dir, center, radius, 0.0, height)
                        }
                    };
                    if let Some(t) = t {
                        consider(t, &mut best, &mut hit);
                    }
                }
                let t_next = tmx.min(tmz);
                if best <= t_next {
                    break;
                }
                if tmx < tmz {
                    ix += sx;
                    tmx += tdx;
                } else {
                    iz += sz;
                    tmz += tdz;
                }
                if ix < 0 || iz < 0 || ix >= dim || iz >= dim {
                    break;
                }
            }
        }
        hit.then(|| RayHit { dist: best, point: origin + dir * best })
    }

    #[test]
    fn optimized_raycast_world_is_bit_exact_with_reference() {
        let map = WorldMap::generate(42);
        let mut rng = SplitMix64::new(0xC0BA_7001);
        for k in 0..3_000usize {
            let (o, d, max_d) = match k % 8 {
                0 => (
                    Vec3::new(((k % 29) as f32 - 14.0) * 20.0, rng.range_f32(0.5, 3.0), rng.range_f32(-290.0, 290.0)),
                    Vec3::new(rng.range_f32(-1.0, 1.0), rng.range_f32(-0.1, 0.1), rng.range_f32(-1.0, 1.0)).normalize(),
                    300.0,
                ),
                1 => (
                    Vec3::new(rng.range_f32(-290.0, 290.0), rng.range_f32(0.5, 40.0), rng.range_f32(-290.0, 290.0)),
                    if k % 2 == 0 { Vec3::NEG_Y } else { Vec3::Y },
                    100.0,
                ),
                2 => (
                    Vec3::new(rng.range_f32(-305.0, 305.0), rng.range_f32(-1.0, 5.0), rng.range_f32(-305.0, 305.0)),
                    Vec3::new(rng.range_f32(-1.0, 1.0), rng.range_f32(-0.3, 0.3), rng.range_f32(-1.0, 1.0)).normalize(),
                    200.0,
                ),
                _ => (
                    Vec3::new(rng.range_f32(-295.0, 295.0), rng.range_f32(0.5, 10.0), rng.range_f32(-295.0, 295.0)),
                    Vec3::new(rng.range_f32(-1.0, 1.0), rng.range_f32(-0.2, 0.2), rng.range_f32(-1.0, 1.0)).normalize(),
                    300.0,
                ),
            };
            let got = raycast_world(&map, o, d, max_d);
            let want = ref_raycast_world(&map, o, d, max_d);
            match (got, want) {
                (Some(g), Some(w)) => {
                    assert_eq!(g.dist.to_bits(), w.dist.to_bits(), "dist mismatch at k={k}");
                    assert_eq!(g.point.x.to_bits(), w.point.x.to_bits(), "point.x mismatch at k={k}");
                    assert_eq!(g.point.y.to_bits(), w.point.y.to_bits(), "point.y mismatch at k={k}");
                    assert_eq!(g.point.z.to_bits(), w.point.z.to_bits(), "point.z mismatch at k={k}");
                }
                (None, None) => {}
                _ => panic!("hit mismatch at k={k}: got={got:?} want={want:?}"),
            }
        }
    }

    #[test]
    fn raycast_and_shot_hits_handle_non_finite_and_invalid_limits() {
        let map = WorldMap::from_obstacles(0, Vec::new(), Vec::new());
        assert!(raycast_world(&map, Vec3::Y, Vec3::X, f32::NAN).is_none());
        assert!(raycast_world(&map, Vec3::Y, Vec3::X, -1.0).is_none());
        assert!(raycast_world(&map, Vec3::Y, Vec3::X, 0.0).is_none());
        assert!(raycast_world(&map, Vec3::NAN, Vec3::X, 10.0).is_none());
        assert!(raycast_world(&map, Vec3::Y, Vec3::ZERO, 10.0).is_none());

        // raycast_player / shot_hits must reject NaN and negative max_dist.
        let p = Vec3::new(5.0, 0.0, 0.0);
        assert!(raycast_player(Vec3::Y, Vec3::X, f32::NAN, p).is_none());
        assert!(raycast_player(Vec3::Y, Vec3::X, -1.0, p).is_none());
        assert_eq!(shot_hits(WeaponKind::Rifle, Vec3::Y, Vec3::X, f32::NAN, [(1u8, p)]), [None, None]);
        assert_eq!(shot_hits(WeaponKind::Sniper, Vec3::Y, Vec3::X, -5.0, [(1u8, p)]), [None, None]);
    }
}
