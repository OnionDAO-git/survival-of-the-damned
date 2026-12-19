//! Published Crownfall floor supplies. Input is the static arena, never round state or RNG.
use bevy::math::{Vec2, Vec3};

use crate::{
    consts::AMMO_PICKUP,
    esports::{ESPORTS_SQUADS, SQUAD_GATE_RADIUS, gate_position},
    map::{WorldMap, biome_at, det_sin_cos},
    movement::is_position_free,
    protocol::{LootItem, LootKind},
    weapons::WeaponKind::{self, *},
};

const fn weapon(w: WeaponKind) -> LootKind {
    LootKind::Weapon(w, w.esports_stats().mag)
}
const AMMO: LootKind = LootKind::Ammo(AMMO_PICKUP);

// (outwards, towards the next numbered gate, item), in metres from the middle seat.
// Putting every column on the same side assigns even the four boundary gates unambiguously.
const GATE: [(f32, f32, LootKind); 6] = [
    (1., 3., weapon(Pistol)),
    (1., 6., weapon(Smg)),
    (1., 9., weapon(Rifle)),
    (4., 3., AMMO),
    (4., 6., AMMO),
    (4., 9., LootKind::Medkit),
];
const CROSS_STREET: [(f32, LootKind); 4] = [
    (-15., weapon(Shotgun)),
    (-5., weapon(Sniper)),
    (5., AMMO),
    (15., LootKind::Medkit),
];
const CENTER: [(f32, LootKind); 3] = [(29., weapon(Rifle)), (32., AMMO), (35., LootKind::Medkit)];
const SPACING: f32 = 2.;

/// Returns a complete allocation, or the first unplaceable anchor (e.g. on an invalid
/// custom map). Never award one district a partial kit or silently spawn inside a wall.
pub fn floor_loot(map: &WorldMap) -> Result<Vec<LootItem>, Vec2> {
    let mut items = Vec::<LootItem>::new();
    let mut place = |desired: Vec2, kind| -> Result<(), Vec2> {
        let biome = biome_at(desired);
        let available = |p: Vec2| {
            biome_at(p) == biome
                && is_position_free(map, p, 0.)
                // Leave room to walk up to each pickup, not merely stand on its center.
                && map.is_open_spot(p, 1.)
                && items.iter().all(|i| {
                    Vec2::new(i.pos.x, i.pos.z).distance_squared(p) >= SPACING * SPACING
                })
        };
        let p = if available(desired) {
            desired
        } else {
            // Nearest rings first, fixed angle order. No unconstrained/random fallback.
            (1..=8)
                .flat_map(|r| {
                    let n = 8 * r;
                    (0..n).map(move |i| {
                        let (s, c) = det_sin_cos(std::f32::consts::TAU * i as f32 / n as f32);
                        desired + Vec2::new(c, s) * r as f32
                    })
                })
                .find(|&p| available(p))
                .ok_or(desired)?
        };
        items.push(LootItem {
            pos: Vec3::new(p.x, 0., p.y),
            kind,
        });
        Ok(())
    };
    for gate in 0..ESPORTS_SQUADS {
        let center = gate_position(gate, 1);
        let out = center / SQUAD_GATE_RADIUS;
        for (r, t, kind) in GATE {
            place(center + r * out + t * out.perp(), kind)?;
        }
    }
    for out in [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y] {
        for (t, kind) in CROSS_STREET {
            place(124. * out + t * out.perp(), kind)?;
        }
    }
    for (x, kind) in CENTER {
        place(Vec2::new(x, 0.), kind)?;
    }
    Ok(items)
}
