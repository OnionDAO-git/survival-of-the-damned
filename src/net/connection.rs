//! WebSocket connection (renet2 netcode over WS), reconnects, `ConnStatus`, world map generation
//! from `MatchInfo`, and `LocalPlayer` discovery.

use std::time::Duration;

use bevy::prelude::*;
use bevy_replicon::prelude::*;
use bevy_replicon_renet2::{
    RenetChannelsExt,
    netcode::{ClientAuthentication, NetcodeClientTransport},
    renet2::{ConnectionConfig, RenetClient},
};
use sotd_shared::{
    map::WorldMap,
    protocol::{JoinLobby, LootItem, MatchInfo, MatchPhase, PROTOCOL_ID, Player},
};

use crate::common::{ClientConfig, ConnStatus, LocalPlayer, return_to_menu};

const RETRY_SECS: f32 = 3.0;

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Reconnect>()
        .add_systems(Startup, menu_background)
        .add_systems(Update, (manage_connection, send_join, despawn_on_disconnect).chain())
        .add_systems(Update, (generate_map, mark_local_player))
        .add_observer(add_player_spatial)
        .add_observer(add_loot_spatial);
}

fn menu_background(mut commands: Commands, config: Res<ClientConfig>) {
    if config.menu {
        commands.insert_resource(WorldMap::generate(1));
    }
}

#[derive(Resource)]
struct Reconnect {
    /// Seconds since the last connection attempt (starts "due").
    since_attempt: f32,
    /// Whether the current connection already sent `JoinLobby`.
    joined: bool,
    unavailable_secs: f32,
    return_at: Option<f32>,
    leaving: bool,
}

impl Default for Reconnect {
    fn default() -> Self {
        Self { since_attempt: RETRY_SECS, joined: false, unavailable_secs: 0.0, return_at: None, leaving: false }
    }
}

fn manage_connection(
    mut commands: Commands,
    config: Res<ClientConfig>,
    time: Res<Time<Real>>,
    channels: Res<RepliconChannels>,
    mut status: ResMut<ConnStatus>,
    mut reconnect: ResMut<Reconnect>,
    client: Option<Res<RenetClient>>,
    transport: Option<Res<NetcodeClientTransport>>,
    matches: Query<&MatchInfo>,
) {
    if config.offline || config.menu || reconnect.leaving || super::caster::waiting() {
        return;
    }
    if config.private_match {
        // Keep results on screen even if the instance closes before the countdown finishes.
        if let Ok(info) = matches.single()
            && let MatchPhase::Ended { restart_in, .. } = &info.phase
        {
            reconnect.return_at.get_or_insert(time.elapsed_secs() + restart_in.max(0.0));
        }
        if let Some(deadline) = reconnect.return_at {
            if time.elapsed_secs() >= deadline {
                reconnect.leaving = true;
                return_to_menu();
            }
            return;
        }
    }
    reconnect.since_attempt += time.delta_secs();
    let new_status = match (&client, &transport) {
        (Some(client), _) if client.is_connected() => ConnStatus::Connected,
        (Some(client), Some(transport)) if !client.is_disconnected() && !transport.is_disconnected() => ConnStatus::Connecting,
        (Some(_), _) if config.private_match => ConnStatus::Disconnected("private match unavailable".into()),
        (Some(client), transport) => {
            let reason = transport
                .as_ref()
                .and_then(|t| t.disconnect_reason())
                .map(|r| format!("{r:?}"))
                .or_else(|| client.disconnect_reason().map(|r| format!("{r:?}")))
                .unwrap_or_else(|| "connection closed".into());
            ConnStatus::Disconnected(reason)
        }
        (None, _) => match &*status {
            ConnStatus::Disconnected(reason) => ConnStatus::Disconnected(reason.clone()),
            _ => ConnStatus::Connecting,
        },
    };
    if *status != new_status {
        match &new_status {
            ConnStatus::Connected => info!("connected to {}", config.server_label()),
            ConnStatus::Disconnected(reason) => warn!("disconnected from {}: {reason}; retrying every {RETRY_SECS}s", config.server_label()),
            _ => {}
        }
        *status = new_status;
    }
    if config.private_match {
        if *status == ConnStatus::Connected {
            reconnect.unavailable_secs = 0.0;
        } else {
            reconnect.unavailable_secs += time.delta_secs();
            if reconnect.unavailable_secs >= 15.0 {
                reconnect.leaving = true;
                return_to_menu();
                return;
            }
        }
    }

    let needs_connect = !matches!(*status, ConnStatus::Connected | ConnStatus::Connecting) || client.is_none();
    if needs_connect && reconnect.since_attempt >= RETRY_SECS {
        reconnect.since_attempt = 0.0;
        reconnect.joined = false;
        commands.remove_resource::<NetcodeClientTransport>();
        commands.remove_resource::<RenetClient>();
        match connect(&config, &channels) {
            Ok((client, transport)) => {
                info!("connecting to {} as client {}", config.server_label(), config.client_id);
                commands.insert_resource(client);
                commands.insert_resource(transport);
                *status = ConnStatus::Connecting;
            }
            Err(err) => {
                let err = if config.private_match { "private match unavailable".into() } else { err };
                warn!("failed to connect to {}: {err}", config.server_label());
                *status = ConnStatus::Disconnected(err);
            }
        }
    }
}

