//! Client-wide shared types. Owned by the lead; plugin agents (net, world_render, hud) read and
//! write these but don't redefine them. Add new cross-plugin types here.

use bevy::prelude::*;
#[cfg(not(target_arch = "wasm32"))]
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
#[cfg(not(target_arch = "wasm32"))]
use sotd_shared::protocol::DEFAULT_PORT;
use sotd_shared::protocol::LootKind;

/// Startup configuration.
/// Web: URL query `?server=ws://host:5001&name=Bob&offline=1`.
/// Native: env `SOTD_SERVER`, `SOTD_NAME`, `SOTD_OFFLINE=1`.
#[derive(Resource, Clone, Debug)]
pub struct ClientConfig {
    pub server_url: String,
    pub name: String,
    /// renet2 netcode client id; matches `Player::client_id` of our own entity.
    pub client_id: u64,
    /// No networking: the net plugin simulates a local sandbox match (for visual dev/testing).
    pub offline: bool,
    /// Passive viewer: never joins the match, camera follows the action.
    pub spectate: bool,
}

impl ClientConfig {
    pub fn load() -> Self {
        let client_id = random_u64();
        let default_name = format!("Survivor-{:04}", client_id % 10_000);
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
            let spectate = query("spectate").map_or(option_env!("SOTD_PREVIEW") == Some("1"), |v| v != "0");
            if spectate {
                // Tell index.html not to request pointer lock (see the mousedown listener there).
                let _ = js_sys::Reflect::set(&window, &"__sotdSpectate".into(), &true.into());
            }
            Self {
                server_url: query("server").unwrap_or_else(|| format!("{scheme}://{host}/ws")),
                name: query("name").filter(|n| !n.is_empty()).unwrap_or(default_name),
                client_id,
                offline: query("offline").is_some_and(|v| v != "0"),
                spectate,
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let env = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
            Self {
                server_url: env("SOTD_SERVER").unwrap_or_else(|| format!("ws://127.0.0.1:{DEFAULT_PORT}")),
                name: env("SOTD_NAME").unwrap_or(default_name),
                client_id,
                offline: env("SOTD_OFFLINE").is_some_and(|v| v != "0"),
                spectate: false,
            }
        }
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
}

impl Default for LocalView {
    fn default() -> Self {
        Self { yaw: 0.0, pitch: -0.15, aiming: false, cursor_locked: false, shoulder: 1.0 }
    }
}

/// Player entity the camera follows while dead/spectating (None = own player).
#[derive(Resource, Default, Clone, Copy, Debug)]
pub struct SpectateTarget(pub Option<Entity>);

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
        info!("client config: {config:?}");
        app.insert_resource(config)
            .init_resource::<ConnStatus>()
            .init_resource::<LocalView>()
            .init_resource::<SpectateTarget>()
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
