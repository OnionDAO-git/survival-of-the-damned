use bevy::prelude::*;

use crate::protocol::ZoneInfo;
use crate::rng::SplitMix64;

pub const ZONE_START_RADIUS: f32 = 430.0;

#[derive(Clone, Copy, Debug)]
pub struct ZonePhaseDef {
    pub wait: f32,
    pub shrink: f32,
    pub end_radius: f32,
    pub dps: f32,
}

pub const ZONE_PHASES: [ZonePhaseDef; 5] = [
    ZonePhaseDef { wait: 60.0, shrink: 45.0, end_radius: 220.0, dps: 1.0 },
    ZonePhaseDef { wait: 45.0, shrink: 40.0, end_radius: 120.0, dps: 2.0 },
    ZonePhaseDef { wait: 40.0, shrink: 35.0, end_radius: 60.0, dps: 4.0 },
    ZonePhaseDef { wait: 30.0, shrink: 30.0, end_radius: 25.0, dps: 8.0 },
    ZonePhaseDef { wait: 20.0, shrink: 25.0, end_radius: 0.0, dps: 15.0 },
];

/// Authoritative zone state (server). Phase `i` = waiting then shrinking from (center, radius)
/// to (next_center, next_radius). After the last phase `finished()` is true and radius == 0.
#[derive(Clone, Debug)]
pub struct ZoneState {
    pub center: Vec2,
    pub radius: f32,
    pub next_center: Vec2,
    pub next_radius: f32,
    /// Index into `ZONE_PHASES` (== ZONE_PHASES.len() once finished).
    pub phase: u8,
    /// Seconds remaining in the current wait or shrink stage.
    pub timer: f32,
    pub shrinking: bool,
    /// Damage per second applied to players outside the current circle.
    pub dps: f32,
    pub rng: SplitMix64,
}

impl ZoneState {
    pub fn new(seed: u64) -> Self {
        let mut rng = SplitMix64::new(seed);
        let phase = ZONE_PHASES[0];
        let center = Vec2::ZERO;
        let next_center = next_center(&mut rng, center, ZONE_START_RADIUS, phase.end_radius);
        Self {
            center,
            radius: ZONE_START_RADIUS,
            next_center,
            next_radius: phase.end_radius,
            phase: 0,
            timer: phase.wait,
            shrinking: false,
            dps: phase.dps,
            rng,
        }
    }

    /// Advances the zone by `dt` seconds. Large `dt` carries over across stage boundaries.
    /// While shrinking, the circle moves linearly from the phase's start circle to the next
    /// circle (done incrementally: each tick covers `dt / timer` of the remaining distance,
    /// which is exactly a linear interpolation over the whole stage).
    pub fn tick(&mut self, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let mut dt = dt;
        while dt > 0.0 && !self.finished() {
            if !self.shrinking {
                if dt < self.timer {
                    self.timer -= dt;
                    return;
                }
                dt -= self.timer;
                self.shrinking = true;
                self.timer = ZONE_PHASES[self.phase as usize].shrink;
            } else {
                if dt < self.timer {
                    let f = dt / self.timer;
                    self.center += (self.next_center - self.center) * f;
                    self.radius += (self.next_radius - self.radius) * f;
                    self.timer -= dt;
                    return;
                }
                dt -= self.timer;
                self.center = self.next_center;
                self.radius = self.next_radius;
                self.phase += 1;
                if self.finished() {
                    self.radius = 0.0;
                    self.next_radius = 0.0;
                    self.next_center = self.center;
                    self.shrinking = false;
                    self.timer = 0.0;
                    self.dps = ZONE_PHASES[ZONE_PHASES.len() - 1].dps;
                    return;
                }
                let ph = ZONE_PHASES[self.phase as usize];
                self.dps = ph.dps;
                self.next_radius = ph.end_radius;
                self.next_center = next_center(&mut self.rng, self.center, self.radius, ph.end_radius);
                self.shrinking = false;
                self.timer = ph.wait;
            }
        }
    }

    pub fn finished(&self) -> bool {
        self.phase as usize >= ZONE_PHASES.len()
    }

    pub fn is_outside(&self, p: Vec2) -> bool {
        p.distance(self.center) > self.radius
    }

    pub fn info(&self) -> ZoneInfo {
        ZoneInfo {
            center: self.center,
            radius: self.radius,
            next_center: self.next_center,
            next_radius: self.next_radius,
            phase: self.phase,
            timer: self.timer,
            shrinking: self.shrinking,
            dps: self.dps,
        }
    }
}

/// Picks the next circle center: random within (prev_r - new_r) of `prev_center`, then pulled
/// toward the origin so that while new_r >= LOOP_RADIUS the circle contains the whole Loop
/// (|c| <= new_r - LOOP_RADIUS) and once new_r < LOOP_RADIUS it lies inside the Loop
/// (|c| <= LOOP_RADIUS - new_r).
pub fn next_center(rng: &mut SplitMix64, prev_center: Vec2, prev_r: f32, new_r: f32) -> Vec2 {
    use crate::consts::LOOP_RADIUS;
    let reach = (prev_r - new_r).max(0.0);
    let limit = if new_r >= LOOP_RADIUS { new_r - LOOP_RADIUS } else { LOOP_RADIUS - new_r };
    let clamp = |c: Vec2| if c.length() > limit { c.normalize_or_zero() * limit } else { c };
    // Prefer a point that satisfies both the "inside previous circle" and Loop rules.
    for _ in 0..32 {
        let c = prev_center + rng.in_disk(reach);
        if c.length() <= limit {
            return c;
        }
    }
    // Fallback: the Loop-valid point closest to the previous center (also the best attempt at
    // staying inside the previous circle). The Loop rule always wins.
    clamp(prev_center)
}
