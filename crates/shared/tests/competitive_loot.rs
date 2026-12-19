use bevy::math::Vec2;
use sotd_shared::{
    competitive_loot::floor_loot,
    esports::{ESPORTS_SQUADS, gate_position},
    map::{Biome, Obstacle, ObstacleKind, Shape, WorldMap, biome_at, river_blocks_circle},
    movement::is_position_free,
    protocol::{LootItem, LootKind},
    weapons::WeaponKind::{self, *},
};

fn ground(item: &LootItem) -> Vec2 {
    Vec2::new(item.pos.x, item.pos.z)
}

#[test]
fn blocked_anchor_is_repaired_locally_or_fails_closed() {
    let anchor = gate_position(0, 1) + Vec2::new(1., 3.);
    let blocked = |radius| {
        WorldMap::from_obstacles(
            0,
            vec![Obstacle {
                shape: Shape::Cylinder {
                    center: anchor,
                    radius,
                    height: 5.,
                },
                kind: ObstacleKind::Rock,
                biome: biome_at(anchor),
            }],
            vec![],
        )
    };
    let map = blocked(2.);
    let loot = floor_loot(&map).unwrap();
    assert_eq!(loot, floor_loot(&map).unwrap());
    let p = ground(&loot[0]);
    assert!(p.distance(anchor) <= 8. && is_position_free(&map, p, 0.));
    assert_eq!(floor_loot(&blocked(10.)), Err(anchor));
}

#[test]
fn fixed_kits_are_complete_balanced_and_walkable() {
    let gun = |w: WeaponKind| LootKind::Weapon(w, w.esports_stats().mag);
    let ammo = LootKind::Ammo(30);
    let med = LootKind::Medkit;
    for seed in [0, 1, 42, 7919, 123456, u64::MAX] {
        let map = WorldMap::generate(seed);
        assert!(!map.prefab_obstacles.is_empty());
        let loot = floor_loot(&map).unwrap();
        assert_eq!(loot.len(), 115);
        assert_eq!(loot, floor_loot(&WorldMap::generate(seed)).unwrap());
        for (index, item) in loot.iter().enumerate() {
            let p = ground(item);
            assert_eq!(item.pos.y, 0.);
            assert!(is_position_free(&map, p, 0.) && !river_blocks_circle(p, 0.4));
            assert!(
                loot[..index]
                    .iter()
                    .all(|other| p.distance(ground(other)) >= 2.)
            );
        }
        for gate in 0..ESPORTS_SQUADS {
            let center = gate_position(gate, 1);
            let nearby: Vec<_> = loot
                .iter()
                .filter(|i| ground(i).distance(center) <= 18.)
                .collect();
            assert_eq!(
                nearby.iter().map(|i| i.kind).collect::<Vec<_>>(),
                [gun(Pistol), gun(Smg), gun(Rifle), ammo, ammo, med],
                "gate {gate}, seed {seed}"
            );
        }
        for biome in [Biome::Forest, Biome::Snow, Biome::Desert, Biome::Wasteland] {
            for (kind, count) in [
                (gun(Pistol), 4),
                (gun(Smg), 4),
                (gun(Rifle), 4),
                (gun(Shotgun), 1),
                (gun(Sniper), 1),
                (ammo, 9),
                (med, 5),
            ] {
                assert_eq!(
                    loot.iter()
                        .filter(|i| biome_at(ground(i)) == biome && i.kind == kind)
                        .count(),
                    count,
                    "{biome:?} {kind:?}, seed {seed}"
                );
            }
        }
        assert_eq!(
            loot.iter()
                .filter(|i| biome_at(ground(i)) == Biome::Loop)
                .map(|i| i.kind)
                .collect::<Vec<_>>(),
            [gun(Rifle), ammo, med]
        );
    }
}
