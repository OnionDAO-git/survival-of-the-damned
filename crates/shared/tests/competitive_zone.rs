use bevy::math::Vec2;
use sotd_shared::esports::{ESPORTS_ZONE_PHASES, FinalArena};
use sotd_shared::rng::SplitMix64;
use sotd_shared::zone::{ZONE_PHASES, ZoneState, next_center};

fn competitive_path(seed: u64, target: Vec2) -> Vec<Vec2> {
    let mut zone = ZoneState::new_esports(seed, target);
    let mut centers = Vec::new();
    for phase in ESPORTS_ZONE_PHASES {
        let (previous, radius) = (zone.center, zone.radius);
        zone.tick(phase.wait + phase.shrink);
        assert_eq!(zone.radius, phase.end_radius);
        assert!(
            previous.distance(zone.center) + zone.radius <= radius + 1e-4,
            "ring escaped previous ring: target={target}, seed={seed}, radius={radius}"
        );
        if zone.radius >= 35.0 {
            assert!(
                zone.center.distance(target) + 35.0 <= zone.radius + 1e-4,
                "lost final ring: target={target}, seed={seed}, radius={}",
                zone.radius
            );
        }
        if zone.radius <= 35.0 {
            assert_eq!(zone.center, target);
        }
        centers.push(zone.center);
    }
    assert!(zone.finished());
    centers
}

#[test]
fn competitive_rings_nest_around_actual_arena_with_seeded_variation() {
    for arena in FinalArena::ALL {
        for offset in [Vec2::ZERO, Vec2::new(7.0, -6.0)] {
            let target = arena.center() + offset;
            let first = competitive_path(0, target)[0];
            let mut varied = false;
            for seed in 0..32 {
                let path = competitive_path(seed, target);
                assert_eq!(path, competitive_path(seed, target));
                varied |= path[0] != first;
            }
            assert!(varied, "identical first rings for {target}");
        }
    }
}

#[test]
fn classic_zone_uses_unmodified_next_center_sequence() {
    for seed in 0..32 {
        let mut rng = SplitMix64::new(seed);
        let mut zone = ZoneState::new(seed);
        for phase in ZONE_PHASES {
            let expected = next_center(&mut rng, zone.center, zone.radius, phase.end_radius);
            assert_eq!(zone.next_center, expected);
            zone.tick(phase.wait + phase.shrink);
            assert_eq!(zone.center, expected);
        }
    }
}
