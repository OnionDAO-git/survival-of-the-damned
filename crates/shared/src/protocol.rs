//! Network protocol: replicated components and client/server events, registered by
//! [`ProtocolPlugin`]. Add after `RepliconPlugins` on server, client and bots.
//!
//! Sending: client `commands.client_trigger(Fire { .. })`; server
//! `commands.server_trigger(ToClients { targets: SendTargets::All, message: KillFeed { .. } })`.
//! Precisely positioned effects such as competitive `ShotFired` need per-recipient routing.
//! Receiving: server observers `On<FromClient<E>>`; client observers `On<E>`.

use bevy::prelude::*;
use bevy_replicon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::movement::PlayerInput;
use crate::weapons::WeaponKind;

pub const PROTOCOL_ID: u64 = 0x507D_0007;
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
    /// Horizontal velocity (deterministic movement model; client reconciliation).
    pub vel_xz: Vec2,
    /// Time left in the active slide, 0 = not sliding (client reconciliation).
    pub slide_left: f32,
    /// Slide cooldown remaining (client reconciliation).
    pub slide_cd: f32,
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
    Downed,
    Dead,
    Spectating,
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Downed {
    pub hp: f32,
}

#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Deref, DerefMut)]
pub struct RevivesUsed(pub u8);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlayerChannelKind {
    Revive,
    Medkit,
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlayerChannel {
    pub kind: PlayerChannelKind,
    pub progress: f32,
    pub total: f32,
    pub target_client_id: Option<u64>,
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
    InProgress,
    Ended { winner: Option<String>, restart_in: f32 },
    Drafting,
    Intermission { winner: Option<String>, restart_in: f32 },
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
/// ground position when not carried and only the latest public ping while carried.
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

impl RelayCore {
    pub fn attachment_pos(carrier_pos: Vec3) -> Vec3 {
        carrier_pos + Vec3::Y * 0.9
    }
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
    pub caster: Option<crate::caster::CasterCredential>,
    pub room_claim: Option<crate::room_claim::RoomClaim>,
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
    BleedOut,
    Left,
    Predator,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum KillFeedKind {
    #[default]
    Elimination,
    Downed,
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
    pub kind: KillFeedKind,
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
pub struct EndgameStarted;

pub struct ProtocolPlugin;

impl Plugin for ProtocolPlugin {
    fn build(&self, app: &mut App) {
        use crate::draft_series::{DraftBoard, GatePicked, PickGate, SeriesTable};
        app.replicate::<DraftBoard>()
            .replicate::<SeriesTable>()
            .add_client_event::<PickGate>(Channel::Ordered)
            .add_server_event::<GatePicked>(Channel::Ordered);
        app.replicate::<Player>()
            .replicate::<NetTransform>()
            .replicate::<Health>()
            .replicate::<PlayerState>()
            .replicate::<Downed>()
            .replicate::<RevivesUsed>()
            .replicate::<PlayerChannel>()
            .replicate::<Loadout>()
            .replicate::<Kills>()
            .replicate::<Shield>()
            .replicate::<Squad>()
            .replicate::<PlayerScore>()
            .replicate::<LootItem>()
            .replicate::<RelayCore>()
            .replicate::<RelayPort>()
            .replicate::<EsportsInfo>()
            .replicate::<MatchInfo>()
            .replicate::<ZoneInfo>()
            .add_client_event::<PlayerInput>(Channel::Unreliable)
            .add_client_event::<JoinLobby>(Channel::Ordered)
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
            .replicate::<crate::pressure::Eclipse>()
            .replicate::<crate::pressure::ContactClock>()
            .replicate::<crate::pressure::Predator>()
            .add_server_event::<crate::pressure::ScentStatus>(Channel::Ordered)
            .add_server_event::<crate::pressure::ExposurePing>(Channel::Ordered)
            .add_server_event::<crate::pressure::NoiseBatch>(Channel::Unreliable)
            .add_server_event::<EndgameStarted>(Channel::Ordered)
            .add_server_event::<EsportsMatchResult>(Channel::Ordered);
        crate::utility::register(app);
        crate::throwables::register(app);
        app.replicate::<crate::power::PowerPad>()
            .replicate::<crate::power::RocketPos>()
            .add_server_event::<crate::power::PadNotice>(Channel::Ordered);
    }
}
