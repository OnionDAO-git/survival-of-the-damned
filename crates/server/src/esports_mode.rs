//! Server-only runtime state for Crownfall Circuit esports matches.

use std::collections::BTreeMap;

use bevy::prelude::*;
use sotd_shared::{
    esports::{BEACON_CONTROL_TARGET, FinalArena, RELAY_COUNT, SQUAD_COUNT},
    protocol::{RelayCoreState, ZoneInfo},
    zone::ZoneState,
};

pub enum ZoneModel {
    Standard(ZoneState),
    // The competitive ruleset uses the same seeded state machine as standard mode, with the
    // longer phase table and a curated final-center bias supplied at construction.
    Esports(ZoneState),
}

impl ZoneModel {
    pub fn tick(&mut self, dt: f32) {
        match self {
            Self::Standard(z) => z.tick(dt),
            Self::Esports(z) => z.tick(dt),
        }
    }

    pub fn info(&self) -> ZoneInfo {
        match self {
            Self::Standard(z) => z.info(),
            Self::Esports(z) => z.info(),
        }
    }

    pub fn phase(&self) -> u8 {
        match self {
            Self::Standard(z) => z.phase,
            Self::Esports(z) => z.phase,
        }
    }

    pub fn dps(&self) -> f32 {
        match self {
            Self::Standard(z) => z.dps,
            Self::Esports(z) => z.dps,
        }
    }

    pub fn center(&self) -> Vec2 {
        match self {
            Self::Standard(z) => z.center,
            Self::Esports(z) => z.center,
        }
    }

    pub fn radius(&self) -> f32 {
        match self {
            Self::Standard(z) => z.radius,
            Self::Esports(z) => z.radius,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ChannelKind {
    Extract(RelayCoreState),
    Handoff { donor: Entity, donor_damage_at: f32 },
    Deposit,
    Revive,
    Heal,
}

#[derive(Clone, Copy, Debug)]
pub struct RelayChannel {
    pub player: Entity,
    pub squad: u8,
    pub relay: u8,
    pub kind: ChannelKind,
    pub progress: f32,
    pub total: f32,
    pub last_damage_at: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct DamageRecord {
    pub attacker_client_id: u64,
    pub attacker_squad: u8,
    pub amount: f32,
    pub at: f32,
}

#[derive(Resource, Default)]
pub struct DamageLedger {
    // A B-tree keeps every gameplay iteration/order deterministic. Most access is by victim,
    // but match cleanup and full-health expiry do occasionally scan the ledger.
    pub by_victim: BTreeMap<Entity, Vec<DamageRecord>>,
}

impl DamageLedger {
    pub fn record(&mut self, victim: Entity, record: DamageRecord, window: f32) {
        let entries = self.by_victim.entry(victim).or_default();
        entries.retain(|r| record.at - r.at <= window);
        entries.push(record);
    }

    pub fn recent(&self, victim: Entity, now: f32, window: f32) -> Vec<DamageRecord> {
        self.by_victim
            .get(&victim)
            .into_iter()
            .flatten()
            .filter(|r| now - r.at <= window)
            .copied()
            .collect()
    }

    pub fn latest_attacker(&self, victim: Entity, now: f32, window: f32) -> Option<DamageRecord> {
        self.by_victim
            .get(&victim)?
            .iter()
            .filter(|r| now - r.at <= window)
            .max_by(|a, b| a.at.total_cmp(&b.at))
            .copied()
    }
}

#[derive(Resource)]
pub struct EsportsRuntime {
    pub match_time: f32,
    pub final_arena: Option<FinalArena>,
    /// Generated-map position of the selected final arena. This can differ slightly from the
    /// canonical anchor because landmarks receive seeded map-generation jitter.
    pub final_center: Vec2,
    pub participating: [bool; SQUAD_COUNT],
    pub alive: [u8; SQUAD_COUNT],
    pub placements: [u8; SQUAD_COUNT],
    pub placement_awarded: [bool; SQUAD_COUNT],
    pub beacon_progress: [f32; SQUAD_COUNT],
    pub beacon_claimed: Option<u8>,
    pub beacon_announced: bool,
    pub relays_unlocked: bool,
    /// Private carrier samples for precise disconnect drops; never replicated.
    pub last_carried_pos: [Option<Vec3>; RELAY_COUNT],
    pub next_carrier_ping: [f32; RELAY_COUNT],
    pub dropped_at: [Option<f32>; RELAY_COUNT],
    pub outside_since: [Option<f32>; RELAY_COUNT],
    pub channels: Vec<RelayChannel>,
}

impl Default for EsportsRuntime {
    fn default() -> Self {
        Self {
            match_time: 0.0,
            final_arena: None,
            final_center: Vec2::ZERO,
            participating: [false; SQUAD_COUNT],
            alive: [0; SQUAD_COUNT],
            placements: [0; SQUAD_COUNT],
            placement_awarded: [false; SQUAD_COUNT],
            beacon_progress: [0.0; SQUAD_COUNT],
            beacon_claimed: None,
            beacon_announced: false,
            relays_unlocked: false,
            last_carried_pos: [None; RELAY_COUNT],
            next_carrier_ping: [0.0; RELAY_COUNT],
            dropped_at: [None; RELAY_COUNT],
            outside_since: [None; RELAY_COUNT],
            channels: Vec::new(),
        }
    }
}

impl EsportsRuntime {
    pub fn reset_for_match(&mut self, final_arena: FinalArena, final_center: Vec2) {
        *self = Self::default();
        self.final_arena = Some(final_arena);
        self.final_center = final_center;
    }

    pub fn clear_after_match(&mut self) {
        *self = Self::default();
    }

    pub fn beacon_progress(&self, squad: u8) -> f32 {
        self.beacon_progress.get(squad as usize).copied().unwrap_or(0.0).min(BEACON_CONTROL_TARGET)
    }
}

/// Server-only marker attached while a player carries a relay core. It makes movement penalties
/// and death/disconnect cleanup cheap and avoids scanning replicated objective entities for input.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct CarryingCore(pub u8);
