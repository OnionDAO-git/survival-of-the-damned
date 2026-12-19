//! Thin wrappers over the shared simulation used by prediction, the camera and offline mode.

use bevy::prelude::*;
use sotd_shared::{
    combat,
    map::WorldMap,
    movement::{MoveState, PlayerInput, step_drop, step_player},
    protocol::PlayerState,
};

/// Advances `state` by one tick for a player in `player_state`. No-op for Dead/Spectating.
pub(super) fn step(state: &mut MoveState, input: &PlayerInput, player_state: PlayerState, dt: f32, map: &WorldMap) {
    match player_state {
        PlayerState::Dropping => {
            step_drop(state, input, dt, map);
        }
        PlayerState::Alive | PlayerState::Lobby => step_player(state, input, dt, map),
        PlayerState::Dead | PlayerState::Spectating => {}
    }
}

/// First world obstacle along the ray: (distance, point).
pub(super) fn raycast_world(map: Option<&WorldMap>, origin: Vec3, dir: Vec3, max_dist: f32) -> Option<(f32, Vec3)> {
    combat::raycast_world(map?, origin, dir, max_dist).map(|h| (h.dist, h.point))
}
