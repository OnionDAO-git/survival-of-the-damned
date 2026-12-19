use std::collections::BTreeMap;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::consts::RIVER_OUTER;
use crate::map::det_sin_cos;
use crate::protocol::ZoneInfo;
use crate::rng::SplitMix64;
use crate::zone::{ZONE_START_RADIUS, ZonePhaseDef};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GameMode {
    #[default]
    Standard,
    Esports,
}

impl GameMode {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Standard => "Standard",
            Self::Esports => "Esports",
        }
    }

    pub const fn is_esports(self) -> bool {
        matches!(self, Self::Esports)
    }
}

/// Canonical final-circle arena. Centers are the unjittered landmark anchors used by map generation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FinalArena {
    Loop,
    Forest,
    Snow,
    Desert,
    Wasteland,
}

impl FinalArena {
    pub const ALL: [Self; 5] = [Self::Loop, Self::Forest, Self::Snow, Self::Desert, Self::Wasteland];

    pub const fn center(self) -> Vec2 {
        match self {
            Self::Loop => Vec2::ZERO,
            Self::Forest => Vec2::new(-180.0, 40.0),
            Self::Snow => Vec2::new(40.0, -200.0),
            Self::Desert => Vec2::new(-45.0, 205.0),
            Self::Wasteland => Vec2::new(200.0, -50.0),
        }
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Loop => "Crown Spire",
            Self::Forest => "Sunken Doric Temple",
            Self::Snow => "Arctic Radome Array",
            Self::Desert => "Great Pyramid",
            Self::Wasteland => "Sector-4 Fallout Bunker",
        }
    }

    pub const fn short_name(self) -> &'static str {
        match self {
            Self::Loop => "Loop",
            Self::Forest => "Forest",
            Self::Snow => "Snow",
            Self::Desert => "Desert",
            Self::Wasteland => "Wasteland",
        }
    }

    pub const fn index(self) -> usize {
        match self {
            Self::Loop => 0,
            Self::Forest => 1,
            Self::Snow => 2,
            Self::Desert => 3,
            Self::Wasteland => 4,
        }
    }

    pub const fn from_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(Self::Loop),
            1 => Some(Self::Forest),
            2 => Some(Self::Snow),
            3 => Some(Self::Desert),
            4 => Some(Self::Wasteland),
            _ => None,
        }
    }

    /// Deterministically selects an arena from a seed. This is selection only; zone movement itself is seedless.
    pub fn from_seed(seed: u64) -> Self {
        let mut rng = SplitMix64::new(seed);
        Self::ALL[(rng.next_u64() % Self::ALL.len() as u64) as usize]
    }
}

/// Compatibility/helper wrapper used by server match setup.
pub fn final_arena_for_seed(seed: u64) -> FinalArena {
    FinalArena::from_seed(seed)
}

impl std::fmt::Display for FinalArena {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.display_name())
    }
}

pub const ESPORTS_SQUADS: usize = 16;
pub const ESPORTS_SQUAD_SIZE: usize = 3;
pub const ESPORTS_PLAYERS: usize = ESPORTS_SQUADS * ESPORTS_SQUAD_SIZE;
pub const SQUAD_COUNT: usize = ESPORTS_SQUADS;
pub const SQUAD_SIZE: usize = ESPORTS_SQUAD_SIZE;
pub const MAX_ESPORTS_PLAYERS: usize = ESPORTS_PLAYERS;

pub const RELAY_COUNT: usize = 4;
pub const RELAY_UNLOCK_AT: f32 = 120.0;
pub const RELAY_EXTRACT_CHANNEL: f32 = 5.0;
pub const RELAY_DEPOSIT_CHANNEL: f32 = 4.0;
pub const RELAY_HANDOFF_CHANNEL: f32 = 2.0;
pub const RELAY_CARRIER_SLOW: f32 = 0.10;
pub const RELAY_CARRIER_PING_INTERVAL: f32 = 5.0;
pub const RELAY_RESET_AFTER: f32 = 45.0;

pub const BEACON_PHASE: u8 = 4;
pub const BEACON_CONTROL_TARGET: f32 = 20.0;
pub const DAMAGE_CREDIT_WINDOW: f32 = 12.0;
pub const DAMAGE_CREDIT_ZONE_GRACE: f32 = 5.0;
/// Trio gates are evenly spaced just outside the river's outer bank (96 m with the current map).
pub const SQUAD_GATE_RADIUS: f32 = RIVER_OUTER + 14.0;
/// Tangential spacing in meters between members of a trio at their gate.
pub const SQUAD_MEMBER_SPACING: f32 = 3.0;

