use super::{Builder, ObstacleKind, ground_box, prefabs::prefab, rects_overlap};
use bevy::prelude::*;

/// Ground-center pivot and full local dimensions before positive quarter turns about Y.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PrefabPlacement {
    pub name: &'static str,
    pub base: Vec3,
    pub size: Vec3,
    pub turns: u8,
}

// Plan in the south district's frame: local X runs along the cross street,
// local Z runs outward from the plaza. Rotate boxes exactly as well as their centers.
fn rotate(p: Vec2, turns: u8) -> Vec2 {
    match turns % 4 {
        0 => p,
        1 => Vec2::new(p.y, -p.x),
        2 => -p,
        _ => Vec2::new(-p.y, p.x),
    }
}

const CITY: f32 = 42.0;
const OUTER: f32 = 124.0;

pub(super) fn on_cross_street(min: Vec2, max: Vec2) -> bool {
    // Include a metre of clearance for players at the ends of the streets.
    for (radius, reach) in [(CITY, 8.0), (OUTER, 36.0)] {
        for turns in 0..4 {
            let center = rotate(Vec2::new(0.0, radius), turns);
            let half = rotate(Vec2::new(reach + 1.0, 5.0), turns).abs();
            if rects_overlap(min, max, center - half, center + half) {
                return true;
            }
        }
    }
    false
}

struct Plan<'a> {
    builder: &'a mut Builder,
    placements: Vec<PrefabPlacement>,
    district: u8,
}

#[derive(Clone, Copy)]
enum Cover {
    Scene,
    Solid,
    Lamp,
}

impl Plan<'_> {
    fn place(
        &mut self,
        name: &'static str,
        x: f32,
        z: f32,
        size: Vec3,
        yaw: u8,
    ) -> PrefabPlacement {
        let p = rotate(Vec2::new(x, z), self.district);
        let placement = PrefabPlacement {
            name,
            base: Vec3::new(p.x, 0.0, p.y),
            size,
            turns: (self.district + yaw) % 4,
        };
        self.placements.push(placement);
        placement
    }

    fn lot(&mut self, name: &'static str, x: f32, z: f32, span: f32, yaw: u8, cover: Cover) {
        let (dimensions, samples) = prefab(name);
        let size = Vec3::from_array(dimensions) * (span / dimensions[0].max(dimensions[2]));
        let p = self.place(name, x, z, size, yaw);
        let center = Vec2::new(p.base.x, p.base.z);
        let half = Vec2::new(size.x, size.z) * 0.5;
        // Reserve the entire pad, including its corners and walkable alleys.
        self.builder.keepouts.push((center, half.length()));
        match cover {
            Cover::Lamp => return,
            Cover::Solid => {
                let h = rotate(half, p.turns).abs();
                self.builder.force(
                    ground_box(center.x, center.y, h.x, size.y, h.y),
                    ObstacleKind::Wall,
                );
                return;
            }
            Cover::Scene => {}
        }

        let cell = half / 3.0;
        let height = |sample: u8| f32::from(sample) / 255.0 * size.y;
        const MIN_COVER: f32 = 0.85;
        for (row, samples) in samples.chunks_exact(6).enumerate() {
            let mut col = 0;
            while col < 6 {
                let start = col;
                let first = height(samples[col]);
                col += 1;
                if first < MIN_COVER {
                    continue;
                }
                // Coalesce level roof runs but never bridge a ground-level gap.
                let mut top = first;
                while col < 6 {
                    let next = height(samples[col]);
                    if next < MIN_COVER || (next - first).abs() > (0.2 * first).max(0.4) {
                        break;
                    }
                    top = top.max(next);
                    col += 1;
                }
                let offset = Vec2::new((start + col) as f32 * 0.5, row as f32 + 0.5) * cell - half;
                let at = center + rotate(offset, p.turns);
                let h = rotate(Vec2::new((col - start) as f32, 1.0) * cell * 0.5, p.turns).abs();
                self.builder
                    .force(ground_box(at.x, at.y, h.x, top, h.y), ObstacleKind::Wall);
            }
        }
    }

    fn streets(&mut self, road: &'static str, junction: &'static str, radius: f32) {
        // Keep curbs shallow and tile each stretch exactly up to the junction.
        let tile = |length| Vec3::new(8.0, 0.14, length);
        let (start, end, spurs) = if radius == CITY {
            (16.0, 68.0, 1)
        } else {
            (84.0, 156.0, 4)
        };
        for (from, to) in [(start, radius - 4.0), (radius + 4.0, end)] {
            let count = ((to - from) / 8.0).round() as usize;
            let length = (to - from) / count as f32;
            for i in 0..count {
                self.place(road, 0.0, from + (i as f32 + 0.5) * length, tile(length), 0);
            }
        }
        self.place(junction, 0.0, radius, tile(8.0), 0);
        let length = if radius == CITY { 4.0 } else { 8.0 };
        // Narrow the short Loop stubs to miss the corners of the 12 m lots.
        let mut spur = tile(length);
        if radius == CITY {
            spur.x = 6.8;
        }
        for side in [-1.0, 1.0] {
            for i in 0..spurs {
                let offset = 4.0 + (i as f32 + 0.5) * length;
                self.place(road, side * offset, radius, spur, 1);
            }
        }
    }
}

