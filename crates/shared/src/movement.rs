use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::consts::*;
use crate::map::{Shape, WorldMap};

/// Client -> server input, sent at `TICK_HZ`. Also the input for client-side prediction.
///
/// Yaw convention (Bevy-style): yaw = 0 faces -Z; positive yaw rotates counter-clockwise
/// around +Y (i.e. `Quat::from_rotation_y(yaw)`). Positive pitch looks up.
#[derive(Event, Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PlayerInput {
    pub seq: u32,
    /// x = right, y = forward (relative to yaw). Length <= 1.
    pub move_dir: Vec2,
    pub yaw: f32,
    pub pitch: f32,
    pub sprint: bool,
    pub jump: bool,
    pub interact: bool,
    /// Held slide input: starts a slide while sprint-moving forward/strafing on ground.
    pub slide: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MoveState {
    pub pos: Vec3,
    pub vel_y: f32,
    pub grounded: bool,
    /// Horizontal (XZ) velocity. Simulated, not instant: accelerates/stops over time.
    pub vel_xz: Vec2,
    /// Time left in the active slide (0 = not sliding).
    pub slide_left: f32,
    /// Time until another slide may start (0 = ready).
    pub slide_cd: f32,
}

/// Composable Crownfall constraints. Pass the default in standard mode. Inputs
/// are copied, never rewritten in the network/reconciliation history.
#[derive(Clone, Copy, Debug, Default)]
pub struct MovementModifiers {
    pub carrying: bool,
    pub snared: bool,
    pub downed: bool,
    pub healing: bool,
}

impl MovementModifiers {
    pub fn constrained(self) -> bool {
        self.carrying || self.snared || self.downed || self.healing
    }

    pub fn speed_scale(self) -> f32 {
        (if self.carrying { 1.0 - crate::esports::RELAY_CARRIER_SLOW } else { 1.0 })
            * (if self.snared { crate::utility::SNARE_SPEED } else { 1.0 })
            * (if self.downed { crate::downed::CRAWL_SPEED / WALK_SPEED } else { 1.0 })
            * (if self.healing { 0.8 } else { 1.0 })
    }

    pub fn input(self, mut raw: PlayerInput) -> PlayerInput {
        if !self.constrained() {
            return raw;
        }
        // Clamp the raw wish once, before multiplying every applicable slow.
        raw.move_dir = if raw.move_dir.is_finite() {
            raw.move_dir.clamp_length_max(1.0) * self.speed_scale()
        } else {
            Vec2::ZERO
        };
        raw.slide = false;
        if self.downed || self.healing {
            raw.sprint = false;
        }
        if self.downed {
            raw.jump = false;
        }
        raw
    }

    /// Maximum retained momentum, independent of analog input magnitude.
    /// Uses the same sprint eligibility as the simulation.
    pub fn speed_cap(self, raw: &PlayerInput) -> f32 {
        let input = self.input(*raw);
        let sprinting = input.sprint && wish_dir(&input).length_squared() > 0.01
            && input.move_dir.y >= -0.05;
        (if sprinting { SPRINT_SPEED } else { WALK_SPEED }) * self.speed_scale()
    }

    pub fn constrain(self, state: &mut MoveState, raw: &PlayerInput) {
        if self.constrained() {
            state.slide_left = 0.0;
            state.vel_xz = if state.vel_xz.is_finite() {
                state.vel_xz.clamp_length_max(self.speed_cap(raw))
            } else {
                Vec2::ZERO
            };
        }
    }
}

/// Horizontal forward unit vector for `yaw`.
pub fn yaw_forward(yaw: f32) -> Vec3 {
    let (s, c) = yaw.sin_cos();
    Vec3::new(-s, 0.0, -c)
}

/// Horizontal right unit vector for `yaw`.
pub fn yaw_right(yaw: f32) -> Vec3 {
    let (s, c) = yaw.sin_cos();
    Vec3::new(c, 0.0, -s)
}

/// Unit look direction for `yaw` + `pitch`.
pub fn look_dir(yaw: f32, pitch: f32) -> Vec3 {
    let (sy, cy) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    Vec3::new(-sy * cp, sp, -cy * cp)
}

/// Horizontal (XZ) wish direction for `input`, length <= 1.
fn wish_dir(input: &PlayerInput) -> Vec2 {
    let md = if input.move_dir.is_finite() { input.move_dir } else { Vec2::ZERO };
    if md.x == 0.0 && md.y == 0.0 {
        return Vec2::ZERO;
    }
    let yaw = if input.yaw.is_finite() { input.yaw } else { 0.0 };
    let (s, c) = yaw.sin_cos();
    let w = Vec2::new(c, -s) * md.x + Vec2::new(-s, -c) * md.y;
    let len2 = w.length_squared();
    if len2 > 1.0 { w * len2.sqrt().recip() } else { w }
}

