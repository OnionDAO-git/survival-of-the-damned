//! Client-wide shared types. Owned by the lead; plugin agents (net, world_render, hud) read and
//! write these but don't redefine them. Add new cross-plugin types here.

use crate::world_render::roster;
use bevy::prelude::*;
#[cfg(not(target_arch = "wasm32"))]
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
#[cfg(not(target_arch = "wasm32"))]
use sotd_shared::protocol::DEFAULT_PORT;
use sotd_shared::protocol::{LootKind, NetTransform, Player, RelayCore, RelayCoreState};
use sotd_shared::room_claim::RoomClaim;
use sotd_shared::weapons::WeaponKind;

/// Only attach to a carrier whose network transform this client currently receives. A local
/// render transform may persist after visibility is revoked; it must not override the ping.
pub(crate) fn relay_visual_pos(core: &RelayCore, players: &Query<(&Player, &NetTransform)>) -> Vec3 {
    if core.state == RelayCoreState::Carried
        && let Some(id) = core.carrier_client_id
        && let Some((_, net)) = players.iter().find(|(player, _)| player.client_id == id)
    {
        RelayCore::attachment_pos(net.pos)
    } else {
        core.pos
    }
}

/// Startup configuration.
/// Web: URL query `?server=ws://host:5001&name=Bob&offline=1&character=<id>&spectate=1&broadcast=1`.
/// Native: env `SOTD_SERVER`, `SOTD_NAME`, `SOTD_OFFLINE=1`, `SOTD_CHARACTER`, `SOTD_SPECTATE=1`, `SOTD_BROADCAST=1`.
#[derive(Resource, Clone)]
pub struct ClientConfig {
    /// May contain a private match ticket. Never log or display directly.
    pub server_url: String,
    pub menu: bool,
    pub private_match: bool,
    pub room_claim: Option<RoomClaim>,
    pub name: String,
    /// renet2 netcode client id; matches `Player::client_id` of our own entity.
    pub client_id: u64,
    /// No networking: the net plugin simulates a local sandbox match (for visual dev/testing).
    pub offline: bool,
    /// Passive viewer: never joins the match, camera follows the action.
    pub spectate: bool,
    /// Broadcast/caster viewer: watch-only plus caster camera controls and production HUD.
    pub broadcast: bool,
}

impl ClientConfig {
    pub fn server_label(&self) -> &str {
        if self.private_match || self.server_url.contains("/ws/play/") {
            "PRIVATE MATCH"
        } else {
            &self.server_url
        }
    }

