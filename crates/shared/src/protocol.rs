//! Network protocol: replicated components and client/server events, registered by
//! [`ProtocolPlugin`]. Add after `RepliconPlugins` on server, client and bots.
//!
//! Sending: client `commands.client_trigger(Fire { .. })`; server
//! `commands.server_trigger(ToClients { targets: SendTargets::All, message: ShotFired { .. } })`.
//! Receiving: server observers `On<FromClient<E>>`; client observers `On<E>`.

use bevy::prelude::*;
use bevy_replicon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::movement::PlayerInput;
use crate::weapons::WeaponKind;

pub const PROTOCOL_ID: u64 = 0x507D_0003;
pub const DEFAULT_PORT: u16 = 5001;

// ---------- Replicated components ----------

/// One per connected client. `client_id` is the renet2 netcode client id the client chose,
/// so a client finds its own entity by comparing it.
#[derive(Component, Clone, Debug, Serialize, Deserialize)]
#[require(Replicated)]
pub struct Player {
    pub client_id: u64,
    pub name: String,
    /// Self-declared bot status, for display only.
    pub is_bot: bool,
}

#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct NetTransform {
    pub pos: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub vel_y: f32,
    pub grounded: bool,
    /// Last `PlayerInput::seq` the server applied for this player (client reconciliation).
    pub ack_seq: u32,
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Deref, DerefMut)]
pub struct Health(pub f32);

#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlayerState {
    #[default]
    Lobby,
    Dropping,
    Alive,
    Dead,
    Spectating,
}

#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Loadout {
    pub slots: [Option<WeaponKind>; 2],
    pub mags: [u16; 2],
    /// Active slot index (0 or 1).
    pub active: u8,
    pub reserve: u16,
    pub medkits: u8,
    pub reloading: bool,
}

impl Loadout {
    pub fn active_weapon(&self) -> Option<WeaponKind> {
        self.slots[self.active as usize & 1]
    }
}

#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, Deref, DerefMut)]
pub struct Kills(pub u16);

/// Competitive-ruleset shield pool. Absent in standard modes.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, Deref, DerefMut)]
pub struct Shield(pub f32);

/// Zero-based trio assignment, 0..15 in a full Crownfall lobby. Absent in standard modes.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Deref, DerefMut)]
pub struct Squad(pub u8);