fn sanitize_dt(dt: f32) -> f32 {
    if dt.is_finite() { dt.clamp(0.0, 0.1) } else { 0.0 }
}

/// Pushes a circle at `p` (radius PLAYER_RADIUS) out of one obstacle footprint. Returns the new
/// position.
#[inline]
fn push_out(shape: &Shape, p: Vec2) -> Vec2 {
    let r = PLAYER_RADIUS;
    match *shape {
        Shape::Box { center, half } => {
            let mn = Vec2::new(center.x - half.x, center.z - half.z);
            let mx = Vec2::new(center.x + half.x, center.z + half.z);
            let q = p.clamp(mn, mx);
            let d = p - q;
            let len2 = d.length_squared();
            if len2 >= r * r {
                p
            } else if len2 > 1e-12 {
                q + d / len2.sqrt() * r
            } else {
                // Center inside the box: leave through the nearest face.
                let pens = [p.x - mn.x, mx.x - p.x, p.y - mn.y, mx.y - p.y];
                let mut best = 0;
                for i in 1..4 {
                    if pens[i] < pens[best] {
                        best = i;
                    }
                }
                match best {
                    0 => Vec2::new(mn.x - r, p.y),
                    1 => Vec2::new(mx.x + r, p.y),
                    2 => Vec2::new(p.x, mn.y - r),
                    _ => Vec2::new(p.x, mx.y + r),
                }
            }
        }
        Shape::Cylinder { center, radius, .. } => {
            let d = p - center;
            let min = radius + r;
            let len2 = d.length_squared();
            if len2 >= min * min {
                p
            } else if len2 > 1e-12 {
                center + d / len2.sqrt() * min
            } else {
                center + Vec2::new(min, 0.0)
            }
        }
    }
}

#[inline]
fn push_out_of_river(p: Vec2) -> Vec2 {
    if p.x.abs() <= BRIDGE_HALF_WIDTH || p.y.abs() <= BRIDGE_HALF_WIDTH {
        return p;
    }
    const INNER: f32 = RIVER_INNER - PLAYER_RADIUS;
    const OUTER: f32 = RIVER_OUTER + PLAYER_RADIUS;
    // Fast-path: reject >98% of the map without calling `sqrt`.
    // For INNER = 69.6 and OUTER = 82.4, IEEE-754 guarantees:
    //   len2 <= INNER^2 => sqrt(len2) <= INNER, and
    //   len2 >= OUTER^2 => sqrt(len2) >= OUTER.
    let len2 = p.length_squared();
    if len2 <= INNER * INNER || len2 >= OUTER * OUTER {
        return p;
    }
    let len = len2.sqrt();
    if len <= INNER || len >= OUTER {
        return p;
    }
    let target = if len - INNER < OUTER - len { INNER } else { OUTER };
    p * (target / len)
}

#[inline]
fn clamp_to_walls(p: Vec2) -> Vec2 {
    let lim = MAP_HALF - PLAYER_RADIUS;
    p.clamp(Vec2::splat(-lim), Vec2::splat(lim))
}

#[inline]
fn overlaps_vertically(shape: &Shape, y: f32) -> bool {
    let (y0, y1) = shape.y_range();
    y0 < y + PLAYER_HEIGHT && y1 > y
}

/// Visits every unique obstacle index in the grid cells intersecting `[center - radius, center + radius]`
/// in strict ascending index order with zero heap allocations for radii spanning <= 2 cells per axis
/// (always true for `PLAYER_RADIUS` since `2 * (PLAYER_RADIUS + 0.01) = 0.82 < GRID_CELL = 20.0`).
///
/// Relies on the `ObstacleGrid` invariant that every cell stores indices in strict ascending order.
#[inline]
fn for_each_obstacle_near(map: &WorldMap, center: Vec2, radius: f32, mut f: impl FnMut(usize)) {
    let g = &map.grid;
    if g.dim == 0 {
        return;
    }
    let x0 = g.coord(center.x - radius);
    let x1 = g.coord(center.x + radius);
    let z0 = g.coord(center.y - radius);
    let z1 = g.coord(center.y + radius);

    // Single-cell fast path (~92% of queries).
    if x0 == x1 && z0 == z1 {
        for &idx in g.cell(x0, z0) {
            f(idx as usize);
        }
        return;
    }
    // Two-cell sorted merge (~7.8% of queries) — zero heap allocation.
    if x0 == x1 && z1 == z0 + 1 {
        merge_two_cells(g.cell(x0, z0), g.cell(x0, z1), f);
        return;
    }
    if z0 == z1 && x1 == x0 + 1 {
        merge_two_cells(g.cell(x0, z0), g.cell(x1, z0), f);
        return;
    }
    // Four-cell sorted merge (2x2 corner, ~0.2% of queries) — zero heap allocation.
    if x1 == x0 + 1 && z1 == z0 + 1 {
        let mut slices = [
            g.cell(x0, z0),
            g.cell(x1, z0),
            g.cell(x0, z1),
            g.cell(x1, z1),
        ];
        merge_four_cells(&mut slices, f);
        return;
    }
    // General fallback for queries larger than GRID_CELL.
    for i in map.obstacles_near(center, radius) {
        f(i);
    }
}