    pub fn load() -> Self {
        let identity = |character: Option<String>| {
            let client_id = character_client_id(random_u64(), character.as_deref());
            (client_id, format!("Survivor-{:04}", client_id % 10_000))
        };
        #[cfg(target_arch = "wasm32")]
        {
            let window = web_sys::window().expect("no window");
            let location = window.location();
            let host = location.host().unwrap_or_default();
            let scheme = if location.protocol().as_deref() == Ok("https:") { "wss" } else { "ws" };
            let search = location.search().unwrap_or_default();
            let query = |key: &str| {
                search.trim_start_matches('?').split('&').find_map(|kv| {
                    let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
                    (k == key).then(|| js_sys::decode_uri_component(v).map(String::from).unwrap_or_else(|_| v.to_string()))
                })
            };
            let (client_id, default_name) = identity(query("character"));
            let match_code = query("match");
            let explicit_menu = query("menu").as_deref() == Some("1") || query("room").is_some();
            let private_match = !explicit_menu && match_code.is_some();
            let default_root = !explicit_menu && !private_match
                && ["server", "offline", "spectate", "broadcast", "name", "character", "play"].iter().all(|k| query(k).is_none());
            let preview = option_env!("SOTD_PREVIEW") == Some("1") && default_root;
            let requested_menu = js_sys::Reflect::get(&window, &"__sotdMenu".into())
                .ok().and_then(|v| v.as_bool()).unwrap_or(explicit_menu || default_root);
            let mut menu = requested_menu && !preview && !private_match;
            let (server_url, room_claim) = if let Some(code) = match_code.filter(|_| private_match) {
                private_server(&window, &code).unwrap_or_else(|| {
                    // Navigation is asynchronous. Keep networking disabled even if it fails.
                    menu = true;
                    return_to_menu();
                    (String::new(), None)
                })
            } else {
                (query("server").unwrap_or_else(|| format!("{scheme}://{host}/ws")), None)
            };
            let broadcast = !menu && query("broadcast").is_some_and(|v| v != "0");
            let spectate = broadcast || (!menu && query("spectate").map_or(preview, |v| v != "0"));
            if spectate {
                // Tell index.html not to request pointer lock (see the pointerdown listener there).
                let _ = js_sys::Reflect::set(&window, &"__sotdSpectate".into(), &true.into());
            }
            if broadcast {
                let _ = js_sys::Reflect::set(&window, &"__sotdBroadcast".into(), &true.into());
            }
            // Publish state before notifying listeners, including scripts that load after wasm.
            let _ = js_sys::Reflect::set(&window, &"__sotdMenu".into(), &menu.into());
            if (preview || requested_menu != menu)
                && let Ok(event) = web_sys::Event::new("sotd-menu-change")
            {
                let _ = window.dispatch_event(&event);
            }
            Self {
                server_url,
                menu,
                private_match,
                room_claim,
                name: query("name").filter(|n| !n.is_empty()).unwrap_or(default_name),
                client_id,
                offline: !menu && !private_match && query("offline").is_some_and(|v| v != "0"),
                spectate,
                broadcast,
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let env = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
            let (client_id, default_name) = identity(env("SOTD_CHARACTER"));
            let broadcast = env("SOTD_BROADCAST").is_some_and(|v| v != "0");
            let spectate = broadcast || env("SOTD_SPECTATE").is_some_and(|v| v != "0");
            Self {
                server_url: env("SOTD_SERVER").unwrap_or_else(|| format!("ws://127.0.0.1:{DEFAULT_PORT}")),
                menu: false,
                private_match: false,
                room_claim: None,
                name: env("SOTD_NAME").unwrap_or(default_name),
                client_id,
                offline: env("SOTD_OFFLINE").is_some_and(|v| v != "0"),
                spectate,
                broadcast,
            }
        }
    }
}

/// Persistent local aiming preferences. `sensitivity` is a multiplier over the shipped
/// hip-fire sensitivity; `base_fov` is the hip-fire vertical field of view in degrees.
/// Web loads `sotd.controls` from localStorage (written by the menu controls); native uses
/// `SOTD_SENSITIVITY`, `SOTD_FOV` and `SOTD_INVERT_Y`.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct AimSettings {
    pub sensitivity: f32,
    pub base_fov: f32,
    pub invert_y: bool,
}

impl Default for AimSettings {
    fn default() -> Self {
        Self { sensitivity: 1.0, base_fov: 70.0, invert_y: false }
    }
}

impl AimSettings {
    const MIN_SENSITIVITY: f32 = 0.05;
    const MAX_SENSITIVITY: f32 = 10.0;
    const MIN_FOV: f32 = 45.0;
    const MAX_FOV: f32 = 120.0;

    fn sanitized(mut self) -> Self {
        if !self.sensitivity.is_finite() {
            self.sensitivity = Self::default().sensitivity;
        }
        if !self.base_fov.is_finite() {
            self.base_fov = Self::default().base_fov;
        }
        self.sensitivity = self.sensitivity.clamp(Self::MIN_SENSITIVITY, Self::MAX_SENSITIVITY);
        self.base_fov = self.base_fov.clamp(Self::MIN_FOV, Self::MAX_FOV);
        self
    }

