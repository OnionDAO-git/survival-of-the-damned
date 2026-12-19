//! Crownfall pressure rules. Positions in this module are horizontal world coordinates.
use crate::weapons::WeaponKind;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

pub const START: f32 = 180.;
pub const SAMPLE: f32 = 0.5;
pub const WINDOW: f32 = 45.;
pub const RESET: f32 = 10.;
pub const DISPLACEMENT: f32 = 15.;
pub const DAMAGE: f32 = 50.;
pub const PING_INTERVAL: f32 = 15.;
pub const PING_RANGE: f32 = 120.;
pub const FUZZ_RADIUS: f32 = 15.;
pub const TIGHT_FUZZ_RADIUS: f32 = 5.;
pub const NOISE_LIFE: f32 = 10.;
pub const HUNT_AT: f32 = 75.;
pub const PING_AT: f32 = 105.;
pub const HUNT_REACH: f32 = 150.; // inside the four kept-clear avenue/bridge approaches
pub const HUNT_INNER: f32 = 3.; // stop before the solid Crown Spire at the central intersection
pub const HUNT_SPEED: f32 = 7.;
pub const BITE_RANGE: f32 = 3.;
pub const BITE_DAMAGE: f32 = 12.;
pub const BITE_COOLDOWN: f32 = 2.;

#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Eclipse {
    #[default]
    Day,
    Warning,
    Night,
}
pub fn eclipse(esports: bool, paced: f32) -> Eclipse {
    if esports && paced >= 540. {
        Eclipse::Night
    } else if esports && paced >= 480. {
        Eclipse::Warning
    } else {
        Eclipse::Day
    }
}
pub fn evaluating(esports: bool, paced: f32) -> bool {
    esports && paced >= START
}

