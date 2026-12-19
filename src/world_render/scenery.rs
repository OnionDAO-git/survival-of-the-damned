//! Vertex-colored world models. The runtime GLBs have one unit-sized primitive,
//! centered in XZ with its base at y=0; no scene hierarchy is needed.

use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::gltf::GltfAssetLabel;
use bevy::prelude::*;
use sotd_shared::consts::{MAP_HALF, RIVER_OUTER};
use sotd_shared::map::{Biome, Obstacle, ObstacleKind as K, Shape, WorldMap, biome_at};
use sotd_shared::rng::SplitMix64;

pub(super) struct Scenery<'a> {
    root: Entity,
    server: &'a AssetServer,
    material: Handle<StandardMaterial>,
    meshes: HashMap<&'static str, Handle<Mesh>>,
    compound_parts: Vec<bool>,
    pub entities: usize,
}

pub(super) fn spawn<'a>(
    commands: &mut Commands,
    root: Entity,
    map: &WorldMap,
    server: &'a AssetServer,
    material: Handle<StandardMaterial>,
) -> Scenery<'a> {
    let mut scenery = Scenery {
        root,
        server,
        material,
        meshes: HashMap::new(),
        compound_parts: vec![false; map.obstacles.len()],
        entities: 0,
    };
    scenery.landmarks(commands, map);
    scenery.compound_parts[map.prefab_obstacles.clone()].fill(true);
    for p in &map.prefabs {
        scenery.place(commands, p.name, p.base, p.size, p.turns as f32 * FRAC_PI_2);
    }
    scenery.ground_details(commands, map);
    scenery
}

