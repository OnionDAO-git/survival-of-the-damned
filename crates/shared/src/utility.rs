//! Circuit tactical equipment. No weapon slots or client-supplied targets.
use bevy::prelude::*;
use bevy_replicon::prelude::*;
use serde::{Deserialize, Serialize};

pub const SNARE_SPEED: f32 = 0.45;

/// Public movement constraint only; its expiration remains server-private.
#[derive(Component, Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Snared;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Utility {
    Grapple,
    Cryo,
    Thumper,
    Smoke,
    Trap,
}

impl Utility {
    pub const ALL: [Self; 5] = [Self::Grapple, Self::Cryo, Self::Thumper, Self::Smoke, Self::Trap];
    pub fn label(self) -> &'static str {
        match self {
            Self::Grapple => "Grapple hook",
            Self::Cryo => "Cryo overshield",
            Self::Thumper => "Seismic thumper",
            Self::Smoke => "Smoke cloak",
            Self::Trap => "Bear trap",
        }
    }
    pub fn timing(self) -> (f32, f32) {
        match self {
            Self::Grapple => (60., 120.),
            Self::Cryo => (150., 150.),
            Self::Thumper | Self::Smoke => (180., 150.),
            Self::Trap => (120., 120.),
        }
    }
    pub fn usable(self, carrying: bool) -> bool {
        !carrying || !matches!(self, Self::Grapple | Self::Smoke)
    }
}

#[derive(Component, Clone, Copy, Debug, Serialize, Deserialize)]
#[require(Replicated)]
pub struct TacticalPad {
    pub pos: Vec2,
    pub kind: Utility,
    pub ready: bool,
}

#[derive(Component, Clone, Copy, Debug, Serialize, Deserialize)]
pub struct UtilitySlot {
    pub kind: Utility,
    pub charges: u8,
}

#[derive(Event, Clone, Copy, Debug, Serialize, Deserialize)]
pub struct TacticalAction;

pub(crate) fn register(app: &mut App) {
    app.replicate::<TacticalPad>()
        .replicate::<UtilitySlot>()
        .replicate::<Snared>()
        .add_client_event::<TacticalAction>(Channel::Ordered);
}