/// Position for squad `index` and trio `member`. Index 0 is +X and indexes proceed toward +Y;
/// member 1 is centered on the gate, with members 0 and 2 spaced tangentially around it.
pub fn gate_position(index: usize, member: usize) -> Vec2 {
    match checked_gate_position(index, member) {
        Some(p) => p,
        None => panic!("squad gate index/member out of range"),
    }
}

pub fn checked_gate_position(index: usize, member: usize) -> Option<Vec2> {
    if index >= ESPORTS_SQUADS || member >= ESPORTS_SQUAD_SIZE {
        return None;
    }
    let squad_angle = index as f32 * (std::f32::consts::TAU / ESPORTS_SQUADS as f32);
    let center_member = (ESPORTS_SQUAD_SIZE - 1) as f32 * 0.5;
    let member_angle = (member as f32 - center_member) * SQUAD_MEMBER_SPACING / SQUAD_GATE_RADIUS;
    let (sin, cos) = det_sin_cos(squad_angle + member_angle);
    Some(Vec2::new(cos, sin) * SQUAD_GATE_RADIUS)
}

/// Center position of a squad gate. Out-of-range squad ids wrap so join/index bookkeeping stays total.
pub fn tribute_gate_pos(squad: u8) -> Vec2 {
    gate_position(squad as usize % ESPORTS_SQUADS, 1)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SquadAssignment {
    pub squad: u8,
    pub member: u8,
}

impl SquadAssignment {
    pub fn gate_position(self) -> Vec2 {
        gate_position(self.squad as usize, self.member as usize)
    }

    pub const fn player_index(self) -> usize {
        self.squad as usize * ESPORTS_SQUAD_SIZE + self.member as usize
    }
}

/// Maps a canonical player slot (0..48) to its consecutive trio assignment.
pub fn squad_assignment(player_index: usize) -> SquadAssignment {
    match checked_squad_assignment(player_index) {
        Some(a) => a,
        None => panic!("esports player index out of range"),
    }
}

pub const fn checked_squad_assignment(player_index: usize) -> Option<SquadAssignment> {
    if player_index >= ESPORTS_PLAYERS {
        return None;
    }
    Some(SquadAssignment {
        squad: (player_index / ESPORTS_SQUAD_SIZE) as u8,
        member: (player_index % ESPORTS_SQUAD_SIZE) as u8,
    })
}

/// Squad for any join ordinal; ordinals beyond the fixed 48-player match wrap deterministically.
pub const fn squad_for_join_index(index: usize) -> u8 {
    ((index / ESPORTS_SQUAD_SIZE) % ESPORTS_SQUADS) as u8
}

pub const fn squad_player_index(squad: usize, member: usize) -> usize {
    assert!(squad < ESPORTS_SQUADS && member < ESPORTS_SQUAD_SIZE, "squad/member out of range");
    squad * ESPORTS_SQUAD_SIZE + member
}

pub const PLACEMENT_POINTS: [f32; 8] = [12.0, 9.0, 7.0, 5.0, 4.0, 3.0, 2.0, 1.0];

/// Points for a 1-based squad placement; placements outside the table score zero.
pub const fn placement_points(placement: u8) -> f32 {
    if placement == 0 || placement as usize > PLACEMENT_POINTS.len() {
        0.0
    } else {
        PLACEMENT_POINTS[placement as usize - 1]
    }
}

pub const ELIMINATOR_CREDIT_SHARE: f32 = 0.30;
pub const DAMAGE_CREDIT_SHARE: f32 = 0.70;
pub const SECURED_ELIMINATION_SHARE: f32 = ELIMINATOR_CREDIT_SHARE;
pub const DAMAGE_ELIMINATION_SHARE: f32 = DAMAGE_CREDIT_SHARE;

/// Elimination credit for one aggregate attacker. `damage_share` is that attacker's fraction of
/// credited damage and `secured` means it landed the final blow.
pub fn elimination_credit(damage_share: f32, secured: bool) -> f32 {
    let damage_share = if damage_share.is_finite() { damage_share.clamp(0.0, 1.0) } else { 0.0 };
    let credit = damage_share * DAMAGE_CREDIT_SHARE;
    if secured { credit + ELIMINATOR_CREDIT_SHARE } else { credit }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PointCredit {
    pub client_id: u64,
    pub points: f32,
}

fn aggregate_damage(damage: &[(u64, f32)]) -> BTreeMap<u64, f64> {
    let mut entries: BTreeMap<u64, Vec<f64>> = BTreeMap::new();
    for &(client_id, amount) in damage {
        if amount.is_finite() && amount > 0.0 {
            entries.entry(client_id).or_default().push(amount as f64);
        }
    }
    entries
        .into_iter()
        .map(|(client_id, mut amounts)| {
            // Sort before summing so duplicate-damage aggregation is bitwise independent of input order.
            amounts.sort_by(f64::total_cmp);
            (client_id, amounts.into_iter().sum())
        })
        .collect()
}

fn credit_map(totals: BTreeMap<u64, f64>, scale: f64) -> Vec<PointCredit> {
    let total: f64 = totals.values().sum();
    if !total.is_finite() || total <= 0.0 {
        return Vec::new();
    }
    totals
        .into_iter()
        .filter_map(|(client_id, amount)| {
            let points = (scale * amount / total) as f32;
            (points != 0.0).then_some(PointCredit { client_id, points })
        })
        .collect()
}

/// Normalized credit for positive damage entries. Duplicate client ids are aggregated and output
/// is ordered by client id, making the result independent of input order.
pub fn damage_credit_shares(damage: &[(u64, f32)]) -> Vec<PointCredit> {
    credit_map(aggregate_damage(damage), 1.0)
}

/// Splits an elimination award into a flat eliminator share plus a damage-proportional share.
/// `damage` should contain all creditable damage, including the eliminator's own damage. If it is
/// empty or invalid, the damage share falls back to the eliminator so the award remains conserved.
pub fn elimination_credits(eliminator: u64, damage: &[(u64, f32)], elimination_points: f32) -> Vec<PointCredit> {
    if !elimination_points.is_finite() || elimination_points <= 0.0 {
        return Vec::new();
    }
    let points = elimination_points as f64;
    let mut awards = BTreeMap::<u64, f64>::new();
    *awards.entry(eliminator).or_insert(0.0) += points * ELIMINATOR_CREDIT_SHARE as f64;

    let totals = aggregate_damage(damage);
    let total_damage: f64 = totals.values().sum();
    if total_damage.is_finite() && total_damage > 0.0 {
        for (client_id, amount) in totals {
            *awards.entry(client_id).or_insert(0.0) += points * DAMAGE_CREDIT_SHARE as f64 * amount / total_damage;
        }
    } else {
        *awards.entry(eliminator).or_insert(0.0) += points * DAMAGE_CREDIT_SHARE as f64;
    }
    awards
        .into_iter()
        .filter_map(|(client_id, points)| {
            let points = points as f32;
            (points != 0.0).then_some(PointCredit { client_id, points })
        })
        .collect()
}

pub const OBJECTIVE_EXTRACT_POINTS: f32 = 1.0;
pub const OBJECTIVE_DEPOSIT_POINTS: f32 = 3.0;
pub const OBJECTIVE_STEAL_BONUS_POINTS: f32 = 1.0;
pub const OBJECTIVE_BEACON_POINTS: f32 = 2.0;
pub const CROWN_POINT_THRESHOLD: f32 = 60.0;

pub const fn relay_extract_points() -> f32 {
    OBJECTIVE_EXTRACT_POINTS
}

pub const fn relay_deposit_points() -> f32 {
    OBJECTIVE_DEPOSIT_POINTS
}

pub const fn relay_steal_bonus() -> f32 {
    OBJECTIVE_STEAL_BONUS_POINTS
}

pub const fn beacon_points() -> f32 {
    OBJECTIVE_BEACON_POINTS
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ObjectiveEvent {
    Extract,
    Deposit { stolen: bool },
    Beacon,
}

pub const fn objective_event_points(event: ObjectiveEvent) -> f32 {
    match event {
        ObjectiveEvent::Extract => OBJECTIVE_EXTRACT_POINTS,
        ObjectiveEvent::Deposit { stolen: false } => OBJECTIVE_DEPOSIT_POINTS,
        ObjectiveEvent::Deposit { stolen: true } => OBJECTIVE_DEPOSIT_POINTS + OBJECTIVE_STEAL_BONUS_POINTS,
        ObjectiveEvent::Beacon => OBJECTIVE_BEACON_POINTS,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObjectiveTally {
    pub extracts: u16,
    pub deposits: u16,
    pub steal_bonuses: u16,
    pub beacons: u16,
}

impl ObjectiveTally {
    pub fn points(self) -> f32 {
        self.extracts as f32 * OBJECTIVE_EXTRACT_POINTS
            + self.deposits as f32 * OBJECTIVE_DEPOSIT_POINTS
            + self.steal_bonuses as f32 * OBJECTIVE_STEAL_BONUS_POINTS
            + self.beacons as f32 * OBJECTIVE_BEACON_POINTS
    }

    pub fn record(&mut self, event: ObjectiveEvent) {
        match event {
            ObjectiveEvent::Extract => self.extracts = self.extracts.saturating_add(1),
            ObjectiveEvent::Deposit { stolen } => {
                self.deposits = self.deposits.saturating_add(1);
                if stolen {
                    self.steal_bonuses = self.steal_bonuses.saturating_add(1);
                }
            }
            ObjectiveEvent::Beacon => self.beacons = self.beacons.saturating_add(1),
        }
    }
}

/// Lifecycle of one relay core. `Vault` is seated at its home relay; extraction transitions are
/// represented by `Carried`/`Dropped`, while `Deposited` is terminal for a scoring cycle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RelayCoreStatus {
    #[default]
    Vault,
    Carried { carrier: u64, squad: u8 },
    Dropped { squad: u8 },
    Deposited { squad: u8 },
}

/// Replication-friendly relay core snapshot: small copyable fields, serde support and no server-only state.
/// Named distinctly from the wire-protocol `RelayCore` component/`RelayCoreState` enum.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RelayCoreSnapshot {
    pub core_id: u8,
    pub home_arena: FinalArena,
    pub pos: Vec2,
    pub status: RelayCoreStatus,
    /// Squad that first extracted the core from its home relay, used to detect stolen deposits.
    pub extractor_squad: Option<u8>,
}

impl RelayCoreSnapshot {
    pub const fn new(core_id: u8, home_arena: FinalArena, pos: Vec2) -> Self {
        Self { core_id, home_arena, pos, status: RelayCoreStatus::Vault, extractor_squad: None }
    }

    pub const fn steal_bonus_for(&self, depositing_squad: u8) -> f32 {
        match self.extractor_squad {
            Some(squad) if squad != depositing_squad => OBJECTIVE_STEAL_BONUS_POINTS,
            _ => 0.0,
        }
    }

    pub const fn deposit_points_for(&self, depositing_squad: u8) -> f32 {
        OBJECTIVE_DEPOSIT_POINTS + self.steal_bonus_for(depositing_squad)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SquadScore {
    pub squad: u8,
    pub placement_points: f32,
    pub elimination_points: f32,
    pub objectives: ObjectiveTally,
}

impl SquadScore {
    pub fn objective_points(self) -> f32 {
        self.objectives.points()
    }

    pub fn total_points(self) -> f32 {
        self.placement_points + self.elimination_points + self.objective_points()
    }

    pub fn crown_eligible(self) -> bool {
        crown_eligible(self.total_points())
    }
}

/// Total match points from a 1-based placement, elimination credit and objective tally.
pub fn match_points(placement: u8, elimination_points: f32, objectives: ObjectiveTally) -> f32 {
    placement_points(placement) + elimination_points + objectives.points()
}

pub fn crown_eligible(points: f32) -> bool {
    points >= CROWN_POINT_THRESHOLD
}

/// Rounds series points to tenths, avoiding binary float drift on public scoreboards.
pub fn round_score(v: f32) -> f32 {
    if v.is_finite() { (v * 10.0).round() / 10.0 } else { 0.0 }
}

/// Adds score exactly; use [`round_score`] at presentation/series boundaries rather than rounding
/// every incremental award, which would make split elimination credit stop conserving its award.
pub fn add_score(total: f32, delta: f32) -> f32 {
    let total = if total.is_finite() { total } else { 0.0 };
    let delta = if delta.is_finite() { delta } else { 0.0 };
    total + delta
}

pub const ESPORTS_ZONE_START_RADIUS: f32 = ZONE_START_RADIUS;

pub const ESPORTS_ZONE_PHASES: [ZonePhaseDef; 5] = [
    ZonePhaseDef { wait: 120.0, shrink: 75.0, end_radius: 250.0, dps: 1.25 },
    ZonePhaseDef { wait: 100.0, shrink: 65.0, end_radius: 150.0, dps: 2.5 },
    ZonePhaseDef { wait: 90.0, shrink: 60.0, end_radius: 80.0, dps: 5.0 },
    ZonePhaseDef { wait: 75.0, shrink: 50.0, end_radius: 35.0, dps: 7.5 },
    ZonePhaseDef { wait: 60.0, shrink: 45.0, end_radius: 0.0, dps: 10.0 },
];

/// Center of the circle whose end radius is `end_radius`, moving linearly from the origin toward
/// `final_center` as radius decreases. For centers inside the starting circle, successive end
/// circles remain nested.
pub fn zone_center_toward(final_center: Vec2, end_radius: f32) -> Vec2 {
    let progress = ((ESPORTS_ZONE_START_RADIUS - end_radius) / ESPORTS_ZONE_START_RADIUS).clamp(0.0, 1.0);
    final_center * progress
}

/// Canonical center path for an arena. Servers that use jittered generated landmark positions can
/// instead pass those positions to [`EsportsZoneState::with_center`].
pub fn zone_center_for_radius(final_arena: FinalArena, end_radius: f32) -> Vec2 {
    zone_center_toward(final_arena.center(), end_radius)
}

/// Authoritative esports zone state. It mirrors `zone::ZoneState` staging and replication semantics,
/// but replaces random centers with a deterministic path toward `final_arena`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EsportsZoneState {
    pub center: Vec2,
    pub radius: f32,
    pub next_center: Vec2,
    pub next_radius: f32,
    pub phase: u8,
    pub timer: f32,
    pub shrinking: bool,
    pub dps: f32,
    pub final_arena: FinalArena,
    /// Deterministic collapse target. Canonical by default, but may be a generated landmark position.
    pub final_center: Vec2,
}

impl EsportsZoneState {
    pub fn new(final_arena: FinalArena) -> Self {
        Self::with_center(final_arena, final_arena.center())
    }

    pub fn with_center(final_arena: FinalArena, final_center: Vec2) -> Self {
        let phase = ESPORTS_ZONE_PHASES[0];
        Self {
            center: Vec2::ZERO,
            radius: ESPORTS_ZONE_START_RADIUS,
            next_center: zone_center_toward(final_center, phase.end_radius),
            next_radius: phase.end_radius,
            phase: 0,
            timer: phase.wait,
            shrinking: false,
            dps: phase.dps,
            final_arena,
            final_center,
        }
    }

    pub fn from_seed(seed: u64) -> Self {
        Self::new(FinalArena::from_seed(seed))
    }

    /// Advances the zone by `dt` seconds, with the same boundary and large-dt carry-over rules as `ZoneState`.
    pub fn tick(&mut self, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let mut dt = dt;
        while dt > 0.0 && !self.finished() {
            if !self.shrinking {
                if dt < self.timer {
                    self.timer -= dt;
                    return;
                }
                dt -= self.timer;
                self.shrinking = true;
                self.timer = ESPORTS_ZONE_PHASES[self.phase as usize].shrink;
            } else {
                if dt < self.timer {
                    let f = dt / self.timer;
                    self.center += (self.next_center - self.center) * f;
                    self.radius += (self.next_radius - self.radius) * f;
                    self.timer -= dt;
                    return;
                }
                dt -= self.timer;
                self.center = self.next_center;
                self.radius = self.next_radius;
                self.phase += 1;
                if self.finished() {
                    self.radius = 0.0;
                    self.next_radius = 0.0;
                    self.next_center = self.center;
                    self.shrinking = false;
                    self.timer = 0.0;
                    self.dps = ESPORTS_ZONE_PHASES[ESPORTS_ZONE_PHASES.len() - 1].dps;
                    return;
                }
                let ph = ESPORTS_ZONE_PHASES[self.phase as usize];
                self.dps = ph.dps;
                self.next_radius = ph.end_radius;
                self.next_center = zone_center_toward(self.final_center, ph.end_radius);
                self.shrinking = false;
                self.timer = ph.wait;
            }
        }
    }

    pub fn finished(&self) -> bool {
        self.phase as usize >= ESPORTS_ZONE_PHASES.len()
    }

    pub fn is_outside(&self, p: Vec2) -> bool {
        p.distance(self.center) > self.radius
    }

    pub fn info(&self) -> ZoneInfo {
        ZoneInfo {
            center: self.center,
            radius: self.radius,
            next_center: self.next_center,
            next_radius: self.next_radius,
            phase: self.phase,
            timer: self.timer,
            shrinking: self.shrinking,
            dps: self.dps,
        }
    }
}
