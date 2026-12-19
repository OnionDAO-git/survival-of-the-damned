//! Fixed-timer Crownfall power weapon spawns.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PowerWeaponKind {
    HeavyShotgun,
    RailSniper,
    RocketLauncher,
}

impl PowerWeaponKind {
    pub const ALL: [Self; 3] = [Self::HeavyShotgun, Self::RailSniper, Self::RocketLauncher];

    pub const fn pad_id(self) -> u8 {
        match self {
            Self::HeavyShotgun => 0,
            Self::RailSniper => 1,
            Self::RocketLauncher => 2,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::HeavyShotgun => "Heavy Shotgun",
            Self::RailSniper => "Rail Sniper",
            Self::RocketLauncher => "Rocket Launcher",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PowerPadState {
    #[default]
    Waiting,
    Announced,
    Available,
    Cooldown,
    Exhausted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerPadTransition {
    None,
    Announced,
    Available,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PowerPadTick {
    pub state: PowerPadState,
    pub time_remaining: f32,
    pub transition: PowerPadTransition,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PowerPadSpec {
    pub kind: PowerWeaponKind,
    pub first_spawn: f32,
    pub respawn: Option<f32>,
}

pub const ANNOUNCEMENT_LEAD: f32 = 15.0;
pub const DROPPED_DESPAWN: f32 = 20.0;
pub const POWER_PADS: [PowerPadSpec; 3] = [
    PowerPadSpec {
        kind: PowerWeaponKind::HeavyShotgun,
        first_spawn: 120.0,
        respawn: Some(150.0),
    },
    PowerPadSpec {
        kind: PowerWeaponKind::RailSniper,
        first_spawn: 210.0,
        respawn: Some(180.0),
    },
    PowerPadSpec {
        kind: PowerWeaponKind::RocketLauncher,
        first_spawn: 300.0,
        respawn: None,
    },
];

pub fn spec(kind: PowerWeaponKind) -> &'static PowerPadSpec {
    &POWER_PADS[kind.pad_id() as usize]
}

pub fn tick_pad(state: PowerPadState, next_spawn_at: f32, match_time: f32) -> PowerPadTick {
    if matches!(state, PowerPadState::Available | PowerPadState::Exhausted) {
        return PowerPadTick {
            state,
            time_remaining: 0.0,
            transition: PowerPadTransition::None,
        };
    }

    let remaining = (next_spawn_at - match_time).max(0.0);
    if remaining <= 0.0 {
        PowerPadTick {
            state: PowerPadState::Available,
            time_remaining: 0.0,
            transition: PowerPadTransition::Available,
        }
    } else if remaining <= ANNOUNCEMENT_LEAD {
        let transition = if state == PowerPadState::Announced {
            PowerPadTransition::None
        } else {
            PowerPadTransition::Announced
        };
        PowerPadTick {
            state: PowerPadState::Announced,
            time_remaining: remaining,
            transition,
        }
    } else {
        PowerPadTick {
            state,
            time_remaining: remaining,
            transition: PowerPadTransition::None,
        }
    }
}
