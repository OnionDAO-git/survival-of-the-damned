//! Thin wrappers over the shared simulation used by prediction, the camera and offline mode.

use bevy::prelude::*;
use sotd_shared::{
    combat,
    map::WorldMap,
    movement::{MoveState, MovementModifiers, PlayerInput, step_drop, step_player_modified},
    protocol::PlayerState,
};

/// Advances `state` by one tick for a player in `player_state`. No-op for Dead/Spectating.
pub(super) fn step(state: &mut MoveState, input: &PlayerInput, player_state: PlayerState, modifiers: MovementModifiers, dt: f32, map: &WorldMap) {
    match player_state {
        PlayerState::Dropping => {
            modifiers.constrain(state, input);
            step_drop(state, &modifiers.input(*input), dt, map);
            modifiers.constrain(state, input);
        }
        PlayerState::Alive | PlayerState::Lobby | PlayerState::Downed => {
            step_player_modified(state, input, modifiers, dt, map)
        }
        PlayerState::Dead | PlayerState::Spectating => {}
    }
}

/// First world obstacle along the ray: (distance, point).
pub(super) fn raycast_world(map: Option<&WorldMap>, origin: Vec3, dir: Vec3, max_dist: f32) -> Option<(f32, Vec3)> {
    combat::raycast_world(map?, origin, dir, max_dist).map(|h| (h.dist, h.point))
}
