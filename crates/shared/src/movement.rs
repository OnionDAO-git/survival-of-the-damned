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
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MoveState {
    pub pos: Vec3,
    pub vel_y: f32,
    pub grounded: bool,
}

/// Horizontal forward unit vector for `yaw`.
pub fn yaw_forward(yaw: f32) -> Vec3 {
    Vec3::new(-yaw.sin(), 0.0, -yaw.cos())
}

/// Horizontal right unit vector for `yaw`.
pub fn yaw_right(yaw: f32) -> Vec3 {
    Vec3::new(yaw.cos(), 0.0, -yaw.sin())
}

/// Unit look direction for `yaw` + `pitch`.
pub fn look_dir(yaw: f32, pitch: f32) -> Vec3 {
    Vec3::new(-yaw.sin() * pitch.cos(), pitch.sin(), -yaw.cos() * pitch.cos())
}

/// Horizontal (XZ) wish direction for `input`, length <= 1.
fn wish_dir(input: &PlayerInput) -> Vec2 {
    let md = if input.move_dir.is_finite() { input.move_dir } else { Vec2::ZERO };
    let yaw = if input.yaw.is_finite() { input.yaw } else { 0.0 };
    let f = yaw_forward(yaw);
    let r = yaw_right(yaw);
    let w = Vec2::new(r.x, r.z) * md.x + Vec2::new(f.x, f.z) * md.y;
    if w.length_squared() > 1.0 { w.normalize() } else { w }
}

fn sanitize_dt(dt: f32) -> f32 {
    if dt.is_finite() { dt.clamp(0.0, 0.1) } else { 0.0 }
}

/// Pushes a circle at `p` (radius PLAYER_RADIUS) out of one obstacle footprint. Returns the new
/// position.
fn push_out(shape: &Shape, p: Vec2) -> Vec2 {
    let r = PLAYER_RADIUS;
    match *shape {
        Shape::Box { .. } => {
            let (mn, mx) = shape.footprint_aabb();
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

fn push_out_of_river(p: Vec2) -> Vec2 {
    let r = PLAYER_RADIUS;
    let on_bridge = p.x.abs() <= BRIDGE_HALF_WIDTH || p.y.abs() <= BRIDGE_HALF_WIDTH;
    let inner = RIVER_INNER - r;
    let outer = RIVER_OUTER + r;
    let len = p.length();
    if on_bridge || len <= inner || len >= outer || len < 1e-6 {
        return p;
    }
    let target = if len - inner < outer - len { inner } else { outer };
    p * (target / len)
}

fn clamp_to_walls(p: Vec2) -> Vec2 {
    let lim = MAP_HALF - PLAYER_RADIUS;
    p.clamp(Vec2::splat(-lim), Vec2::splat(lim))
}

fn overlaps_vertically(shape: &Shape, y: f32) -> bool {
    let (y0, y1) = shape.y_range();
    y0 < y + PLAYER_HEIGHT && y1 > y
}

/// Runs `iterations` passes of push-out resolution (obstacles, river, walls) for a player whose
/// feet are at height `y`.
pub fn resolve_collisions(map: &WorldMap, mut p: Vec2, y: f32, iterations: usize) -> Vec2 {
    for _ in 0..iterations {
        for i in map.obstacles_near(p, PLAYER_RADIUS + 0.01) {
            let shape = &map.obstacles[i].shape;
            if overlaps_vertically(shape, y) {
                p = push_out(shape, p);
            }
        }
        p = push_out_of_river(p);
        p = clamp_to_walls(p);
    }
    p
}

/// True if the player circle at `p` (feet at `y`) penetrates nothing (within a small tolerance).
pub fn is_position_free(map: &WorldMap, p: Vec2, y: f32) -> bool {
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

fn move_horizontal(map: &WorldMap, mut p: Vec2, y: f32, delta: Vec2) -> Vec2 {
    let len = delta.length();
    let steps = ((len / PLAYER_RADIUS).ceil() as usize).clamp(1, 64);
    let sub = delta / steps as f32;
    for _ in 0..steps {
        p = resolve_collisions(map, p + sub, y, 3);
    }
    p
}

/// Advances a grounded/jumping player by `dt`. Deterministic for a given (state, input, dt, map).
pub fn step_player(state: &mut MoveState, input: &PlayerInput, dt: f32, map: &WorldMap) {
    let dt = sanitize_dt(dt);
    if dt <= 0.0 {
        return;
    }
    let wish = wish_dir(input);
    let md_y = if input.move_dir.y.is_finite() { input.move_dir.y } else { 0.0 };
    let speed = if input.sprint && md_y > 0.1 { SPRINT_SPEED } else { WALK_SPEED };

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

    // Horizontal.
    let p = Vec2::new(state.pos.x, state.pos.z);
    let p = move_horizontal(map, p, state.pos.y, wish * speed * dt);
    state.pos.x = p.x;
    state.pos.z = p.y;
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
