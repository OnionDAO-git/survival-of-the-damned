//! Client networking, input, client-side prediction and the over-the-shoulder camera.
//!
//! - `connection`: replicon/renet2 WebSocket client, reconnects, map + local-player discovery.
//! - `input`: cursor lock, mouse look, action keys (fire/reload/pickup/...).
//! - `predict`: 30 Hz input send + prediction/reconciliation, Transform driving for players/loot.
//! - `camera`: the single `MainCamera` rig.
//! - `offline`: local sandbox match (`SOTD_OFFLINE=1` / `?offline=1`).

mod camera;
mod caster;
mod connection;
mod input;
#[cfg(not(target_arch = "wasm32"))]
mod native_ws;
mod offline;
mod predict;
mod sim;

use bevy::prelude::*;
use bevy_replicon::prelude::*;
use bevy_replicon_renet2::RepliconRenetPlugins;
use sotd_shared::{consts::TICK_HZ, protocol::ProtocolPlugin};

use crate::common::{ClientConfig, ConnStatus};

pub struct NetPlugin;

/// Ordering inside `Update` / `PostUpdate` for the net plugin's systems.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NetSystems {
    /// Cursor lock + mouse look + action keys (Update).
    Input,
    /// Player/loot Transform driving (PostUpdate, before transform propagation).
    Transforms,
    /// Camera rig (PostUpdate, after `Transforms`).
    Camera,
}

impl Plugin for NetPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((RepliconPlugins, RepliconRenetPlugins, ProtocolPlugin))
            .insert_resource(Time::<Fixed>::from_hz(TICK_HZ))
            .configure_sets(
                PostUpdate,
                (NetSystems::Transforms, NetSystems::Camera).chain().before(TransformSystems::Propagate),
            )
            .add_plugins((connection::plugin, input::plugin, predict::plugin, camera::plugin));

        let offline = app.world().get_resource::<ClientConfig>().is_some_and(|c| c.offline);
        if offline {
            app.insert_resource(ConnStatus::Offline).add_plugins(offline::plugin);
        }
    }
}
