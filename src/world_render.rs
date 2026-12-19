//! 3D world rendering: static arena from `WorldMap`, atmosphere (sun, fog, sky, bloom),
//! the storm wall, player/loot visuals (children of net-driven entities) and shot effects.

mod actors;
mod atmosphere;
mod build;
#[cfg(not(target_arch = "wasm32"))]
mod debug;
mod geo;
mod kit;
mod objectives;
mod pressure;
mod palette;
mod power;
pub(crate) mod roster;
mod scenery;
mod surface;
mod tracers;
mod zone_wall;

use bevy::prelude::*;
use sotd_shared::map::WorldMap;

use build::{WorldMats, WorldRoot};
use kit::RenderKit;

pub struct WorldRenderPlugin;

impl Plugin for WorldRenderPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<RenderKit>()
            .init_resource::<WorldMats>()
            .add_systems(Startup, (atmosphere::setup_atmosphere, zone_wall::setup_zone))
            .add_systems(
                Update,
                (
                    rebuild_world,
                    pressure::render_predators,
                    atmosphere::configure_camera,
                    atmosphere::update_atmosphere,
                    zone_wall::update_zone,
                    objectives::update_core_roots,
                    objectives::update_vault_roots,
                    objectives::update_port_roots,
                    objectives::animate_core_visuals,
                    objectives::animate_port_lights,
                    objectives::update_beacon_visuals,
                    actors::update_parachutes,
                    actors::animate_survivors,
                    actors::animate_legs.after(actors::animate_survivors),
                    actors::update_squad_downed_markers,
                    actors::update_downed_materials,
                    actors::update_held_weapons,
                    actors::animate_loot,
                    tracers::update_fx,
                ),
            )
            .add_systems(Update, (power::update_pad_visuals, power::update_projectiles))
            .add_observer(actors::on_player_added)
            .add_observer(actors::on_loot_added)
            .add_observer(objectives::on_core_added)
            .add_observer(objectives::on_core_removed)
            .add_observer(objectives::on_port_added)
            .add_observer(objectives::on_port_removed)
            .add_observer(objectives::on_esports_added)
            .add_observer(objectives::on_esports_removed)
            .add_observer(power::on_pad_added)
            .add_observer(power::on_projectile_added)
            .add_observer(tracers::on_shot);
        #[cfg(not(target_arch = "wasm32"))]
        debug::plugin(app);
    }
}

/// (Re)build the static world whenever `WorldMap` is inserted or changed to a new seed.
#[allow(clippy::too_many_arguments)]
fn rebuild_world(
    mut commands: Commands,
    map: Option<Res<WorldMap>>,
    roots: Query<Entity, With<WorldRoot>>,
    kit: Res<RenderKit>,
    server: Res<AssetServer>,
    mut mats: ResMut<WorldMats>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut built_seed: Local<Option<u64>>,
) {
    let Some(map) = map else {
        if built_seed.take().is_some() {
            for e in &roots {
                commands.entity(e).despawn();
            }
        }
        return;
    };
    if !map.is_changed() || (*built_seed == Some(map.seed) && !roots.is_empty()) {
        return;
    }
    for e in &roots {
        commands.entity(e).despawn();
    }
    let stats = build::build_world(&mut commands, &map, &kit, &mut mats, &mut meshes, &mut materials, &server);
    *built_seed = Some(map.seed);
    info!(
        "world_render: built seed {} - {} obstacles, {} landmarks -> {} entities ({} merged batches), {} world materials",
        map.seed,
        map.obstacles.len(),
        map.landmarks.len(),
        stats.entities,
        stats.batches,
        mats.len()
    );
}
