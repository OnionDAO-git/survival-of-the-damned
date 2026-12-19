mod audio;
mod common;
mod hud;
mod net;
mod world_render;

use bevy::prelude::*;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(AssetPlugin {
            meta_check: bevy::asset::AssetMetaCheck::Never,
            ..default()
        }).set(WindowPlugin {
            primary_window: Some(Window {
                title: "Survival of the Damned".to_string(),
                fit_canvas_to_parent: true,
                ..default()
            }),
            ..default()
        }))
        .add_plugins((common::CommonPlugin, net::NetPlugin, world_render::WorldRenderPlugin, hud::HudPlugin, audio::AudioPlugin))
        .run();
}