#[inline]
fn merge_two_cells(a: &[u32], b: &[u32], mut f: impl FnMut(usize)) {
    let (mut ia, mut ib) = (0, 0);
    while ia < a.len() && ib < b.len() {
        let va = a[ia];
        let vb = b[ib];
        if va < vb {
            f(va as usize);
            ia += 1;
        } else if vb < va {
            f(vb as usize);
            ib += 1;
        } else {
            f(va as usize);
            ia += 1;
            ib += 1;
        }
    }
    while ia < a.len() {
        f(a[ia] as usize);
        ia += 1;
    }
    while ib < b.len() {
        f(b[ib] as usize);
        ib += 1;
    }
}

#[inline]
fn merge_four_cells(slices: &mut [&[u32]; 4], mut f: impl FnMut(usize)) {
    loop {
        let mut min_val = u32::MAX;
        let mut any = false;
        for s in slices.iter() {
            if let Some(&v) = s.first() && (!any || v < min_val) {
                min_val = v;
                any = true;
            }
        }
        if !any {
            return;
        }
        for s in slices.iter_mut() {
            if let Some(&v) = s.first() && v == min_val {
                *s = &s[1..];
            }
        }
        f(min_val as usize);
    }
}

/// True iff `shape.footprint_distance(p) >= min_dist`, avoiding `sqrt` via squared distance while
/// preserving bit-exact boundary semantics.
#[inline]
fn footprint_clear(shape: &Shape, p: Vec2, min_dist: f32, min_dist_sq: f32) -> bool {
    match *shape {
        Shape::Box { center, half } => {
            let mn = Vec2::new(center.x - half.x, center.z - half.z);
            let mx = Vec2::new(center.x + half.x, center.z + half.z);
            let q = p.clamp(mn, mx);
            p.distance_squared(q) >= min_dist_sq
        }
        Shape::Cylinder { center, radius, .. } => {
            let d2 = p.distance_squared(center);
            let req = radius + min_dist;
            let req2 = req * req;
            let eps = req2 * 1e-5;
            if d2 > req2 + eps {
                true
            } else if d2 < req2 - eps {
                false
            } else {
                (d2.sqrt() - radius).max(0.0) >= min_dist
            }
        }
    }
}

/// Runs `iterations` passes of push-out resolution (obstacles, river, walls) for a player whose
/// feet are at height `y`.
pub fn resolve_collisions(map: &WorldMap, mut p: Vec2, y: f32, iterations: usize) -> Vec2 {
    for _ in 0..iterations {
        let prev = p;
        for_each_obstacle_near(map, p, PLAYER_RADIUS + 0.01, |i| {
            let shape = &map.obstacles[i].shape;
            if overlaps_vertically(shape, y) {
                p = push_out(shape, p);
            }
        });
        p = push_out_of_river(p);
        p = clamp_to_walls(p);
        // Each iteration is a pure function of `(map, p, y)`: once `p` is bit-identical to the
        // previous pass, all remaining passes are guaranteed no-ops.
        if p.x.to_bits() == prev.x.to_bits() && p.y.to_bits() == prev.y.to_bits() {
            break;
        }
    }
    p
}