fn connect(config: &ClientConfig, channels: &RepliconChannels) -> Result<(RenetClient, NetcodeClientTransport), String> {
    #[cfg(target_arch = "wasm32")]
    let (socket, server_addr) = {
        use bevy_replicon_renet2::netcode::{WebSocketClient, WebSocketClientConfig};
        let server_url = url::Url::parse(&config.server_url).map_err(|e| format!("bad server url: {e}"))?;
        let ws_config = WebSocketClientConfig { server_url };
        let server_addr = ws_config.server_address().unwrap_or_else(|_| std::net::SocketAddr::from(([0, 0, 0, 0], 0)));
        let socket = WebSocketClient::new(ws_config).map_err(|e| e.to_string())?;
        (socket, server_addr)
    };
    #[cfg(not(target_arch = "wasm32"))]
    let (socket, server_addr) = {
        let socket = super::native_ws::NativeWsClientSocket::new(&config.server_url)?;
        let addr = socket.server_address();
        (socket, addr)
    };

    let client = RenetClient::new(ConnectionConfig::from_channels(channels.server_configs(), channels.client_configs()), true);
    let authentication = ClientAuthentication::Unsecure {
        client_id: config.client_id,
        protocol_id: PROTOCOL_ID,
        socket_id: 0,
        server_addr,
        user_data: None,
    };
    let transport = NetcodeClientTransport::new(now(), authentication, socket).map_err(|e| e.to_string())?;
    Ok((client, transport))
}

fn now() -> Duration {
    #[cfg(target_arch = "wasm32")]
    {
        Duration::from_secs_f64(js_sys::Date::now() / 1000.0)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default()
    }
}

/// Sends `JoinLobby` once per connection, as soon as the server has spawned our player.
fn send_join(
    mut commands: Commands,
    config: Res<ClientConfig>,
    status: Res<ConnStatus>,
    mut reconnect: ResMut<Reconnect>,
    local: Query<&Player, With<LocalPlayer>>,
) {
    if config.offline || reconnect.joined || *status != ConnStatus::Connected {
        return;
    }
    if local.single().is_ok() {
        commands.client_trigger(JoinLobby { name: config.name.clone(), is_bot: false, watch_only: config.spectate,
            caster: super::caster::credential(&config), room_claim: config.room_claim });
        reconnect.joined = true;
        info!("sent JoinLobby({:?})", config.name);
    }
}

/// Replicon doesn't despawn replicated entities on disconnect; do it so a reconnect starts clean.
fn despawn_on_disconnect(
    mut commands: Commands,
    config: Res<ClientConfig>,
    status: Res<ConnStatus>,
    mut was_connected: Local<bool>,
    replicated: Query<Entity, With<Replicated>>,
) {
    if config.offline {
        return;
    }
    let connected = *status == ConnStatus::Connected;
    if *was_connected && !connected {
        let count = replicated.iter().count();
        for entity in &replicated {
            commands.entity(entity).despawn();
        }
        commands.remove_resource::<WorldMap>();
        info!("cleared {count} replicated entities after disconnect");
    }
    *was_connected = connected;
}

fn generate_map(mut commands: Commands, info: Query<&MatchInfo>, map: Option<Res<WorldMap>>) {
    let Some(info) = info.iter().next() else { return };
    if map.as_ref().is_some_and(|m| m.seed == info.seed) {
        return;
    }
    let start = bevy::platform::time::Instant::now();
    let map = WorldMap::generate(info.seed);
    info!(
        "generated world map seed {} ({} obstacles) in {:.1} ms",
        info.seed,
        map.obstacles.len(),
        start.elapsed().as_secs_f64() * 1000.0
    );
    commands.insert_resource(map);
}

fn mark_local_player(
    mut commands: Commands,
    config: Res<ClientConfig>,
    players: Query<(Entity, &Player, Has<LocalPlayer>), Changed<Player>>,
) {
    for (entity, player, is_local) in &players {
        let mine = player.client_id == config.client_id;
        if mine && !is_local {
            info!("found local player entity {entity} ({:?})", player.name);
            commands.entity(entity).insert(LocalPlayer);
        } else if !mine && is_local {
            commands.entity(entity).remove::<LocalPlayer>();
        }
    }
}

/// Replicated players/loot arrive without spatial components; renderers parent visuals to them.
fn add_player_spatial(trigger: On<Add<Player>>, mut commands: Commands) {
    commands.entity(trigger.event().entity).insert_if_new((Transform::default(), Visibility::Hidden));
}

fn add_loot_spatial(trigger: On<Add<LootItem>>, mut commands: Commands, loot: Query<&LootItem>) {
    let entity = trigger.event().entity;
    let pos = loot.get(entity).map(|l| l.pos).unwrap_or_default();
    commands.entity(entity).insert_if_new((Transform::from_translation(pos), Visibility::Inherited));
}