pub(super) fn build(builder: &mut Builder) -> Vec<PrefabPlacement> {
    use Cover::*;
    let mut plan = Plan {
        builder,
        placements: Vec::new(),
        district: 0,
    };
    for district in 0..4 {
        plan.district = district;
        plan.streets("city-road", "city-junction", CITY);
        plan.lot("city-lamp", -5.5, 25.0, 1.85, 0, Lamp);
        plan.lot("city-barrier", 5.5, 32.0, 3.7, 3, Solid);
        plan.lot("city-vehicle", -5.6, 54.0, 3.6, 0, Solid);
        let city_lots = match district {
            0 => Some(["city-5", "city-6"]),
            1 => Some(["city-1", "city-2"]),
            3 => Some(["city-3", "city-4"]),
            _ => None,
        };
        if let Some([left, right]) = city_lots {
            plan.lot(left, -13.5, 51.5, 12.0, 1, Scene);
            plan.lot(right, 13.5, 51.5, 12.0, 3, Scene);
        }

        // Inner row first, then the opposite frontage. The two vacant east
        // lots hold a lookout and a stretch of scrap fence instead.
        let (road, junction, barrier, utility, lots): (_, _, _, _, &[&str]) = match district {
            0 => (
                "south-road",
                "south-junction",
                "south-barrier",
                "south-utility",
                &[
                    "south-1", "south-5", "south-3", "south-2", "south-7", "south-6", "south-4",
                    "south-8",
                ],
            ),
            1 => (
                "east-road",
                "east-junction",
                "east-barrier",
                "east-utility",
                &["east-1", "east-2", "east-3", "east-4", "east-5", "east-6"],
            ),
            2 => (
                "north-road",
                "north-junction",
                "north-barrier",
                "north-utility",
                &[
                    "north-1", "north-2", "north-3", "north-4", "north-5", "north-6", "north-7",
                    "north-8",
                ],
            ),
            _ => (
                "west-road",
                "west-road",
                "west-barrier",
                "west-utility",
                &[
                    "west-1", "west-2", "west-3", "west-4", "west-5", "west-6", "west-7", "west-8",
                ],
            ),
        };
        plan.streets(road, junction, OUTER);
        for (i, &name) in lots.iter().enumerate() {
            let x = [-30.0, -14.0, 14.0, 30.0][i % 4];
            // Leave the northernmost possible sphinx paws (z=142) clear.
            let (z, span, yaw) = if i < 4 {
                // The cabin's porch is +X rather than +Z.
                (111.0, 14.0, if name == "west-1" { 3 } else { 0 })
            } else if district == 0 && x > 0.0 {
                (134.0, 10.0, 2)
            } else {
                (137.0, 12.0, 2)
            };
            // The freestanding cabins and huts must not scale to lot-filling giants.
            let span = match name {
                "west-5" => 2.2,
                "west-3" | "west-4" | "south-4" => 4.5,
                "north-4" | "north-5" | "north-6" | "south-2" => 6.,
                "south-1" | "east-4" => 8.,
                _ => span,
            };
            // Berth the ice harbor on the riverbank instead of far inland.
            if name == "north-8" {
                plan.lot(name, 16., 89., 14., 2, Scene);
                continue;
            }
            plan.lot(name, x, z, span, yaw, Scene);
        }
        plan.lot(barrier, -6.0, 103.0, 3.2, 1, Solid);
        plan.lot(utility, 6.0, 145.0, 2.5, 3, Solid);
        match district {
            0 => {
                plan.lot("south-9", 16.0, 89.0, 14.0, 2, Scene);
                plan.lot("south-stall", -39.0, 119.0, 3.4, 1, Solid);
            }
            1 => {
                plan.lot("east-tower", 15.0, 137.0, 5.0, 2, Solid);
                plan.lot("east-fence", 22.0, 134.0, 6.0, 2, Solid);
            }
            2 => plan.lot("north-vehicle", -39.0, 119.0, 4.5, 0, Solid),
            _ => plan.lot("west-tent", -39.0, 119.0, 4.0, 1, Solid),
        }
    }
    plan.placements
}
