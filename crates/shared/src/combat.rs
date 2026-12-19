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
    let mut best = max_dist;
    let mut hit = false;
    let consider = |t: f32, best: &mut f32, hit: &mut bool| {
        if t >= 0.0 && t <= *best {
            *best = t;
            *hit = true;
        }
    };

    // Ground plane.
    if origin.y <= 0.0 {
        consider(0.0, &mut best, &mut hit);
    } else if dir.y < 0.0 {
        consider(-origin.y / dir.y, &mut best, &mut hit);
    }
    // Boundary walls (infinitely tall planes).
    for (o, d) in [(origin.x, dir.x), (origin.z, dir.z)] {
        if o.abs() >= MAP_HALF {
            consider(0.0, &mut best, &mut hit);
        } else if d > 0.0 {
            consider((MAP_HALF - o) / d, &mut best, &mut hit);
        } else if d < 0.0 {
            consider((-MAP_HALF - o) / d, &mut best, &mut hit);
        }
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
            let mut tested: Vec<u32> = Vec::new();
            loop {
                for &i in g.cell(ix as usize, iz as usize) {
                    if tested.contains(&i) {
                        continue;
                    }
                    tested.push(i);
                    if let Some(t) = ray_shape(&map.obstacles[i as usize].shape, origin, dir) {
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

/// Slab test. Returns the entry distance (0 if the origin is inside).
pub fn ray_box(origin: Vec3, dir: Vec3, mn: Vec3, mx: Vec3) -> Option<f32> {
    let mut t0 = 0.0f32;
    let mut t1 = f32::INFINITY;
    for a in 0..3 {
        let (o, d, lo, hi) = (origin[a], dir[a], mn[a], mx[a]);
        if d.abs() < 1e-12 {
            if o < lo || o > hi {
                return None;
            }
        } else {
            let inv = 1.0 / d;
            let mut ta = (lo - o) * inv;
            let mut tb = (hi - o) * inv;
            if ta > tb {
                std::mem::swap(&mut ta, &mut tb);
            }
            t0 = t0.max(ta);
            t1 = t1.min(tb);
            if t0 > t1 {
                return None;
            }
        }
    }
    Some(t0)
}

/// Ray vs a solid vertical cylinder (XZ center `c`, radius `r`, y in [y0, y1]) with caps.
pub fn ray_vcylinder(origin: Vec3, dir: Vec3, c: Vec2, r: f32, y0: f32, y1: f32) -> Option<f32> {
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
    // Side.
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
    // Caps.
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

/// Ray vs a player's hit cylinder (radius `PLAYER_HIT_RADIUS`, height `PLAYER_HEIGHT`, base at
/// `player_pos`). Returns (distance, headshot).
pub fn raycast_player(origin: Vec3, dir: Vec3, max_dist: f32, player_pos: Vec3) -> Option<(f32, bool)> {
    if !origin.is_finite() || !dir.is_finite() || !player_pos.is_finite() {
        return None;
    }
    let t = ray_vcylinder(
        origin,
        dir,
        Vec2::new(player_pos.x, player_pos.z),
        PLAYER_HIT_RADIUS,
        player_pos.y,
        player_pos.y + PLAYER_HEIGHT,
    )?;
    if t > max_dist {
        return None;
    }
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
    let mut hits = [None, None];
    let penetrates = weapon == WeaponKind::Sniper;
    for (id, pos) in targets {
        let Some((dist, head)) = raycast_player(origin, dir, limit, pos) else { continue };
        let hit = Some((id, dist, head));
        if hits[0].is_none_or(|(_, d, _)| dist <= d) {
            if penetrates {
                hits[1] = hits[0];
            }
            hits[0] = hit;
        } else if penetrates && hits[1].is_none_or(|(_, d, _)| dist <= d) {
            hits[1] = hit;
        }
    }
    hits
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