pub const fn endgame_started(zone_phase: u8, beacon_phase: u8) -> bool {
    zone_phase >= beacon_phase
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Stage {
    #[default]
    Clear,
    Scent,
    Hunted,
    Exposed,
}

fn ladder(elapsed: f32, phase: Eclipse) -> Stage {
    let t = elapsed * if phase == Eclipse::Night { 2. } else { 1. };
    if t >= PING_AT {
        Stage::Exposed
    } else if t >= HUNT_AT {
        Stage::Hunted
    } else if t >= WINDOW {
        Stage::Scent
    } else {
        Stage::Clear
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Team {
    Squad(u8),
    Solo(u64),
}

#[derive(Event, Clone, Copy, Debug, Serialize, Deserialize)]
pub struct ScentStatus {
    pub team: Team,
    pub stage: Stage,
}

#[derive(Event, Clone, Copy, Debug, Serialize, Deserialize)]
pub struct ExposurePing {
    pub center: Vec2,
    pub team: Team,
    pub at: f32,
    pub uncertainty_radius: f32,
}

/// Many-to-one cell (not a reversible random offset from the exact centroid).
pub fn fuzz(p: Vec2) -> Vec2 {
    let cell = (p / 16.).floor() * 16.;
    let center = cell + Vec2::splat(8.);
    if center.distance_squared(p) < 1. {
        center + Vec2::X * 2.
    } else {
        center
    }
}
pub fn fuzz_with_radius(p: Vec2, radius: f32) -> Vec2 {
    let cell_size = radius * 1.2;
    let center = (p / cell_size).floor() * cell_size + Vec2::splat(cell_size * 0.5);
    if center.distance_squared(p) < 1. {
        center + Vec2::X * 2.
    } else {
        center
    }
}
pub fn in_range(source: Vec2, listener: Vec2, radius: f32) -> bool {
    source.distance_squared(listener) <= radius * radius
}
pub fn noise_radius(w: WeaponKind) -> f32 {
    match w {
        WeaponKind::CompoundBow => 0.,
        WeaponKind::TacticalDmr => 40.,
        WeaponKind::IncendiaryHeavy => 60.,
        WeaponKind::RailSniper | WeaponKind::HeavyShotgun | WeaponKind::RocketLauncher | WeaponKind::Sniper | WeaponKind::Shotgun => 60.,
        WeaponKind::Pistol | WeaponKind::Rifle => 40.,
        WeaponKind::Smg => 30.,
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Noise {
    pub pos: Vec2,
    pub radius: f32,
    pub at: f32,
}
impl Noise {
    pub fn live(self, now: f32) -> bool {
        (-SAMPLE..NOISE_LIFE).contains(&(now - self.at))
    }
}
#[derive(Event, Clone, Debug, Serialize, Deserialize)]
pub struct NoiseBatch(pub Vec<Noise>);

/// Unscaled match seconds sampled at 2 Hz. Contact lifetimes are real seconds even in
/// accelerated tournaments (the public scoreboard uses the zone-paced clock).
#[derive(Component, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ContactClock(pub f32);

/// Only the predator's visible position travels on the wire, never its target.
#[derive(Component, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[require(bevy_replicon::prelude::Replicated)]
pub struct Predator(pub Vec2);

#[derive(Clone, Copy)]
struct Sample {
    t: f32,
    pos: Vec2,
    dealt: f32,
    objective: bool,
}

/// Call on fixed sample boundaries with effective PvP damage since the previous sample.
/// No firing/noise input exists: an empty magazine cannot buy a scent reset.
#[derive(Default)]
pub struct Trail {
    window: VecDeque<Sample>,
    idle_from: f32,
    recovery: Option<f32>,
    objective_since: Option<f32>,
    combat_since: Option<f32>,
    last_combat: Option<f32>,
    pub stage: Stage,
    last_ping: Option<f32>,
    last_ping_stage: Option<Stage>,
}
impl Trail {
    pub fn sample(&mut self, t: f32, pos: Vec2, dealt: f32, hit: bool, objective: bool, eclipse: Eclipse) {
        let span = if eclipse == Eclipse::Night { WINDOW / 2. } else { WINDOW };
        if self.window.is_empty() {
            self.idle_from = t;
        }
        let previous = self.window.back().map_or(pos, |s| s.pos);
        self.window.push_back(Sample {
            t,
            pos,
            dealt,
            objective,
        });
        while self.window.len() > 1 && self.window[1].t <= t - WINDOW {
            self.window.pop_front();
        }
        let baseline = |age: f32| {
            self.window
                .iter()
                .rev()
                .find(|s| s.t <= t - age)
                .unwrap_or(&self.window[0])
                .pos
        };
        let moved = previous.distance_squared(pos) > 0.0001;
        let displaced = baseline(span).distance(pos) >= DISPLACEMENT;
        let recent = || self.window.iter().filter(|s| s.t > t - span);
        let active_window =
            recent().any(|s| s.objective) || recent().map(|s| s.dealt).sum::<f32>() >= DAMAGE || displaced;
        // Net displacement over ten *moving* seconds, not ten repeated observations
        // of one old displacement (a roster change or a brief strafe).
        if moved {
            self.recovery.get_or_insert(t - SAMPLE);
        } else {
            self.recovery = None;
        }
        if objective {
            self.objective_since.get_or_insert(t - SAMPLE);
        } else {
            self.objective_since = None;
        }
        // Allow time between confirmed hits (e.g. a sniper reload). A lone hit never
        // resets the trail after a timeout; only a new hit can finish this streak.
        const COMBAT_GAP: f32 = 2.;
        let contact = hit || dealt > 0.;
        if self.last_combat.is_none_or(|last| t - last > COMBAT_GAP) {
            self.combat_since = None;
        }
        if contact {
            self.combat_since.get_or_insert(t);
            self.last_combat = Some(t);
        }
        let recovery =
            self.recovery.is_some_and(|since| t - since >= RESET) && baseline(RESET).distance(pos) > DISPLACEMENT;
        if recovery
            || self.objective_since.is_some_and(|since| t - since >= RESET)
            || contact && self.combat_since.is_some_and(|since| t - since >= RESET)
        {
            self.stage = Stage::Clear;
            self.last_ping = None;
            self.last_ping_stage = None;
            self.idle_from = t;
        }
        if objective || displaced && moved || dealt > 0. && active_window {
            self.idle_from = t;
        }
        if !active_window {
            self.stage = self.stage.max(ladder(t - self.idle_from, eclipse));
        }
    }
    pub fn ping_due(&mut self, t: f32) -> bool {
        if self.stage < Stage::Hunted {
            self.last_ping = None;
            self.last_ping_stage = None;
            return false;
        }
        if self.last_ping_stage != Some(self.stage)
            || self.last_ping.is_none_or(|last| t - last >= PING_INTERVAL)
        {
            self.last_ping = Some(t);
            self.last_ping_stage = Some(self.stage);
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn thresholds_and_clock() {
        for (scale, phase) in [(1., Eclipse::Day), (0.5, Eclipse::Night)] {
            for (time, before, after) in [
                (45., Stage::Clear, Stage::Scent),
                (75., Stage::Scent, Stage::Hunted),
                (105., Stage::Hunted, Stage::Exposed),
            ] {
                assert_eq!(ladder(time * scale - 0.01, phase), before);
                assert_eq!(ladder(time * scale, phase), after);
            }
        }
        assert!(!evaluating(false, 1000.) && !evaluating(true, 179.9) && evaluating(true, 180.));
        assert_eq!(
            [
                eclipse(false, 600.),
                eclipse(true, 479.9),
                eclipse(true, 480.),
                eclipse(true, 539.9),
                eclipse(true, 540.)
            ],
            [
                Eclipse::Day,
                Eclipse::Day,
                Eclipse::Warning,
                Eclipse::Warning,
                Eclipse::Night
            ]
        );
        assert!(!endgame_started(3, 4));
        assert!(endgame_started(4, 4));
    }
    #[test]
    fn contact_hysteresis_and_ping_cadence() {
        let mut trail = Trail::default();
        for i in 0..=240 {
            let t = i as f32 * SAMPLE;
            trail.sample(t, Vec2::ZERO, 0., false, false, Eclipse::Day);
            assert_eq!(trail.ping_due(t), [75., 90., 105., 120.].contains(&t));
        }
        for i in 0..=20 {
            trail.sample(121. + i as f32 * SAMPLE, Vec2::ZERO, 0., true, false, Eclipse::Day);
            assert_eq!(trail.stage, if i < 20 { Stage::Exposed } else { Stage::Clear });
        }
    }
    #[test]
    fn objective_damage_and_movement_windows() {
        for (dmg, obj, first) in [(49., false, 45.), (50., false, 55.), (0., true, 55.)] {
            let mut trail = Trail::default();
            for i in 0..=110 {
                let t = i as f32 * SAMPLE;
                trail.sample(
                    t,
                    Vec2::ZERO,
                    if t == 10. { dmg } else { 0. },
                    false,
                    t == 10. && obj,
                    Eclipse::Day,
                );
                assert_eq!(trail.stage == Stage::Scent, t >= first);
            }
        }
        let mut trail = Trail::default();
        for i in 0..=120 {
            trail.sample(
                i as f32,
                Vec2::X * (i as f32 - 80.).max(0.) * 2.,
                0.,
                false,
                false,
                Eclipse::Day,
            );
            if i == 90 {
                assert_eq!(trail.stage, Stage::Hunted);
            }
        }
        assert_eq!(trail.stage, Stage::Clear);
    }
    #[test]
    fn local_noise_and_non_exact_ping() {
        assert_eq!(WeaponKind::ALL.map(noise_radius), [40., 30., 40., 60., 60.]);
        assert!(in_range(Vec2::ZERO, Vec2::X * 120., PING_RANGE));
        assert!(!in_range(Vec2::ZERO, Vec2::X * 120.01, PING_RANGE));
        let n = Noise {
            pos: Vec2::ZERO,
            at: 10.,
            radius: 30.,
        };
        assert!(n.live(19.99) && !n.live(20.));
        for i in -300..300 {
            let p = Vec2::splat(i as f32);
            assert!((1.0..=FUZZ_RADIUS).contains(&p.distance(fuzz(p))));
        }
        for i in -300..300 {
            let p = Vec2::splat(i as f32);
            assert!(p.distance(fuzz_with_radius(p, FUZZ_RADIUS)) <= FUZZ_RADIUS);
            assert!(p.distance(fuzz_with_radius(p, TIGHT_FUZZ_RADIUS)) <= TIGHT_FUZZ_RADIUS);
        }
        // A point just off a cell center must not equal the displaced public ping.
        for radius in [FUZZ_RADIUS, TIGHT_FUZZ_RADIUS] {
            let p = Vec2::splat(radius * 0.6) + Vec2::X * 0.5;
            assert!((1.0..=radius).contains(&p.distance(fuzz_with_radius(p, radius))));
        }
    }

    #[test]
    fn recovery_requires_ten_moving_seconds_and_net_distance() {
        for speed in [0., 1.5, 2.] {
            let mut trail = Trail::default();
            for half in 0..=230 {
                let t = half as f32 * SAMPLE;
                trail.sample(t, Vec2::X * (t - 105.).max(0.) * speed, 0., false, false, Eclipse::Day);
                if (105. ..115.).contains(&t) {
                    assert_eq!(trail.stage, Stage::Exposed);
                }
            }
            assert_eq!(trail.stage, if speed > 1.5 { Stage::Clear } else { Stage::Exposed });
        }
    }
}