/// True if the player circle at `p` (feet at `y`) penetrates nothing (within a small tolerance).
pub fn is_position_free(map: &WorldMap, p: Vec2, y: f32) -> bool {
    if !p.is_finite() || !y.is_finite() {
        return false;
    }
    const TOL: f32 = 1e-3;
    const LIM: f32 = MAP_HALF - PLAYER_RADIUS + TOL;
    if p.x.abs() > LIM || p.y.abs() > LIM {
        return false;
    }
    let pushed = push_out_of_river(p);
    if pushed != p && pushed.distance(p) > TOL {
        return false;
    }
    let g = &map.grid;
    if g.dim == 0 {
        return true;
    }
    const MIN_DIST: f32 = PLAYER_RADIUS - TOL;
    const MIN_DIST_SQ: f32 = MIN_DIST * MIN_DIST;
    let x0 = g.coord(p.x - PLAYER_RADIUS);
    let x1 = g.coord(p.x + PLAYER_RADIUS);
    let z0 = g.coord(p.y - PLAYER_RADIUS);
    let z1 = g.coord(p.y + PLAYER_RADIUS);
    // `.all(...)` is idempotent on duplicate indices across adjacent cells, so we can scan cells
    // directly with zero heap allocation and short-circuit on the first hit.
    for iz in z0..=z1 {
        for ix in x0..=x1 {
            for &idx in g.cell(ix, iz) {
                let s = &map.obstacles[idx as usize].shape;
                if overlaps_vertically(s, y) && !footprint_clear(s, p, MIN_DIST, MIN_DIST_SQ) {
                    return false;
                }
            }
        }
    }
    true
}

fn move_horizontal(map: &WorldMap, mut p: Vec2, y: f32, delta: Vec2) -> Vec2 {
    let len2 = delta.length_squared();
    // Single sub-step fast path (covers 100% of normal 30Hz walking and sprinting ticks without
    // calling `sqrt`, division, or `ceil`). Exact in IEEE-754 for PLAYER_RADIUS = 0.4.
    if len2 <= PLAYER_RADIUS * PLAYER_RADIUS {
        return resolve_collisions(map, p + delta, y, 3);
    }
    let steps = ((len2.sqrt() / PLAYER_RADIUS).ceil() as usize).clamp(1, 64);
    let sub = delta / steps as f32;
    for _ in 0..steps {
        p = resolve_collisions(map, p + sub, y, 3);
    }
    p
}

/// Advances a grounded/jumping player by `dt`. Deterministic for a given (state, input, dt, map).
pub fn step_player(state: &mut MoveState, input: &PlayerInput, dt: f32, map: &WorldMap) {
    step_player_inner(state, input, dt, map, None);
}

/// Shared authoritative/predicted step. Cap before and after simulation, and
/// before displacement integration: air control otherwise restores full speed.
pub fn step_player_modified(
    state: &mut MoveState,
    raw: &PlayerInput,
    modifiers: MovementModifiers,
    dt: f32,
    map: &WorldMap,
) {
    if !modifiers.constrained() {
        step_player_inner(state, raw, dt, map, None);
        return;
    }
    let input = modifiers.input(*raw);
    let cap = {
        let sprinting = input.sprint && wish_dir(&input).length_squared() > 0.01 && input.move_dir.y >= -0.05;
        (if sprinting { SPRINT_SPEED } else { WALK_SPEED }) * modifiers.speed_scale()
    };
    state.slide_left = 0.0;
    state.vel_xz = if state.vel_xz.is_finite() { state.vel_xz.clamp_length_max(cap) } else { Vec2::ZERO };
    step_player_inner(state, &input, dt, map, Some(cap));
    state.slide_left = 0.0;
    state.vel_xz = if state.vel_xz.is_finite() { state.vel_xz.clamp_length_max(cap) } else { Vec2::ZERO };
}