impl Scenery<'_> {
    fn place(&mut self, commands: &mut Commands, name: &'static str, base: Vec3, size: Vec3, yaw: f32) {
        let mesh = self.meshes.entry(name).or_insert_with(|| {
            let label = GltfAssetLabel::Primitive { mesh: 0, primitive: 0 };
            self.server.load(label.from_asset(format!("world/{name}.glb")))
        });
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(self.material.clone()),
            Transform::from_translation(base).with_scale(size).with_rotation(Quat::from_rotation_y(yaw)),
            ChildOf(self.root),
        ));
        self.entities += 1;
    }

    fn landmarks(&mut self, commands: &mut Commands, map: &WorldMap) {
        for lm in &map.landmarks {
            // WorldMap::build_landmarks: dimensions in local axes. The temple's
            // long axis is Z in the asset and X in the map. Both north-facing
            // compounds extend farther toward -Z than their map anchor.
            let (name, size, yaw, dz, kind) = match lm.name {
                "Sunken Doric Temple" => ("doric-temple", Vec3::new(17., 11., 25.), FRAC_PI_2, 0., K::Temple),
                "Ranger Lookout Tower" => ("lookout-tower", Vec3::new(5.2, 16., 5.2), 0., 0., K::Wall),
                "Great Pyramid" => ("great-pyramid", Vec3::new(40., 20., 40.), 0., 0., K::Pyramid),
                "Guardian Sphinx" => ("sphinx-statue", Vec3::new(6., 11., 20.), PI, -2., K::Sphinx),
                "Sector-4 Fallout Bunker" => ("bunker", Vec3::new(18., 7., 15.), PI, -1.5, K::Bunker),
                _ => continue,
            };
            let base = lm.pos.extend(0.).xzy() + Vec3::Z * dz;
            self.place(commands, name, base, size, yaw);

            // Only suppress matching parts inside this particular footprint.
            // The lookout cabin is an elevated Wall; leave ground walls alone.
            let half = if kind == K::Temple { size.zx() } else { size.xz() } * 0.5;
            for i in map.obstacles_near(base.xz(), half.max_element()) {
                let o = &map.obstacles[i];
                let part = match kind {
                    K::Temple => matches!(o.kind, K::Temple | K::Column),
                    K::Wall => o.kind == K::Column || (o.kind == K::Wall && o.shape.y_range().0 == 13.),
                    _ => o.kind == kind,
                };
                let (min, max) = o.shape.footprint_aabb();
                if part && ((min + max) * 0.5 - base.xz()).abs().cmple(half).all() {
                    self.compound_parts[i] = true;
                }
            }
        }
    }

    /// Place a model whose long axis is fixed in local space (`long_x` selects it)
    /// rotated onto the long axis of the collision box.
    fn place_directional(&mut self, commands: &mut Commands, name: &'static str, base: Vec3, size: Vec3, hash: u32, long_x: bool) {
        let turn = (size.x > size.z) != long_x;
        let local_size = if turn { size.zyx() } else { size };
        let angle = if turn { FRAC_PI_2 } else { 0. } + if hash & 0x200 != 0 { PI } else { 0. };
        self.place(commands, name, base, local_size, angle);
    }

    /// True if the obstacle is represented by a model instead of a procedural batch.
    pub(super) fn obstacle(&mut self, commands: &mut Commands, i: usize, o: &Obstacle, hash: u32) -> bool {
        if self.compound_parts[i] {
            return true;
        }
        let (base, size) = match o.shape {
            Shape::Box { center, half } => (center - Vec3::Y * half.y, half * 2.),
            Shape::Cylinder { center, radius, height } => {
                (center.extend(0.).xzy(), Vec3::new(2. * radius, height, 2. * radius))
            }
        };
        let yaw = (hash & 255) as f32 * TAU / 256.;
        let variant = (hash >> 12) % 3;
        let name = match o.kind {
            K::Spire => "crown-tower-01",
            K::Skyscraper if variant == 1 => "district-tower",
            K::Skyscraper if variant == 2 && size.y < 40. => "district-hotel",
            K::Skyscraper if size.y >= 40. => "glass-supertall-01",
            K::Skyscraper => {
                if hash & 0x100 == 0 {
                    // Sink the sign's foot into the roof below the antennae.
                    let roof = base + Vec3::Y * (size.y * 0.85);
                    let facing = if base.z > 0. { PI } else { 0. };
                    self.place(commands, "giant-billboard-01", roof, Vec3::new(size.x * 0.8, 10., 1.), facing);
                }
                "corporate-hq-01"
            }
            K::Tree | K::Pine | K::Palm => {
                // The collision cylinder describes the trunk, not the crown.
                let (name, spread) = match (o.kind, variant) {
                    (K::Tree, 1) => ("district-oak", 7.),
                    (K::Pine, 1) => ("district-pine", 4.),
                    (K::Palm, 1) => ("frontier-palm", 6.),
                    (K::Tree, _) => ("oak", 7.),
                    (K::Pine, _) => ("pine", 4.),
                    _ => ("date-palm", 6.),
                };
                self.place(commands, name, base, size * Vec3::new(spread, 1., spread), yaw);
                return true;
            }
            K::IceBlock if variant == 1 => "frontier-ice",
            K::IceBlock => "iceberg",
            K::Dome if variant == 1 => "frontier-lab",
            K::Dome => "habitat-module",
            K::Radome => "radome",
            K::Rock if o.biome == Biome::Forest => "district-rock",
            K::Rock if o.biome == Biome::Wasteland => "salvage-rock",
            K::Ruin if o.biome == Biome::Desert => {
                // The wall's long axis is local X.
                self.place_directional(commands, "frontier-wall", base, size, hash, true);
                return true;
            }
            K::Ruin if o.biome == Biome::Wasteland && size.y < 14. && variant != 0 => "salvage-ruin",
            K::Ruin if o.biome == Biome::Wasteland => "collapsed-office-ruin",
            K::Car => {
                // Cars are long in local Z.
                let name = if variant == 2 { "salvage-truck" } else { "salvage-sedan" };
                self.place_directional(commands, name, base, size, hash, false);
                return true;
            }
            K::Crate if o.biome == Biome::Wasteland && hash % 5 == 0 => {
                // Grow through existing cover; retain the crate at its base.
                self.place(commands, "dead-tree", base, Vec3::new(3., 7., 2.), yaw);
                return false;
            }
            K::Crate if o.biome == Biome::Snow => "frontier-cargo",
            K::Crate if o.biome == Biome::Wasteland => "salvage-crate",
            _ => return false,
        };
        // Vary the yaw of towers and icebergs by half-turns via hash; a PI rotation
        // about the centered pivot preserves the collision AABB.
        let yaw = if matches!(o.kind, K::Skyscraper | K::IceBlock) && hash & 0x200 != 0 { PI } else { 0. };
        self.place(commands, name, base, size, yaw);
        true
    }

    fn ground_details(&mut self, commands: &mut Commands, map: &WorldMap) {
        let mut rng = SplitMix64::new(map.seed ^ 0xDEC0_1234);
        for (biome, name, size, count) in [
            (Biome::Snow, "crevasse", Vec3::new(9., 0.12, 9.), 24),
            (Biome::Wasteland, "crater", Vec3::new(10., 0.18, 10.), 12),
            (Biome::Wasteland, "radioactive-puddle", Vec3::new(5., 0.08, 5.), 18),
        ] {
            let mut placed = 0;
            for _ in 0..400 {
                let p = Vec2::new(rng.range_f32(-MAP_HALF, MAP_HALF), rng.range_f32(-MAP_HALF, MAP_HALF));
                let clear = size.x * 0.5;
                if biome_at(p) != biome || p.length() < RIVER_OUTER + clear || super::surface::near_town(p) || !map.is_open_spot(p, clear) {
                    continue;
                }
                self.place(commands, name, p.extend(0.01).xzy(), size, rng.range_f32(0., TAU));
                placed += 1;
                if placed >= count {
                    break;
                }
            }
        }
    }
}