    pub fn load() -> Self {
        let mut settings = Self::default();
        #[cfg(target_arch = "wasm32")]
        if let Some(window) = web_sys::window()
            && let Ok(Some(storage)) = window.local_storage()
            && let Ok(Some(raw)) = storage.get_item("sotd.controls")
            && let Ok(parsed) = js_sys::JSON::parse(&raw)
        {
            let number = |key: &str| js_sys::Reflect::get(&parsed, &key.into()).ok().and_then(|v| v.as_f64()).map(|v| v as f32);
            if let Some(sensitivity) = number("sensitivity") {
                settings.sensitivity = sensitivity;
            }
            if let Some(base_fov) = number("baseFov").or_else(|| number("base_fov")) {
                settings.base_fov = base_fov;
            }
            if let Some(invert_y) = js_sys::Reflect::get(&parsed, &"invertY".into()).ok().and_then(|v| v.as_bool()) {
                settings.invert_y = invert_y;
            } else if let Some(invert_y) = js_sys::Reflect::get(&parsed, &"invert_y".into()).ok().and_then(|v| v.as_bool()) {
                settings.invert_y = invert_y;
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let env = |key: &str| std::env::var(key).ok().filter(|value| !value.is_empty());
            if let Some(sensitivity) = env("SOTD_SENSITIVITY").and_then(|v| v.parse::<f32>().ok()) {
                settings.sensitivity = sensitivity;
            }
            if let Some(base_fov) = env("SOTD_FOV").and_then(|v| v.parse::<f32>().ok()) {
                settings.base_fov = base_fov;
            }
            settings.invert_y = env("SOTD_INVERT_Y").is_some_and(|v| !matches!(v.as_str(), "0" | "false" | "FALSE" | "no" | "NO"));
        }
        settings.sanitized()
    }
}

/// Weapon ADS field of view in degrees. The default 70° hip FOV reproduces the legacy
/// 48°/38°/22° scopes; other hip FOVs preserve the same screen-space zoom ratios.
pub fn weapon_ads_fov(base_fov: f32, weapon: Option<WeaponKind>) -> f32 {
    const REFERENCE_BASE_FOV: f32 = 70.0;
    let reference_ads: f32 = match weapon {
        Some(WeaponKind::Sniper | WeaponKind::RailSniper) => 22.0,
        Some(WeaponKind::Rifle | WeaponKind::TacticalDmr | WeaponKind::IncendiaryHeavy) => 38.0,
        _ => 48.0,
    };
    let reference_ratio = (reference_ads.to_radians() * 0.5).tan() / (REFERENCE_BASE_FOV.to_radians() * 0.5).tan();
    let base_half = (base_fov.clamp(AimSettings::MIN_FOV, AimSettings::MAX_FOV).to_radians() * 0.5).clamp(0.01, 1.5);
    (reference_ratio * base_half.tan()).atan().to_degrees() * 2.0
}

/// Screen-space sensitivity ratio for a zoomed field of view. This keeps one counts-per-
/// screen-distance feel across hip fire and weapon scopes.
pub fn zoom_sensitivity_scale(base_fov: f32, zoom_fov: f32) -> f32 {
    let base_half = (base_fov.clamp(AimSettings::MIN_FOV, AimSettings::MAX_FOV).to_radians() * 0.5).clamp(0.01, 1.5);
    let zoom_half = (zoom_fov.clamp(1.0, AimSettings::MAX_FOV).to_radians() * 0.5).clamp(0.001, base_half);
    zoom_half.tan() / base_half.tan()
}

#[cfg(target_arch = "wasm32")]
fn private_server(window: &web_sys::Window, code: &str) -> Option<(String, Option<RoomClaim>)> {
    use js_sys::Reflect;
    if code.is_empty() {
        return None;
    }
    let storage = Reflect::get(window, &"sessionStorage".into()).ok()?;
    let raw = Reflect::get(&storage, &format!("sotd.match.{code}").into()).ok()?.as_string()?;
    let record = js_sys::JSON::parse(&raw).ok()?;
    let server = Reflect::get(&record, &"server".into()).ok()?.as_string()?;
    let claim = Reflect::get(&record, &"claim".into()).ok()?.as_string()
        .and_then(|s| RoomClaim::parse(&s));
    let url = url::Url::parse(&server).ok()?;
    let ticket = url.path().strip_prefix("/ws/play/")?;
    ((url.scheme() == "wss" || (url.scheme() == "ws" && window.location().protocol().ok()? == "http:"))
        && url.has_host() && url.username().is_empty() && url.password().is_none()
        && url.query().is_none() && url.fragment().is_none()
        && !ticket.is_empty() && ticket.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')))
        .then(|| (url.to_string(), claim))
}

pub(crate) fn return_to_menu() {
    #[cfg(target_arch = "wasm32")]
    if let Some(window) = web_sys::window() {
        let _ = window.location().replace("?menu=1");
    }
}

/// All clients derive the character from the replicated client ID modulo the roster size.
fn character_client_id(raw: u64, character: Option<&str>) -> u64 {
    let n = roster::IDS.len() as u64;
    let index = character
        .and_then(|id| roster::IDS.iter().position(|&candidate| candidate == id))
        .map_or(raw % n, |i| i as u64);
    let base = raw - raw % n;
    let id = base.checked_add(index).unwrap_or_else(|| base - n + index);
    match id {
        0 => n,
        u64::MAX => id - n,
        _ => id,
    }
}

fn random_u64() -> u64 {
    #[cfg(target_arch = "wasm32")]
    {
        let hi = (js_sys::Math::random() * u32::MAX as f64) as u64;
        let lo = (js_sys::Math::random() * u32::MAX as f64) as u64;
        (hi << 32) | lo
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos() as u64;
        sotd_shared::rng::SplitMix64::new(nanos ^ std::process::id() as u64).next_u64()
    }
}

#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub enum ConnStatus {
    #[default]
    Connecting,
    Connected,
    Disconnected(String),
    Offline,
}

/// Marker the net plugin inserts on the replicated `Player` entity whose `client_id` is ours.
#[derive(Component)]
pub struct LocalPlayer;

/// Marker for the single 3D gameplay camera (spawned by the net/camera plugin).
#[derive(Component)]
pub struct MainCamera;

/// Local look/aim state, written by the input/camera code, read by HUD and rendering.
#[derive(Resource, Clone, Copy, Debug)]
pub struct LocalView {
    pub yaw: f32,
    pub pitch: f32,
    /// Right mouse held: zoomed over-the-shoulder aim.
    pub aiming: bool,
    pub cursor_locked: bool,
    /// +1 = camera over right shoulder, -1 = left.
    pub shoulder: f32,
    /// True when toggled into 1st-person camera view (V key).
    pub first_person: bool,
}

impl Default for LocalView {
    fn default() -> Self {
        Self { yaw: 0.0, pitch: -0.15, aiming: false, cursor_locked: false, shoulder: 1.0, first_person: false }
    }
}

/// Player entity the camera follows while dead/spectating (None = own player).
#[derive(Resource, Default, Clone, Copy, Debug)]
pub struct SpectateTarget(pub Option<Entity>);

/// Caster camera mode for broadcast clients.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BroadcastCameraMode {
    /// Chase the current spectate target with the usual spectator camera.
    #[default]
    Follow,
    /// User-controlled flying camera.
    Free,
    /// Top-down framing of the current zone circle.
    Overview,
}

