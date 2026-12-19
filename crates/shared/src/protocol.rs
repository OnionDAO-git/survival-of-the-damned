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

pub const PROTOCOL_ID: u64 = 0x507D_0001;
pub const DEFAULT_PORT: u16 = 5001;

// ---------- Replicated components ----------

/// One per connected client. `client_id` is the renet2 netcode client id the client chose,
/// so a client finds its own entity by comparing it.
#[derive(Component, Clone, Debug, Serialize, Deserialize)]
#[require(Replicated)]
pub struct Player {
    pub client_id: u64,
    pub name: String,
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

#[derive(Event, Clone, Debug, Serialize, Deserialize)]
pub struct SetName(pub String);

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

/// Sent once by passive viewers: the server keeps them Spectating across matches.
#[derive(Event, Clone, Copy, Debug, Serialize, Deserialize)]
pub struct WatchOnly;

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

pub struct ProtocolPlugin;

impl Plugin for ProtocolPlugin {
    fn build(&self, app: &mut App) {
        app.replicate::<Player>()
            .replicate::<NetTransform>()
            .replicate::<Health>()
            .replicate::<PlayerState>()
            .replicate::<Loadout>()
            .replicate::<Kills>()
            .replicate::<LootItem>()
            .replicate::<MatchInfo>()
            .replicate::<ZoneInfo>()
            .add_client_event::<PlayerInput>(Channel::Unreliable)
            .add_client_event::<SetName>(Channel::Ordered)
            .add_client_event::<Fire>(Channel::Ordered)
            .add_client_event::<Reload>(Channel::Ordered)
            .add_client_event::<Pickup>(Channel::Ordered)
            .add_client_event::<SwitchWeapon>(Channel::Ordered)
            .add_client_event::<UseMedkit>(Channel::Ordered)
            .add_client_event::<WatchOnly>(Channel::Ordered)
            .add_server_event::<ShotFired>(Channel::Unreliable)
            .add_server_event::<HitMarker>(Channel::Ordered)
            .add_server_event::<KillFeed>(Channel::Ordered)
            .add_server_event::<MatchResult>(Channel::Ordered);
    }
}