fn step_player_inner(state: &mut MoveState, input: &PlayerInput, dt: f32, map: &WorldMap, momentum_cap: Option<f32>) {
    let dt = sanitize_dt(dt);
    if dt <= 0.0 {
        return;
    }
    let wish = wish_dir(input);
    let md_y = if input.move_dir.y.is_finite() { input.move_dir.y } else { 0.0 };
    // Full sprint speed forward, diagonal, or strafe — never nerfed in or near the zone.
    let sprinting = input.sprint && wish.length_squared() > 0.01 && md_y >= -0.05;
    let speed_cap = if sprinting { SPRINT_SPEED } else { WALK_SPEED };

    state.slide_cd = (state.slide_cd - dt).max(0.0);
    if !state.slide_left.is_finite() || state.slide_left < 0.0 {
        state.slide_left = 0.0;
    }
    let mut vel = state.vel_xz;
    if !vel.is_finite() {
        vel = Vec2::ZERO;
    }

    // Vertical.
    if state.grounded && input.jump {
        state.vel_y = JUMP_VELOCITY;
        state.grounded = false;
    }
    if state.grounded {
        state.vel_y = 0.0;
        state.pos.y = 0.0;
    } else {
        state.vel_y -= GRAVITY * dt;
        state.pos.y += state.vel_y * dt;
        if state.pos.y <= 0.0 {
            state.pos.y = 0.0;
            state.vel_y = 0.0;
            state.grounded = true;
        }
    }

    // Horizontal velocity: slide state machine, then acceleration model.
    let wish_len2 = wish.length_squared();
    if state.slide_left > 0.0 {
        if !state.grounded {
            // Jump-out (or otherwise airborne): the slide ends but momentum is kept.
            state.slide_left = 0.0;
        } else {
            state.slide_left -= dt;
            let sp = vel.length();
            if sp > 1e-5 {
                // Decaying speed.
                let new_sp = (sp - SLIDE_FRICTION * dt).max(0.0);
                // Limited steering: rotate the velocity toward the wish direction.
                let mut dir = vel / sp;
                if wish_len2 > 0.01 && new_sp > 1e-5 {
                    let wn = wish * wish_len2.sqrt().recip();
                    let dot = dir.dot(wn).clamp(-1.0, 1.0);
                    let ang = dot.acos();
                    if ang > 1e-5 {
                        let cross = dir.x * wn.y - dir.y * wn.x;
                        let t = cross.signum() * ang.min(SLIDE_STEER_RATE * dt);
                        let (s, c) = t.sin_cos();
                        dir = Vec2::new(dir.x * c - dir.y * s, dir.x * s + dir.y * c);
                    }
                }
                vel = dir * new_sp;
            }
            // The slide ends when its time runs out or friction bleeds it back to sprint speed.
            // Exact in IEEE-754 for SPRINT_SPEED = 11.5 (11.5^2 = 132.25 exact).
            if state.slide_left <= 0.0 || vel.length_squared() <= SPRINT_SPEED * SPRINT_SPEED {
                state.slide_left = 0.0;
            }
        }
    } else if state.grounded
        && input.slide
        && sprinting
        && state.slide_cd <= 0.0
        && vel.length_squared() >= WALK_SPEED * WALK_SPEED
    {
        // Slide initiation: instant boost above sprint along the current velocity.
        // Exact in IEEE-754 for WALK_SPEED = 5.8.
        state.slide_left = SLIDE_DURATION;
        state.slide_cd = SLIDE_DURATION + SLIDE_COOLDOWN;
        let v2 = vel.length_squared();
        let dir = if v2 > 1e-4 { vel * v2.sqrt().recip() } else { wish * wish_len2.sqrt().recip() };
        vel = dir * SLIDE_BOOST_SPEED;
    }

    if state.slide_left == 0.0 {
        if state.grounded {
            let target = wish * speed_cap;
            let rate = if wish_len2 > 0.01 { GROUND_ACCEL } else { GROUND_DECEL };
            vel = move_toward(vel, target, rate * dt);
        } else if wish_len2 > 0.01 {
            // Air control: never bleeds speed (jump-outs keep slide momentum), gentle steering.
            let sp = vel.length();
            let target = (wish * wish_len2.sqrt().recip()) * sp.max(speed_cap);
            vel = move_toward(vel, target, AIR_ACCEL * dt);
        }
    }

    if let Some(cap) = momentum_cap {
        vel = vel.clamp_length_max(cap);
    }

    // Integration through the collision-aware substeps; the velocity then reflects what the
    // collision resolution actually allowed, so walls kill the velocity component into them.
    let p = Vec2::new(state.pos.x, state.pos.z);
    let np = move_horizontal(map, p, state.pos.y, vel * dt);
    state.pos.x = np.x;
    state.pos.z = np.y;
    state.vel_xz = (np - p) / dt;
}

/// Moves `vel` toward `target` by at most `max_delta` (exact snap inside the radius).
#[inline]
fn move_toward(vel: Vec2, target: Vec2, max_delta: f32) -> Vec2 {
    let d = target - vel;
    let len2 = d.length_squared();
    // Fast path (>90% of grounded ticks at steady walk/sprint/idle): avoid `sqrt` when already
    // within `max_delta` of `target` (1e-5 relative guard keeps boundary rounding bit-exact).
    if len2 < 1e-12 || (max_delta > 0.0 && len2 < max_delta * max_delta * (1.0 - 1e-5)) {
        return target;
    }
    let len = len2.sqrt();
    if len <= max_delta || len < 1e-6 {
        target
    } else {
        vel + d / len * max_delta
    }
}

/// Advances a dropping (parachuting) player. Returns true on the tick it lands (state.pos.y == 0).
pub fn step_drop(state: &mut MoveState, input: &PlayerInput, dt: f32, map: &WorldMap) -> bool {
    let dt = sanitize_dt(dt);
    let wish = wish_dir(input);
    let p = Vec2::new(state.pos.x, state.pos.z) + wish * DROP_STEER_SPEED * dt;
    let mut p = clamp_to_walls(p);
    state.pos.y -= DROP_FALL_SPEED * dt;
    state.vel_y = -DROP_FALL_SPEED;
    state.grounded = false;
    let landed = state.pos.y <= 0.0;
    if landed {
        state.pos.y = 0.0;
        state.vel_y = 0.0;
        state.grounded = true;
        p = resolve_collisions(map, p, 0.0, 8);
        if !is_position_free(map, p, 0.0) {
            p = nearest_free_spot(map, p);
        }
    }
    state.pos.x = p.x;
    state.pos.z = p.y;
    landed
}