/// Per-player competitive scoring line. Squads are aggregated in `EsportsInfo`.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PlayerScore {
    pub elimination_credit: f32,
    pub objective_points: f32,
    pub damage_dealt: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum LootKind {
    /// Weapon with the given rounds in its magazine.
    Weapon(WeaponKind, u16),
    Ammo(u16),
    Medkit,
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[require(Replicated)]
pub struct LootItem {
    pub kind: LootKind,
    pub pos: Vec3,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum MatchPhase {
    Lobby { countdown: Option<f32>, min_players: u8 },
    Drafting { remaining: f32 },
    InProgress,
    Ended { winner: Option<String>, restart_in: f32 },
}

/// Singleton entity.
#[derive(Component, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[require(Replicated)]
pub struct MatchInfo {
    pub phase: MatchPhase,
    /// Players in Dropping or Alive state.
    pub alive: u8,
    /// Players that started the current match.
    pub total: u8,
    /// Map seed: clients call `WorldMap::generate(seed)`.
    pub seed: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RelayCoreState {
    #[default]
    Vault,
    Carried,
    Dropped,
    Deposited,
}

/// One stealable competitive objective. `home_pos` is the biome vault; `pos` is the current
/// ground position when not carried. Channel fields let clients show extraction/deposit progress.
#[derive(Component, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[require(Replicated)]
pub struct RelayCore {
    pub id: u8,
    pub state: RelayCoreState,
    pub home_pos: Vec3,
    pub pos: Vec3,
    pub carrier_client_id: Option<u64>,
    pub extractor_squad: Option<u8>,
    pub channel: f32,
    pub channel_total: f32,
    pub channel_squad: Option<u8>,
}

/// Deposit location near Crown Spire. Four ports make end-game rotations less binary.
#[derive(Component, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[require(Replicated)]
pub struct RelayPort {
    pub id: u8,
    pub pos: Vec3,
}

/// Singleton competitive scoreboard/status. The entity exists only in esports matches, so every
/// competitive UI element can use its presence as the standard-mode invariant.
#[derive(Component, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[require(Replicated)]
pub struct EsportsInfo {
    pub final_arena: u8,
    pub final_arena_name: String,
    pub final_center: Vec2,
    pub match_time: f32,
    pub relays_unlocked: bool,
    pub beacon_active: bool,
    pub beacon_pos: Vec3,
    pub beacon_progress: f32,
    pub beacon_progress_squad: Option<u8>,
    pub beacon_claimed_by: Option<u8>,
    /// 16 entries, zero-filled for incomplete lobbies. Values are rounded to tenths.
    pub squad_scores: Vec<f32>,
    /// 16 entries: players alive or dropping in each squad.
    pub squad_alive: Vec<u8>,
    /// 16 entries: final squad placements once eliminated, zero while alive.
    pub squad_placements: Vec<u8>,
}

/// Public, server-authoritative Tribute Gate draft. `picks` and `captains` are indexed by squad.
#[derive(Component, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[require(Replicated)]
pub struct DraftInfo {
    pub overall_remaining: f32,
    pub pick_remaining: f32,
    pub current_squad: Option<u8>,
    pub pick_order: Vec<u8>,
    pub picks: Vec<Option<u8>>,
    pub captains: Vec<Option<u64>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeriesSquadLine {
    pub squad: u8,
    pub placement: u8,
    pub match_score: f32,
    pub elimination_credit: f32,
    pub objective_points: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeriesStanding {
    pub squad: u8,
    pub total_points: f32,
    pub match_wins: u16,
    pub best_match_score: f32,
    pub elimination_credit: f32,
    pub objective_points: f32,
    pub crown_eligible: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeriesMatchResult {
    pub match_number: u16,
    pub winner: Option<u8>,
    pub squads: Vec<SeriesSquadLine>,
}

/// Current cumulative standings and completed-match history for the active or most recent series.
#[derive(Component, Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[require(Replicated)]
pub struct SeriesStandings {
    pub current_match: u16,
    pub match_length: u16,
    pub intermission: bool,
    pub completed: bool,
    pub champion: Option<u8>,
    pub standings: Vec<SeriesStanding>,
    pub history: Vec<SeriesMatchResult>,
}

/// Singleton entity. Mirrors `zone::ZoneState`.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[require(Replicated)]
pub struct ZoneInfo {
    pub center: Vec2,
    pub radius: f32,
    pub next_center: Vec2,
    pub next_radius: f32,
    pub phase: u8,
    pub timer: f32,
    pub shrinking: bool,
    pub dps: f32,
}

// ---------- Client -> server events ----------

/// Atomic lobby registration: display name, self-declared bot flag, and spectator intent.
#[derive(Event, Clone, Debug, Serialize, Deserialize)]
pub struct JoinLobby {
    pub name: String,
    pub is_bot: bool,
    pub watch_only: bool,
}

#[derive(Event, Clone, Copy, Debug, Serialize, Deserialize)]
pub struct DraftPickRequest {
    pub gate: u8,
}

/// Camera ray. Server resolves the aim point and fires from the muzzle toward it.
#[derive(Event, Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Fire {
    pub origin: Vec3,
    pub dir: Vec3,
}

#[derive(Event, Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Reload;

#[derive(Event, Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Pickup;

#[derive(Event, Clone, Copy, Debug, Serialize, Deserialize)]
pub struct SwitchWeapon(pub u8);

#[derive(Event, Clone, Copy, Debug, Serialize, Deserialize)]
pub struct UseMedkit;

// ---------- Server -> client events ----------

#[derive(Event, Clone, Copy, Debug, Serialize, Deserialize)]
pub struct ShotFired {
    pub shooter_client_id: u64,
    pub weapon: WeaponKind,
    pub from: Vec3,
    pub to: Vec3,
    pub hit: bool,
}

#[derive(Event, Clone, Copy, Debug, Serialize, Deserialize)]
pub struct HitMarker {
    pub headshot: bool,
    pub killed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum KillCause {
    Weapon(WeaponKind),
    Zone,
    Left,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EsportsEventKind {
    FinalArena,
    RelaysUnlocked,
    RelayExtracted,
    RelayDropped,
    RelayDeposited,
    RelayStolen,
    BeaconActive,
    BeaconClaimed,
    ChampionCrown,
}

#[derive(Event, Clone, Debug, Serialize, Deserialize)]
pub struct KillFeed {
    pub killer: Option<String>,
    pub victim: String,
    pub cause: KillCause,
}

#[derive(Event, Clone, Copy, Debug, Serialize, Deserialize)]
pub struct MatchResult {
    pub placement: u8,
    pub kills: u16,
    pub total: u8,
}

#[derive(Event, Clone, Copy, Debug, Serialize, Deserialize)]
pub struct EsportsEvent {
    pub kind: EsportsEventKind,
    pub squad: Option<u8>,
    pub relay: Option<u8>,
}

#[derive(Event, Clone, Copy, Debug, Serialize, Deserialize)]
pub struct EsportsMatchResult {
    pub squad: u8,
    pub placement: u8,
    pub match_score: f32,
    pub elimination_credit: f32,
    pub objective_points: f32,
}

#[derive(Event, Clone, Copy, Debug, Serialize, Deserialize)]
pub struct DraftPickEvent {
    pub squad: u8,
    pub gate: u8,
    pub picker_client_id: Option<u64>,
    pub automatic: bool,
}

pub struct ProtocolPlugin;

impl Plugin for ProtocolPlugin {
    fn build(&self, app: &mut App) {
        app.replicate::<Player>()
            .replicate::<NetTransform>()
            .replicate::<Health>()
            .replicate::<PlayerState>()
            .replicate::<Loadout>()
            .replicate::<Kills>()
            .replicate::<Shield>()
            .replicate::<Squad>()
            .replicate::<PlayerScore>()
            .replicate::<LootItem>()
            .replicate::<RelayCore>()
            .replicate::<RelayPort>()
            .replicate::<EsportsInfo>()
            .replicate::<DraftInfo>()
            .replicate::<SeriesStandings>()
            .replicate::<MatchInfo>()
            .replicate::<ZoneInfo>()
            .add_client_event::<PlayerInput>(Channel::Unreliable)
            .add_client_event::<JoinLobby>(Channel::Ordered)
            .add_client_event::<DraftPickRequest>(Channel::Ordered)
            .add_client_event::<Fire>(Channel::Ordered)
            .add_client_event::<Reload>(Channel::Ordered)
            .add_client_event::<Pickup>(Channel::Ordered)
            .add_client_event::<SwitchWeapon>(Channel::Ordered)
            .add_client_event::<UseMedkit>(Channel::Ordered)
            .add_server_event::<ShotFired>(Channel::Unreliable)
            .add_server_event::<HitMarker>(Channel::Ordered)
            .add_server_event::<KillFeed>(Channel::Ordered)
            .add_server_event::<MatchResult>(Channel::Ordered)
            .add_server_event::<EsportsEvent>(Channel::Ordered)
            .add_server_event::<EsportsMatchResult>(Channel::Ordered);
        app.add_server_event::<DraftPickEvent>(Channel::Ordered);
    }
}
