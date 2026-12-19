//! Shared throwables protocol, stats, stock management, and distance-scaled AoE falloff math.

use bevy::prelude::*;
use bevy_replicon::prelude::*;
use serde::{Deserialize, Serialize};

/// Maximum carried count per throwable type.
pub const MAX_GRENADE_STACK: u8 = 6;

/// Number of fire patches spawned in a directional fire wall along `throw_dir` when a Molotov detonates.
pub const MOLOTOV_WALL_PATCHES: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum ThrowableKind {
    #[default]
    Frag,
    Flashbang,
    Molotov,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThrowableStats {
    pub radius: f32,
    pub base_damage: f32,
    pub fuse: f32,
    pub fire_dps: f32,
    pub fire_duration: f32,
    pub flash_duration: f32,
}

pub const FRAG_STATS: ThrowableStats = ThrowableStats {
    radius: 8.5,
    base_damage: 85.0,
    fuse: 1.35,
    fire_dps: 0.0,
    fire_duration: 0.0,
    flash_duration: 0.0,
};

pub const FLASHBANG_STATS: ThrowableStats = ThrowableStats {
    radius: 11.0,
    base_damage: 10.0,
    fuse: 1.0,
    fire_dps: 0.0,
    fire_duration: 0.0,
    flash_duration: 3.2,
};

pub const MOLOTOV_STATS: ThrowableStats = ThrowableStats {
    radius: 6.0,
    base_damage: 25.0,
    fuse: 0.9,
    fire_dps: 22.0,
    fire_duration: 5.5,
    flash_duration: 0.0,
};

impl ThrowableKind {
    pub const ALL: [Self; 3] = [Self::Frag, Self::Flashbang, Self::Molotov];

    pub const fn stats(self) -> ThrowableStats {
        match self {
            Self::Frag => FRAG_STATS,
            Self::Flashbang => FLASHBANG_STATS,
            Self::Molotov => MOLOTOV_STATS,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Frag => "Frag",
            Self::Flashbang => "Flashbang",
            Self::Molotov => "Molotov",
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::Frag => Self::Flashbang,
            Self::Flashbang => Self::Molotov,
            Self::Molotov => Self::Frag,
        }
    }
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GrenadeStock {
    pub frag: u8,
    pub flashbang: u8,
    pub molotov: u8,
    pub selected: ThrowableKind,
}

impl Default for GrenadeStock {
    fn default() -> Self {
        Self {
            frag: 3,
            flashbang: 2,
            molotov: 2,
            selected: ThrowableKind::Frag,
        }
    }
}

impl GrenadeStock {
    pub const fn count(&self, kind: ThrowableKind) -> u8 {
        match kind {
            ThrowableKind::Frag => self.frag,
            ThrowableKind::Flashbang => self.flashbang,
            ThrowableKind::Molotov => self.molotov,
        }
    }

    pub fn consume(&mut self, kind: ThrowableKind) -> bool {
        let slot = self.slot_mut(kind);
        if *slot == 0 {
            return false;
        }
        *slot -= 1;
        true
    }

    pub fn add(&mut self, kind: ThrowableKind, n: u8) {
        let slot = self.slot_mut(kind);
        *slot = slot.saturating_add(n).min(MAX_GRENADE_STACK);
    }

    pub fn cycle_next(&mut self) {
        self.selected = self.selected.next();
    }

    fn slot_mut(&mut self, kind: ThrowableKind) -> &mut u8 {
        match kind {
            ThrowableKind::Frag => &mut self.frag,
            ThrowableKind::Flashbang => &mut self.flashbang,
            ThrowableKind::Molotov => &mut self.molotov,
        }
    }
}

/// Public projectile state. Thrower identity/attribution is server-only: seeing a
/// projectile does not grant sight of its (possibly hidden or cloaked) thrower.
#[derive(Component, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[require(Replicated)]
pub struct ActiveGrenade {
    pub kind: ThrowableKind,
    pub pos: Vec3,
    pub vel: Vec3,
    pub throw_dir: Vec2,
    pub fuse: f32,
}

/// Public fire geometry/lifetime only; attribution remains on the server.
#[derive(Component, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[require(Replicated)]
pub struct FirePatch {
    pub pos: Vec3,
    pub radius: f32,
    pub remaining: f32,
    pub dps: f32,
}

#[derive(Event, Clone, Copy, Debug, Serialize, Deserialize)]
pub struct ThrowGrenade {
    pub kind: ThrowableKind,
    pub origin: Vec3,
    pub dir: Vec3,
}

#[derive(Event, Clone, Copy, Debug, Serialize, Deserialize)]
pub struct GrenadeDetonated {
    pub kind: ThrowableKind,
    pub pos: Vec3,
    pub radius: f32,
    pub throw_dir: Vec2,
}

/// Smooth radial AoE falloff factor in `[0.0, 1.0]`.
///
/// - Direct hits (`dist <= 0.0`) return `1.0`.
/// - Points at or beyond `radius` return `0.0`.
/// - Interior hits follow `((1.0 - dist / radius).powf(1.35)) * 0.85 + 0.15`,
///   giving 100% at the center, moderate damage at mid-radius, and ~15% on outer rim grazes.
pub fn aoe_falloff(dist: f32, radius: f32) -> f32 {
    if !dist.is_finite() || !radius.is_finite() || radius <= 0.0 {
        return 0.0;
    }
    if dist <= 0.0 {
        return 1.0;
    }
    if dist >= radius {
        return 0.0;
    }
    ((1.0 - dist / radius).powf(1.35)) * 0.85 + 0.15
}

/// Distance-scaled AoE damage using [`aoe_falloff`].
pub fn aoe_damage(base_damage: f32, dist: f32, radius: f32) -> f32 {
    if !base_damage.is_finite() || base_damage <= 0.0 {
        return 0.0;
    }
    base_damage * aoe_falloff(dist, radius)
}

pub(crate) fn register(app: &mut App) {
    app.replicate::<GrenadeStock>()
        .replicate::<ActiveGrenade>()
        .replicate::<FirePatch>()
        .add_client_event::<ThrowGrenade>(Channel::Ordered)
        .add_server_event::<GrenadeDetonated>(Channel::Unordered);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aoe_falloff_boundaries_and_invalid_inputs() {
        assert_eq!(aoe_falloff(0.0, 8.5), 1.0);
        assert_eq!(aoe_falloff(-2.0, 8.5), 1.0);
        assert_eq!(aoe_falloff(8.5, 8.5), 0.0);
        assert_eq!(aoe_falloff(12.0, 8.5), 0.0);

        // Non-positive or non-finite inputs safely yield 0.0.
        assert_eq!(aoe_falloff(0.0, 0.0), 0.0);
        assert_eq!(aoe_falloff(1.0, -5.0), 0.0);
        assert_eq!(aoe_falloff(f32::NAN, 8.5), 0.0);
        assert_eq!(aoe_falloff(1.0, f32::NAN), 0.0);
        assert_eq!(aoe_falloff(f32::INFINITY, 8.5), 0.0);
        assert_eq!(aoe_falloff(1.0, f32::INFINITY), 0.0);
    }

    #[test]
    fn aoe_falloff_curve_is_monotonic_with_rim_graze_floor() {
        let r = FRAG_STATS.radius;
        let center = aoe_falloff(0.0, r);
        let quarter = aoe_falloff(r * 0.25, r);
        let half = aoe_falloff(r * 0.5, r);
        let three_quarter = aoe_falloff(r * 0.75, r);
        let rim_graze = aoe_falloff(r * 0.999, r);
        let outside = aoe_falloff(r, r);

        assert_eq!(center, 1.0);
        assert!(center > quarter);
        assert!(quarter > half);
        assert!(half > three_quarter);
        assert!(three_quarter > rim_graze);
        assert!(rim_graze > outside);
        assert_eq!(outside, 0.0);

        // Exact formula verification at mid-radius and outer rim graze (~15%).
        let expected_half = 0.5_f32.powf(1.35) * 0.85 + 0.15;
        assert!((half - expected_half).abs() < 1e-6);
        assert!((rim_graze - 0.15).abs() < 1e-3);
    }

    #[test]
    fn aoe_damage_scales_with_distance_and_handles_invalid_base() {
        let frag = ThrowableKind::Frag.stats();
        assert_eq!(aoe_damage(frag.base_damage, 0.0, frag.radius), 85.0);
        assert_eq!(aoe_damage(frag.base_damage, frag.radius, frag.radius), 0.0);
        assert_eq!(aoe_damage(frag.base_damage, frag.radius + 1.0, frag.radius), 0.0);

        let mid = aoe_damage(frag.base_damage, frag.radius * 0.5, frag.radius);
        let expected_mid = 85.0 * (0.5_f32.powf(1.35) * 0.85 + 0.15);
        assert!((mid - expected_mid).abs() < 1e-4);

        let graze = aoe_damage(frag.base_damage, frag.radius * 0.999, frag.radius);
        assert!((graze - 85.0 * 0.15).abs() < 0.05);

        assert_eq!(aoe_damage(0.0, 0.0, frag.radius), 0.0);
        assert_eq!(aoe_damage(-10.0, 0.0, frag.radius), 0.0);
        assert_eq!(aoe_damage(f32::NAN, 0.0, frag.radius), 0.0);
        assert_eq!(aoe_damage(f32::INFINITY, 0.0, frag.radius), 0.0);
    }

    #[test]
    fn grenade_stock_defaults_consume_add_cap_and_cycle() {
        let mut stock = GrenadeStock::default();
        assert_eq!(stock.frag, 3);
        assert_eq!(stock.flashbang, 2);
        assert_eq!(stock.molotov, 2);
        assert_eq!(stock.selected, ThrowableKind::Frag);
        assert_eq!(stock.count(ThrowableKind::Frag), 3);
        assert_eq!(stock.count(ThrowableKind::Flashbang), 2);
        assert_eq!(stock.count(ThrowableKind::Molotov), 2);

        // Consume until empty, then refuse further consumption.
        assert!(stock.consume(ThrowableKind::Frag));
        assert!(stock.consume(ThrowableKind::Frag));
        assert!(stock.consume(ThrowableKind::Frag));
        assert_eq!(stock.count(ThrowableKind::Frag), 0);
        assert!(!stock.consume(ThrowableKind::Frag));
        assert_eq!(stock.count(ThrowableKind::Frag), 0);

        // Other types are unaffected by consuming Frag.
        assert_eq!(stock.count(ThrowableKind::Flashbang), 2);
        assert_eq!(stock.count(ThrowableKind::Molotov), 2);

        // Add respects the cap of 6 per type and handles saturating overflow.
        stock.add(ThrowableKind::Frag, 4);
        assert_eq!(stock.count(ThrowableKind::Frag), 4);
        stock.add(ThrowableKind::Frag, 5);
        assert_eq!(stock.count(ThrowableKind::Frag), MAX_GRENADE_STACK);
        stock.add(ThrowableKind::Flashbang, u8::MAX);
        assert_eq!(stock.count(ThrowableKind::Flashbang), MAX_GRENADE_STACK);
        stock.add(ThrowableKind::Molotov, 0);
        assert_eq!(stock.count(ThrowableKind::Molotov), 2);

        // Cycle advances Frag -> Flashbang -> Molotov -> Frag.
        assert_eq!(stock.selected, ThrowableKind::Frag);
        stock.cycle_next();
        assert_eq!(stock.selected, ThrowableKind::Flashbang);
        stock.cycle_next();
        assert_eq!(stock.selected, ThrowableKind::Molotov);
        stock.cycle_next();
        assert_eq!(stock.selected, ThrowableKind::Frag);
    }

    #[test]
    fn throwable_kind_stats_and_constants_are_exact() {
        assert_eq!(ThrowableKind::default(), ThrowableKind::Frag);
        assert_eq!(
            ThrowableKind::ALL,
            [ThrowableKind::Frag, ThrowableKind::Flashbang, ThrowableKind::Molotov]
        );
        assert_eq!(MOLOTOV_WALL_PATCHES, 5);

        let frag = ThrowableKind::Frag.stats();
        assert_eq!(frag, FRAG_STATS);
        assert_eq!(frag.radius, 8.5);
        assert_eq!(frag.base_damage, 85.0);
        assert_eq!(frag.fuse, 1.35);
        assert_eq!(frag.fire_dps, 0.0);
        assert_eq!(frag.fire_duration, 0.0);
        assert_eq!(frag.flash_duration, 0.0);

        let flash = ThrowableKind::Flashbang.stats();
        assert_eq!(flash, FLASHBANG_STATS);
        assert_eq!(flash.radius, 11.0);
        assert_eq!(flash.base_damage, 10.0);
        assert_eq!(flash.fuse, 1.0);
        assert_eq!(flash.fire_dps, 0.0);
        assert_eq!(flash.fire_duration, 0.0);
        assert_eq!(flash.flash_duration, 3.2);

        let molly = ThrowableKind::Molotov.stats();
        assert_eq!(molly, MOLOTOV_STATS);
        assert_eq!(molly.radius, 6.0);
        assert_eq!(molly.base_damage, 25.0);
        assert_eq!(molly.fuse, 0.9);
        assert_eq!(molly.fire_dps, 22.0);
        assert_eq!(molly.fire_duration, 5.5);
        assert_eq!(molly.flash_duration, 0.0);
    }

    #[test]
    fn throwable_protocol_types_implement_serde() {
        fn assert_serde<T: Serialize + for<'de> Deserialize<'de> + Copy + Send + Sync + 'static>() {}
        assert_serde::<ThrowableKind>();
        assert_serde::<GrenadeStock>();
        assert_serde::<ActiveGrenade>();
        assert_serde::<FirePatch>();
        assert_serde::<ThrowGrenade>();
        assert_serde::<GrenadeDetonated>();
    }
}