/// Deterministic ring search for the closest free spot around `p` (landing fallback).
fn nearest_free_spot(map: &WorldMap, p: Vec2) -> Vec2 {
    const D: f32 = std::f32::consts::FRAC_1_SQRT_2;
    let dirs = [
        Vec2::X,
        Vec2::NEG_X,
        Vec2::Y,
        Vec2::NEG_Y,
        Vec2::new(D, D),
        Vec2::new(-D, D),
        Vec2::new(D, -D),
        Vec2::new(-D, -D),
    ];
    for ring in 1..=120 {
        for d in dirs {
            let c = resolve_collisions(map, clamp_to_walls(p + d * ring as f32), 0.0, 4);
            if is_position_free(map, c, 0.0) {
                return c;
            }
        }
    }
    p
}

#[cfg(test)]
mod modifier_tests {
    use super::*;

    fn modifiers() -> [MovementModifiers; 5] {
        [
            MovementModifiers { carrying: true, ..default() },
            MovementModifiers { snared: true, ..default() },
            MovementModifiers { downed: true, ..default() },
            MovementModifiers { healing: true, ..default() },
            MovementModifiers { carrying: true, snared: true, ..default() },
        ]
    }

    #[test]
    fn clamp_once_then_compose_without_mutating_raw_input() {
        let all = MovementModifiers { carrying: true, snared: true, downed: true, healing: true };
        let scale = (1.0 - crate::esports::RELAY_CARRIER_SLOW)
            * crate::utility::SNARE_SPEED * crate::downed::CRAWL_SPEED / WALK_SPEED * 0.8;
        for md in [Vec2::Y, Vec2::ONE, Vec2::ONE * 1e6, Vec2::Y * 0.5] {
            let raw = PlayerInput { move_dir: md, sprint: true, jump: true, slide: true, seq: 17, ..default() };
            let adjusted = all.input(raw);
            assert!((adjusted.move_dir.length() - md.length().min(1.0) * scale).abs() < 1e-6);
            assert!(!adjusted.sprint && !adjusted.jump && !adjusted.slide);
            assert_eq!(adjusted.seq, raw.seq);
            assert_eq!(raw.move_dir, md);
            assert!(raw.sprint && raw.jump && raw.slide);
        }
    }