/// Broadcast camera state shared by input, the camera rig and the broadcast HUD.
#[derive(Resource, Clone, Copy, Debug)]
pub struct BroadcastCamera {
    pub mode: BroadcastCameraMode,
    pub pos: Vec3,
    pub yaw: f32,
    pub pitch: f32,
}

impl Default for BroadcastCamera {
    fn default() -> Self {
        Self { mode: BroadcastCameraMode::Follow, pos: Vec3::new(0.0, 40.0, 0.0), yaw: 0.0, pitch: -0.6 }
    }
}

/// Closest loot within pickup range of the local player (for the "[E] Pick up" prompt).
#[derive(Resource, Default, Clone, Copy, Debug)]
pub struct NearbyLoot(pub Option<(Entity, LootKind)>);

/// Player entities have their `Transform` driven by the net plugin:
/// translation = feet position (predicted for local, smoothed for remote), rotation = yaw.
/// Renderers attach visuals as children of player/loot entities.
pub struct CommonPlugin;

impl Plugin for CommonPlugin {
    fn build(&self, app: &mut App) {
        let config = ClientConfig::load();
        info!(
            "client config: menu={}, private={}, offline={}, spectate={}, broadcast={}",
            config.menu, config.private_match, config.offline, config.spectate, config.broadcast
        );
        app.insert_resource(config)
            .insert_resource(AimSettings::load())
            .init_resource::<ConnStatus>()
            .init_resource::<LocalView>()
            .init_resource::<SpectateTarget>()
            .init_resource::<BroadcastCamera>()
            .init_resource::<NearbyLoot>();
        #[cfg(not(target_arch = "wasm32"))]
        if let Ok(path) = std::env::var("SOTD_SCREENSHOT") {
            let after: f32 = std::env::var("SOTD_SCREENSHOT_AFTER").ok().and_then(|v| v.parse().ok()).unwrap_or(6.0);
            app.insert_resource(ScreenshotJob { path, after, taken_at: None })
                .add_systems(Update, screenshot_job);
        }
    }
}

/// Native dev aid: `SOTD_SCREENSHOT=/tmp/shot.png [SOTD_SCREENSHOT_AFTER=6]` captures the window
/// after N seconds and exits.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Resource)]
struct ScreenshotJob {
    path: String,
    after: f32,
    taken_at: Option<f32>,
}

#[cfg(not(target_arch = "wasm32"))]
fn screenshot_job(mut commands: Commands, time: Res<Time>, mut job: ResMut<ScreenshotJob>, mut exit: MessageWriter<AppExit>) {
    let now = time.elapsed_secs();
    match job.taken_at {
        None if now >= job.after => {
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(job.path.clone()));
            job.taken_at = Some(now);
        }
        Some(t) if now - t > 1.5 => {
            exit.write(AppExit::Success);
        }
        _ => {}
    }
}
