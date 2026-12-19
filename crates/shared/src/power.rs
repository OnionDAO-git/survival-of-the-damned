//! Competitive power pickups. Deadlines are absolute seconds on the published match clock.
use crate::weapons::WeaponKind;
use bevy::prelude::*;
use bevy_replicon::prelude::Replicated;
use serde::{Deserialize, Serialize};

pub const WARNING: f32 = 15.;
pub const DROP_LIFE: f32 = 20.;
pub const ROCKET_SPEED: f32 = 34.;
pub const PAD_WEAPONS: [WeaponKind; 6] = [
    WeaponKind::HeavyShotgun,
    WeaponKind::RailSniper,
    WeaponKind::RocketLauncher,
    WeaponKind::TacticalDmr,
    WeaponKind::CompoundBow,
    WeaponKind::IncendiaryHeavy,
];

impl WeaponKind {
    pub const fn pad_schedule(self) -> Option<(f32, Option<f32>)> {
        match self {
            Self::HeavyShotgun => Some((120., Some(150.))),
            Self::RailSniper => Some((210., Some(180.))),
            Self::RocketLauncher => Some((300., None)),
            Self::TacticalDmr => Some((60., Some(90.))),
            Self::CompoundBow => Some((120., Some(120.))),
            Self::IncendiaryHeavy => Some((270., Some(210.))),
            _ => None,
        }
    }
    pub const fn limited(self) -> bool {
        // Pad provenance is not ammunition policy: the Crown DMR reloads normally.
        matches!(self, Self::HeavyShotgun | Self::RailSniper | Self::RocketLauncher | Self::CompoundBow | Self::IncendiaryHeavy)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PadState {
    Waiting,
    Announced,
    Available,
    Cooldown,
    Spent,
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[require(Replicated)]
pub struct PowerPad {
    pub weapon: WeaponKind,
    pub pos: Vec3,
    pub state: PadState,
    pub due: f32,
}

impl PowerPad {
    pub fn new(weapon: WeaponKind, pos: Vec3) -> Self {
        Self {
            weapon,
            pos,
            state: PadState::Waiting,
            due: weapon.pad_schedule().unwrap().0,
        }
    }
    pub fn advance(&mut self, now: f32) {
        if matches!(
            self.state,
            PadState::Waiting | PadState::Cooldown | PadState::Announced
        ) {
            if now >= self.due {
                self.state = PadState::Available;
            } else if now >= self.due - WARNING {
                self.state = PadState::Announced;
            }
        }
    }
    pub fn taken(&mut self, now: f32) {
        if let Some(delay) = self.weapon.pad_schedule().unwrap().1 {
            self.state = PadState::Cooldown;
            self.due = now + delay;
        } else {
            self.state = PadState::Spent;
        }
    }
}

/// Dedicated event: a pad may become available and get collected in one replication frame.
#[derive(Event, Clone, Copy, Debug, Serialize, Deserialize)]
pub struct PadNotice {
    pub weapon: WeaponKind,
    pub available: bool,
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[require(Replicated)]
pub struct RocketPos(pub Vec3);

pub fn pellet_direction(aim: Vec3, pellet: u8) -> Vec3 {
    let right = aim
        .cross(if aim.y.abs() < 0.99 { Vec3::Y } else { Vec3::X })
        .normalize_or_zero();
    let up = right.cross(aim);
    let (x, y) = [
        (0., 0.),
        (0., 0.5),
        (0., -0.5),
        (0.5, 0.),
        (-0.5, 0.),
        (0.7, 0.7),
        (-0.7, 0.7),
        (0.7, -0.7),
        (-0.7, -0.7),
    ][pellet as usize];
    (aim + WeaponKind::HeavyShotgun.stats().spread * (right * x + up * y)).normalize_or_zero()
}
pub fn pellet_damage(distance: f32) -> f32 {
    9. * (1. - 0.75 * ((distance - 12.) / 18.).clamp(0., 1.))
}
pub fn splash(distance: f32) -> f32 {
    70. * (1. - (distance / 5.).clamp(0., 1.))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deadlines_and_exhaustion() {
        for (i, weapon) in PAD_WEAPONS.into_iter().enumerate() {
            assert!(!WeaponKind::ALL.contains(&weapon));
            assert_eq!(weapon.limited(), weapon != WeaponKind::TacticalDmr);
            let mut pad = PowerPad::new(weapon, Vec3::ZERO);
            let first = [120., 210., 300., 60., 120., 270.][i];
            pad.advance(first - 16.);
            assert_eq!(pad.state, PadState::Waiting);
            pad.advance(first - 15.);
            assert_eq!(pad.state, PadState::Announced);
            pad.advance(first);
            assert_eq!(pad.state, PadState::Available);
            pad.taken(first + 10.);
            if i == 2 {
                pad.advance(1000.);
                assert_eq!(pad.state, PadState::Spent);
            } else {
                assert_eq!(pad.state, PadState::Cooldown);
                let next = first + 10. + [150., 180., 0., 90., 120., 210.][i];
                pad.advance(next - 15.);
                assert_eq!(pad.state, PadState::Announced);
                pad.advance(next);
                assert_eq!(pad.state, PadState::Available);
            }
        }
    }
    #[test]
    fn ballistic_limits() {
        let pellets = WeaponKind::HeavyShotgun.stats().pellets;
        assert_eq!(pellets as f32 * pellet_damage(12.), 81.);
        assert_eq!(pellet_damage(30.), 2.25);
        for i in 0..pellets {
            let dir = pellet_direction(Vec3::Y, i);
            assert!(dir.is_normalized() && (0..i).all(|j| pellet_direction(Vec3::Y, j) != dir));
        }
        assert_eq!(WeaponKind::RailSniper.stats().mag, 3);
        assert_eq!(WeaponKind::RailSniper.stats().damage * 1.6, 176.);
        assert_eq!(WeaponKind::RocketLauncher.stats().mag, 4);
        assert_eq!((splash(0.), splash(2.5), splash(5.)), (70., 35., 0.));
    }
}
