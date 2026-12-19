//! Deterministic esports hitscan profiles for base weapons and the fixed Crownfall kits.

use crate::weapons::WeaponKind;
use bevy::math::Vec3;

#[derive(Clone, Copy)]
enum Pattern {
    Straight,
    Burst,
    Buckshot,
}

#[derive(Clone, Copy)]
pub struct Profile {
    pattern: Pattern,
    head: f32,
    start: f32,
    end: f32,
    floor: f32,
}

/// New weapons don't inherit the closest-looking base weapon's rules.
pub fn base_profile(weapon: WeaponKind) -> Option<Profile> {
    use Pattern::*;
    #[allow(unreachable_patterns)] // All current variants may be base weapons.
    let (pattern, head, start, end, floor) = match weapon {
        WeaponKind::Pistol => (Straight, 1.5, 30., 70., 0.70),
        WeaponKind::Smg => (Burst, 1.35, 20., 50., 0.55),
        WeaponKind::Rifle => (Burst, 1.5, 70., 150., 0.75),
        WeaponKind::Shotgun => (Buckshot, 1., 12., 30., 0.25),
        WeaponKind::Sniper => (Straight, 1.5, 250., 300., 0.90),
        WeaponKind::TacticalDmr => (Straight, 1.75, 100., 170., 0.80),
        WeaponKind::CompoundBow => (Straight, 2., 0., 150., 1.),
        WeaponKind::IncendiaryHeavy => (Straight, 1., 0., 80., 1.),
        _ => return None,
    };
    Some(Profile {
        pattern,
        head,
        start,
        end,
        floor,
    })
}

// Offsets expressed as fractions of this weapon's spread. Four inner and four
// outer pellets stay centered on aim; the burst climbs then sweeps sideways.
const BUCKSHOT: [(f32, f32); 8] = [
    (0., 0.45),
    (0.45, 0.),
    (0., -0.45),
    (-0.45, 0.),
    (0.7, 0.7),
    (0.7, -0.7),
    (-0.7, -0.7),
    (-0.7, 0.7),
];
const BURST: [(f32, f32); 8] = [
    (0., 0.),
    (0., 0.25),
    (0.15, 0.5),
    (0.4, 0.7),
    (0.15, 0.85),
    (-0.2, 0.85),
    (-0.5, 0.7),
    (-0.25, 0.5),
];

impl Profile {
    /// `aim` is normalized; `ordinal` is the shooter's zero-based accepted shot
    /// number this match (one step per trigger, never one step per pellet).
    pub fn direction(self, aim: Vec3, spread: f32, ordinal: u32, pellet: u8) -> Vec3 {
        let (x, y) = match self.pattern {
            Pattern::Straight => return aim,
            Pattern::Buckshot => BUCKSHOT[usize::from(pellet)],
            Pattern::Burst => BURST[ordinal as usize % BURST.len()],
        };
        let reference = if aim.y.abs() < 0.99 { Vec3::Y } else { Vec3::X };
        let right = aim.cross(reference).normalize_or_zero();
        let up = right.cross(aim);
        (aim + spread * (x * right + y * up)).normalize_or_zero()
    }

    /// Falloff uses each individual muzzle-to-hit distance, including a sniper's second hit.
    pub fn damage(self, base: f32, distance: f32, head: bool) -> f32 {
        let t = ((distance - self.start) / (self.end - self.start)).clamp(0., 1.);
        base * (1. - t * (1. - self.floor)) * if head { self.head } else { 1. }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::SplitMix64;
    use WeaponKind::*;

    #[test]
    fn crown_kit_exact_damage_boundaries() {
        let dmr = base_profile(TacticalDmr).unwrap();
        assert_eq!(TacticalDmr.esports_stats().fire_interval, 0.38);
        for (distance, factor) in [(0., 1.), (100., 1.), (135., 0.9), (170., 0.8), (200., 0.8)] {
            assert!((dmr.damage(34., distance, false) - 34. * factor).abs() < 0.00001);
            assert!((dmr.damage(34., distance, true) - 34. * factor * 1.75).abs() < 0.00001);
        }
        let bow = base_profile(CompoundBow).unwrap();
        assert_eq!(bow.damage(45., 150., false), 45.);
        assert_eq!(bow.damage(45., 150., true), 90.);
        for ordinal in 0..32 {
            assert_eq!(bow.direction(Vec3::X, 0., ordinal, 0), Vec3::X);
        }
    }

    #[test]
    fn damage_curves_and_headshots() {
        for (weapon, start, end, floor, head_mult) in [
            (Pistol, 30., 70., 0.70, 1.5),
            (Smg, 20., 50., 0.55, 1.35),
            (Rifle, 70., 150., 0.75, 1.5),
            (Shotgun, 12., 30., 0.25, 1.),
            (Sniper, 250., 300., 0.90, 1.5),
        ] {
            let p = base_profile(weapon).unwrap();
            for (d, factor) in [
                (0., 1.),
                (start, 1.),
                ((start + end) / 2., (1. + floor) / 2.),
                (end, floor),
                (end + 10., floor),
            ] {
                assert!((p.damage(1., d, false) - factor).abs() < 1e-6);
                assert!((p.damage(1., d, true) - factor * head_mult).abs() < 1e-6);
            }
        }
        assert_eq!(
            base_profile(Sniper)
                .unwrap()
                .damage(Sniper.esports_stats().damage, 1., true),
            142.5
        );
    }

    #[test]
    fn shotgun_repeats_eight_distinct_rays_even_on_vertical_aim() {
        let stats = Shotgun.esports_stats();
        assert_eq!(stats.pellets as usize, BUCKSHOT.len());
        let p = base_profile(Shotgun).unwrap();
        let rays: Vec<_> = (0..stats.pellets)
            .map(|i| p.direction(Vec3::Y, stats.spread, 0, i))
            .collect();
        for (i, ray) in rays.iter().enumerate() {
            assert!(ray.is_normalized() && !rays[..i].contains(ray));
            assert_eq!(*ray, p.direction(Vec3::Y, stats.spread, 173, i as u8));
        }
    }

    #[test]
    fn burst_replays_by_ordinal_despite_unrelated_rng_activity() {
        for weapon in [Smg, Rifle] {
            let p = base_profile(weapon).unwrap();
            let dir = |ordinal| p.direction(Vec3::NEG_Z, weapon.esports_stats().spread, ordinal, 0);
            let mut rng = SplitMix64::new(42);
            let cycle: Vec<_> = (0..BURST.len() as u32).map(dir).collect();
            assert_eq!(cycle[0], Vec3::NEG_Z);
            for (i, ray) in cycle.iter().enumerate() {
                assert!(ray.is_normalized() && !cycle[..i].contains(ray));
                for _ in 0..rng.range_u32(1, 30) {
                    rng.next_u64();
                }
                assert_eq!(*ray, dir((i + BURST.len()) as u32));
            }
        }
    }
}
