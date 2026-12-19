use bevy::math::Vec2;
use sotd_shared::consts::PLAYER_RADIUS;
use sotd_shared::esports::{ESPORTS_SQUAD_SIZE, ESPORTS_SQUADS, gate_position};
use sotd_shared::map::{ObstacleKind, PrefabPlacement, Shape, WorldMap};

#[test]
fn streets_stay_open_after_scatter() {
    for seed in [0, 42, 7919, 123456, u64::MAX] {
        let map = WorldMap::generate(seed);
        assert!(map.obstacles.len() < 3000);
        let check = |p| assert!(map.is_open_spot(p, PLAYER_RADIUS), "seed {seed}: {p:?}");
        for axis in [Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y] {
            for r in 16..=156 {
                check(axis * r as f32);
            }
            for (r, reach) in [(42.0, 8), (124.0, 36)] {
                for x in -reach..=reach {
                    check(axis * r + axis.perp() * x as f32);
                }
            }
        }
        assert!(!map.prefab_obstacles.is_empty());
        for i in map.prefab_obstacles.clone() {
            let o = &map.obstacles[i];
            assert_eq!(o.kind, ObstacleKind::Wall);
            let Shape::Box { center, half } = o.shape else {
                panic!("non-box cover")
            };
            assert_eq!(center.y, half.y);
            assert!(
                map.obstacles_near(Vec2::new(center.x, center.z), 0.0)
                    .contains(&i)
            );
        }
    }
}

fn footprint(p: &PrefabPlacement) -> (Vec2, Vec2) {
    let size = if p.turns % 2 == 0 {
        Vec2::new(p.size.x, p.size.z)
    } else {
        Vec2::new(p.size.z, p.size.x)
    };
    (Vec2::new(p.base.x, p.base.z), size * 0.5)
}

#[test]
fn lots_do_not_overlap_roads_other_lots_or_gates() {
    let map = WorldMap::generate(42);
    let mut scenes = 0;
    for (i, p) in map.prefabs.iter().enumerate() {
        let (center, half) = footprint(p);
        for other in &map.prefabs[..i] {
            let (q, h) = footprint(other);
            let overlap = half + h - (center - q).abs();
            assert!(overlap.min_element() < 0.001, "{p:?} overlaps {other:?}");
        }
        if p.name.ends_with("-road") || p.name.ends_with("-junction") {
            continue;
        }
        if p.name.ends_with(|c: char| c.is_ascii_digit()) {
            scenes += 1;
        }
        for squad in 0..ESPORTS_SQUADS {
            for member in 0..ESPORTS_SQUAD_SIZE {
                let delta = (gate_position(squad, member) - center).abs() - half;
                assert!(delta.max_element() > PLAYER_RADIUS, "{p:?} at gate {squad}");
            }
        }
    }
    assert_eq!(scenes, 6 + 8 + 8 + 6 + 9);
}