    #[test]
    fn constraints_cancel_active_slide_and_limit_displacement_and_retained_velocity() {
        let map = WorldMap::from_obstacles(1, vec![], vec![]);
        for modifiers in modifiers() {
            for grounded in [true, false] {
                for md in [Vec2::ZERO, Vec2::Y, Vec2::ONE * 8.0] {
                    let raw = PlayerInput { move_dir: md, sprint: true, slide: true, ..default() };
                    let mut state = MoveState {
                        pos: Vec3::Y * if grounded { 0.0 } else { 10.0 },
                        grounded,
                        vel_xz: Vec2::NEG_Y * SLIDE_BOOST_SPEED,
                        slide_left: SLIDE_DURATION,
                        ..default()
                    };
                    let cap = modifiers.speed_cap(&raw);
                    for _ in 0..12 {
                        let before = state.pos.xz();
                        step_player_modified(&mut state, &raw, modifiers, TICK_DT, &map);
                        assert_eq!(state.slide_left, 0.0);
                        assert!(state.vel_xz.length() <= cap + 1e-4, "{modifiers:?}");
                        assert!(state.pos.xz().distance(before) <= cap * TICK_DT + 1e-5, "{modifiers:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn snare_and_carrier_compose_at_steady_state() {
        let map = WorldMap::from_obstacles(1, vec![], vec![]);
        let modifiers = MovementModifiers { carrying: true, snared: true, ..default() };
        for sprint in [false, true] {
            let raw = PlayerInput { move_dir: Vec2::ONE * 8.0, sprint, slide: true, ..default() };
            let mut state = MoveState { grounded: true, ..default() };
            for _ in 0..20 {
                step_player_modified(&mut state, &raw, modifiers, TICK_DT, &map);
            }
            let base = if sprint { SPRINT_SPEED } else { WALK_SPEED };
            let expected = base * (1.0 - crate::esports::RELAY_CARRIER_SLOW) * crate::utility::SNARE_SPEED;
            assert!((state.vel_xz.length() - expected).abs() < 1e-4);
        }
    }

    #[test]
    fn downed_cannot_jump_or_sprint_and_healing_uses_walk_speed() {
        let map = WorldMap::from_obstacles(1, vec![], vec![]);
        let raw = PlayerInput { move_dir: Vec2::Y, sprint: true, jump: true, slide: true, ..default() };
        for modifiers in [
            MovementModifiers { downed: true, ..default() },
            MovementModifiers { healing: true, ..default() },
        ] {
            let mut state = MoveState { grounded: true, vel_xz: Vec2::NEG_Y * SLIDE_BOOST_SPEED, ..default() };
            step_player_modified(&mut state, &raw, modifiers, TICK_DT, &map);
            assert_eq!(state.grounded, modifiers.downed);
            assert!((state.vel_xz.length() - WALK_SPEED * modifiers.speed_scale()).abs() < 1e-4);
            assert!(!modifiers.input(raw).sprint);
            assert!(raw.sprint, "channel cancellation still sees the raw sprint intent");
        }
    }

    #[test]
    fn unconstrained_standard_movement_is_identical_including_slide_and_air_momentum() {
        let map = WorldMap::from_obstacles(1, vec![], vec![]);
        let mut plain = MoveState { grounded: true, vel_xz: Vec2::NEG_Y * SPRINT_SPEED, ..default() };
        let mut wrapped = plain;
        for tick in 0..30 {
            let raw = PlayerInput {
                move_dir: Vec2::Y,
                sprint: true,
                slide: tick == 0,
                jump: tick == 2,
                ..default()
            };
            assert_eq!(MovementModifiers::default().input(raw), raw);
            step_player(&mut plain, &raw, TICK_DT, &map);
            step_player_modified(&mut wrapped, &raw, MovementModifiers::default(), TICK_DT, &map);
            assert_eq!(plain, wrapped);
            if tick == 0 {
                assert!(wrapped.slide_left > 0.0 && wrapped.vel_xz.length() > SPRINT_SPEED);
            }
            if tick == 2 {
                assert!(!wrapped.grounded && wrapped.vel_xz.length() > SPRINT_SPEED);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::{Biome, Obstacle, ObstacleKind};
    use crate::rng::SplitMix64;

    /// Unoptimized reference implementation of `resolve_collisions` using `WorldMap::obstacles_near`.
    fn ref_resolve_collisions(map: &WorldMap, mut p: Vec2, y: f32, iterations: usize) -> Vec2 {
        for _ in 0..iterations {
            for i in map.obstacles_near(p, PLAYER_RADIUS + 0.01) {
                let shape = &map.obstacles[i].shape;
                if overlaps_vertically(shape, y) {
                    p = push_out(shape, p);
                }
            }
            let r = PLAYER_RADIUS;
            let on_bridge = p.x.abs() <= BRIDGE_HALF_WIDTH || p.y.abs() <= BRIDGE_HALF_WIDTH;
            let inner = RIVER_INNER - r;
            let outer = RIVER_OUTER + r;
            let len = p.length();
            if !(on_bridge || len <= inner || len >= outer || len < 1e-6) {
                let target = if len - inner < outer - len { inner } else { outer };
                p *= target / len;
            }
            p = clamp_to_walls(p);
        }
        p
    }

    /// Unoptimized reference implementation of `is_position_free` using `WorldMap::obstacles_near`.
    fn ref_is_position_free(map: &WorldMap, p: Vec2, y: f32) -> bool {
        let tol = 1e-3;
        let lim = MAP_HALF - PLAYER_RADIUS + tol;
        if p.x.abs() > lim || p.y.abs() > lim {
            return false;
        }
        if push_out_of_river(p).distance(p) > tol {
            return false;
        }
        map.obstacles_near(p, PLAYER_RADIUS).into_iter().all(|i| {
            let s = &map.obstacles[i].shape;
            !overlaps_vertically(s, y) || s.footprint_distance(p) >= PLAYER_RADIUS - tol
        })
    }

    #[test]
    fn optimized_resolve_and_free_are_bit_exact_with_reference() {
        let map = WorldMap::generate(42);
        let mut rng = SplitMix64::new(0xBEEF_0001);

        // Exercise 1-cell interiors, 2-cell edges, 4-cell corners, river banks, bridges, and walls.
        for k in 0..10_000usize {
            let p = match k % 5 {
                0 => Vec2::new(
                    ((k % 30) as f32 - 15.0) * 20.0 + rng.range_f32(-0.45, 0.45),
                    rng.range_f32(-295.0, 295.0),
                ),
                1 => Vec2::new(
                    ((k % 30) as f32 - 15.0) * 20.0 + rng.range_f32(-0.4, 0.4),
                    (((k / 30) % 30) as f32 - 15.0) * 20.0 + rng.range_f32(-0.4, 0.4),
                ),
                2 => {
                    let ang = rng.range_f32(0.0, std::f32::consts::TAU);
                    let r = rng.range_f32(69.0, 83.0);
                    Vec2::new(ang.cos() * r, ang.sin() * r)
                }
                _ => Vec2::new(rng.range_f32(-305.0, 305.0), rng.range_f32(-305.0, 305.0)),
            };
            let y = if rng.chance(0.8) { 0.0 } else { rng.range_f32(0.0, 4.0) };
            let iters = [1, 3, 4, 8][k % 4];

            let got = resolve_collisions(&map, p, y, iters);
            let want = ref_resolve_collisions(&map, p, y, iters);
            assert_eq!(
                (got.x.to_bits(), got.y.to_bits()),
                (want.x.to_bits(), want.y.to_bits()),
                "resolve_collisions mismatch at k={k} p={p:?} y={y} iters={iters}: got={got:?} want={want:?}"
            );

            assert_eq!(
                is_position_free(&map, p, y),
                ref_is_position_free(&map, p, y),
                "is_position_free mismatch at k={k} p={p:?} y={y}"
            );
        }
    }

    #[test]
    fn sprint_rule_forward_diagonal_strafe_vs_backward() {
        let map = WorldMap::from_obstacles(0, Vec::new(), Vec::new());
        for (move_dir, expected_speed) in [
            (Vec2::new(0.0, 1.0), SPRINT_SPEED),
            (Vec2::new(1.0, 1.0), SPRINT_SPEED),
            (Vec2::new(1.0, 0.0), SPRINT_SPEED),
            (Vec2::new(-1.0, -0.05), SPRINT_SPEED),
            (Vec2::new(0.0, -1.0), WALK_SPEED),
        ] {
            let mut s = MoveState { grounded: true, ..Default::default() };
            let inp = PlayerInput { move_dir, sprint: true, ..Default::default() };
            for _ in 0..30 {
                step_player(&mut s, &inp, TICK_DT, &map);
            }
            assert!(
                (s.vel_xz.length() - expected_speed).abs() < 1e-3,
                "move_dir={move_dir:?}: got speed {} expected {expected_speed}",
                s.vel_xz.length()
            );
        }
    }

    #[test]
    fn physics_stability_nan_inputs_and_slide_anti_tunneling() {
        let thin_wall = Shape::Box { center: Vec3::new(5.0, 1.0, 0.0), half: Vec3::new(0.05, 1.0, 4.0) };
        let map = WorldMap::from_obstacles(
            0,
            vec![Obstacle { shape: thin_wall, kind: ObstacleKind::Wall, biome: Biome::Loop }],
            Vec::new(),
        );

        // NaN / Inf positions are never reported free.
        assert!(!is_position_free(&map, Vec2::NAN, 0.0));
        assert!(!is_position_free(&map, Vec2::new(f32::INFINITY, 0.0), 0.0));
        assert!(!is_position_free(&map, Vec2::ZERO, f32::NAN));

        // Corrupted slide timers / inputs must not poison state with NaN.
        let mut s = MoveState {
            pos: Vec3::ZERO,
            vel_y: 0.0,
            grounded: true,
            vel_xz: Vec2::NAN,
            slide_left: f32::NAN,
            slide_cd: f32::NAN,
        };
        let bad_in = PlayerInput {
            move_dir: Vec2::NAN,
            yaw: f32::INFINITY,
            sprint: true,
            slide: true,
            ..Default::default()
        };
        step_player(&mut s, &bad_in, TICK_DT, &map);
        assert!(s.pos.is_finite() && s.vel_xz.is_finite() && s.slide_left.is_finite() && s.slide_cd.is_finite());

        // Sliding at SLIDE_BOOST_SPEED into a 0.1m thin wall with max dt = 0.1 must never tunnel.
        let mut s = MoveState { pos: Vec3::ZERO, grounded: true, ..Default::default() };
        for i in 0..60 {
            let inp = PlayerInput {
                move_dir: Vec2::new(0.0, 1.0),
                yaw: -std::f32::consts::FRAC_PI_2,
                sprint: true,
                slide: i >= 5,
                ..Default::default()
            };
            step_player(&mut s, &inp, 0.1, &map);
            assert!(s.pos.x < 5.0, "tunnelled through thin wall during slide at {:?}", s.pos);
            assert!(is_position_free(&map, Vec2::new(s.pos.x, s.pos.z), s.pos.y));
        }
    }
}
