//! Game audio. Every sound is synthesized procedurally at startup ([`synth`]) into in-memory
//! 16-bit PCM WAV buffers ([`wav`]) and played through Bevy's audio engine via the custom
//! [`wav::SfxClip`] asset (stereo pan baked per clip instance).
//!
//! Hooks: `ShotFired` / `HitMarker` / `MatchResult` observers, local `Loadout` / `PlayerState` /
//! `NetTransform` changes, `MatchInfo` phase and `ZoneInfo`. `M` toggles mute.
//! Native dev aid: `SOTD_DUMP_SFX=1` writes every sound to `/tmp/sotd-sfx/<name>.wav`.

mod synth;
mod wav;

use std::collections::VecDeque;
use std::sync::Arc;

use bevy::audio::{AddAudioSource, AudioSink, AudioSinkPlayback, Volume};
use bevy::prelude::*;
use sotd_shared::protocol::{HitMarker, Loadout, MatchInfo, MatchPhase, MatchResult, NetTransform, PlayerState, ShotFired, ZoneInfo};

use crate::common::{ClientConfig, LocalPlayer, MainCamera};
use synth::Sfx;
use wav::SfxClip;

/// Pan positions pre-built for positional (gunshot) clips, evenly spaced over [-PAN_MAX, PAN_MAX].
const PAN_STEPS: usize = 9;
const PAN_MAX: f32 = 0.75;
const MAX_GUNSHOTS: usize = 16;
/// Remote shots are audible up to this distance (scaled per weapon).
const SHOT_RANGE: f32 = 150.0;
const ZONE_EDGE_BAND: f32 = 15.0;
const ZONE_WIND_GAIN: f32 = 0.03;

pub struct AudioPlugin;

impl Plugin for AudioPlugin {
    fn build(&self, app: &mut App) {
        app.add_audio_source::<SfxClip>()
            .init_resource::<MasterVolume>()
            .init_resource::<GunshotVoices>()
            .init_resource::<StingGate>()
            .init_resource::<UserGesture>()
            .add_systems(Startup, build_library)
            .add_systems(
                Update,
                (
                    track_gesture,
                    toggle_mute,
                    loadout_sounds,
                    player_state_sounds,
                    movement_sounds,
                    match_phase_sounds,
                    zone_sounds,
                )
                    .run_if(resource_exists::<SfxLibrary>),
            )
            .add_observer(on_shot)
            .add_observer(on_hit_marker)
            .add_observer(on_match_result);
    }
}

/// Global master volume (0..1) applied on top of each sound's own volume. `M` mutes/unmutes.
#[derive(Resource, Clone, Copy, Debug)]
pub struct MasterVolume {
    pub level: f32,
    pub muted: bool,
}

impl Default for MasterVolume {
    fn default() -> Self {
        Self { level: 0.6, muted: false }
    }
}

impl MasterVolume {
    pub fn gain(&self) -> f32 {
        if self.muted { 0.0 } else { self.level }
    }
}

/// Clip handles per sound: positional sounds have `PAN_STEPS` pan variants, others one (center).
#[derive(Resource)]
struct SfxLibrary {
    clips: Vec<Vec<Handle<SfxClip>>>,
    durations: Vec<f32>,
}

impl SfxLibrary {
    fn handle(&self, sfx: Sfx, pan: f32) -> Handle<SfxClip> {
        let variants = &self.clips[sfx as usize];
        if variants.len() == 1 {
            return variants[0].clone();
        }
        let u = (pan.clamp(-PAN_MAX, PAN_MAX) / PAN_MAX + 1.0) * 0.5;
        variants[(u * (variants.len() - 1) as f32).round() as usize].clone()
    }
}

/// Base (pre-master) volume of a playing sound, so mute/volume changes can rescale live sinks.
#[derive(Component, Clone, Copy)]
struct SfxVoice {
    base: f32,
}

#[derive(Component)]
struct ZoneDrone;

/// Currently playing gunshots, for the concurrency cap.
#[derive(Resource, Default)]
struct GunshotVoices(VecDeque<GunshotVoice>);

struct GunshotVoice {
    entity: Entity,
    volume: f32,
    started: f32,
    ends: f32,
}

/// Debounces death/victory stings (PlayerState and MatchResult can both report a death).
#[derive(Resource, Default)]
struct StingGate {
    last: Option<f32>,
}

/// Browsers only allow audio after a user gesture; the zone loop starts lazily after one.
#[derive(Resource, Default)]
struct UserGesture(bool);

fn build_library(mut commands: Commands, mut clips: ResMut<Assets<SfxClip>>) {
    let dump_dir = dump_dir();
    let mut table = Vec::with_capacity(Sfx::ALL.len());
    let mut durations = Vec::with_capacity(Sfx::ALL.len());
    for sfx in Sfx::ALL {
        let samples = sfx.synthesize();
        let (peak, rms) = synth::peak_rms(&samples);
        let secs = samples.len() as f32 / wav::SAMPLE_RATE as f32;
        let bytes: Arc<[u8]> = wav::encode_wav(&samples, wav::SAMPLE_RATE).into();
        if let Some(dir) = &dump_dir {
            dump(dir, sfx.name(), &bytes, secs, peak, rms);
        }
        let pans: Vec<f32> = if sfx.is_shot() {
            (0..PAN_STEPS).map(|i| -PAN_MAX + 2.0 * PAN_MAX * i as f32 / (PAN_STEPS - 1) as f32).collect()
        } else {
            vec![0.0]
        };
        table.push(pans.into_iter().map(|pan| clips.add(SfxClip { wav: bytes.clone(), pan })).collect());
        durations.push(secs);
    }
    debug!("audio: synthesized {} sounds", table.len());
    commands.insert_resource(SfxLibrary { clips: table, durations });
}

#[cfg(not(target_arch = "wasm32"))]
fn dump_dir() -> Option<std::path::PathBuf> {
    std::env::var("SOTD_DUMP_SFX").ok().filter(|v| !v.is_empty() && v != "0")?;
    let dir = std::path::PathBuf::from("/tmp/sotd-sfx");
    match std::fs::create_dir_all(&dir) {
        Ok(()) => Some(dir),
        Err(e) => {
            warn!("audio: can't create {}: {e}", dir.display());
            None
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn dump_dir() -> Option<std::path::PathBuf> {
    None
}

fn dump(dir: &std::path::Path, name: &str, bytes: &[u8], secs: f32, peak: f32, rms: f32) {
    let path = dir.join(format!("{name}.wav"));
    match std::fs::write(&path, bytes) {
        Ok(()) => info!(
            "audio: dumped {:<14} {secs:>5.2}s peak {peak:.3} ({:>6.1} dBFS) rms {rms:.3} ({:>6.1} dBFS) -> {}",
            name,
            20.0 * peak.log10(),
            20.0 * rms.max(1e-9).log10(),
            path.display()
        ),
        Err(e) => warn!("audio: failed to write {}: {e}", path.display()),
    }
}

/// Spawns a one-shot (despawned when finished). Returns the entity.
fn play(commands: &mut Commands, lib: &SfxLibrary, master: &MasterVolume, sfx: Sfx, volume: f32, pan: f32, speed: f32) -> Entity {
    let settings = PlaybackSettings::DESPAWN.with_volume(Volume::Linear(volume * master.gain())).with_speed(speed);
    commands.spawn((Name::new(sfx.name()), AudioPlayer(lib.handle(sfx, pan)), settings, SfxVoice { base: volume })).id()
}

fn track_gesture(mut gesture: ResMut<UserGesture>, mouse: Res<ButtonInput<MouseButton>>, keys: Res<ButtonInput<KeyCode>>) {
    if !gesture.0 && (mouse.get_just_pressed().next().is_some() || keys.get_just_pressed().next().is_some()) {
        gesture.0 = true;
    }
}

#[cfg(target_arch = "wasm32")]
fn music_event(name: &str) {
    if let Some(window) = web_sys::window() && let Ok(event) = web_sys::Event::new(name) {
        let _ = window.dispatch_event(&event);
    }
}

fn toggle_mute(keys: Res<ButtonInput<KeyCode>>, mut master: ResMut<MasterVolume>, mut sinks: Query<(&mut AudioSink, &SfxVoice), Without<ZoneDrone>>) {
    if keys.just_pressed(KeyCode::KeyM) {
        master.muted = !master.muted;
        #[cfg(target_arch = "wasm32")]
        music_event(if master.muted { "sotd-audio-muted" } else { "sotd-audio-unmuted" });
        info!("audio: {}", if master.muted { "muted" } else { "unmuted" });
    }
    if master.is_changed() {
        for (mut sink, voice) in &mut sinks {
            sink.set_volume(Volume::Linear(voice.base * master.gain()));
        }
    }
}

// ---------- Event observers ----------

fn on_shot(
    shot: On<ShotFired>,
    mut commands: Commands,
    lib: Option<Res<SfxLibrary>>,
    master: Res<MasterVolume>,
    config: Res<ClientConfig>,
    time: Res<Time>,
    camera: Query<&GlobalTransform, With<MainCamera>>,
    mut voices: ResMut<GunshotVoices>,
) {
    let Some(lib) = lib else { return };
    let shot = *shot.event();
    let sfx = Sfx::shot(shot.weapon);
    let own = shot.shooter_client_id == config.client_id;
    let (volume, pan) = if own {
        (0.9, 0.0)
    } else if let Ok(cam) = camera.single() {
        let to = shot.from - cam.translation();
        let d = to.length();
        let range = SHOT_RANGE * shot_range_scale(shot.weapon);
        let vol = 0.75 * (1.0 - d / range).clamp(0.0, 1.0);
        let pan = if d > 0.5 { to.normalize().dot(*cam.right()) * PAN_MAX } else { 0.0 };
        (vol, pan)
    } else {
        (0.4, 0.0)
    };
    if volume < 0.02 {
        return;
    }
    #[cfg(target_arch = "wasm32")]
    if volume >= 0.35 {
        music_event("sotd-combat");
    }
    let now = time.elapsed_secs();
    voices.0.retain(|v| v.ends > now);
    if voices.0.len() >= MAX_GUNSHOTS {
        // Drop the quietest (fading with age) voice, or the new shot if it's quieter than all.
        let score = |v: &GunshotVoice| v.volume * (1.0 - (now - v.started) / (v.ends - v.started).max(0.01)).max(0.0);
        let (i, min) = voices.0.iter().enumerate().map(|(i, v)| (i, score(v))).fold((0, f32::MAX), |a, b| if b.1 < a.1 { b } else { a });
        if min >= volume {
            return;
        }
        if let Some(v) = voices.0.remove(i) {
            commands.entity(v.entity).try_despawn();
        }
    }
    // Slight pitch variation keeps rapid fire from sounding robotic.
    let speed = 1.0 + ((now * 1000.0).sin() * 0.03);
    let entity = play(&mut commands, &lib, &master, sfx, volume, pan, speed);
    let dur = lib.durations[sfx as usize] / speed;
    voices.0.push_back(GunshotVoice { entity, volume, started: now, ends: now + dur });
}

fn shot_range_scale(weapon: sotd_shared::weapons::WeaponKind) -> f32 {
    use sotd_shared::weapons::WeaponKind::*;
    match weapon {
        Pistol => 0.9,
        Smg => 0.8,
        Rifle => 1.1,
        Shotgun => 0.9,
        Sniper => 1.8,
        HeavyShotgun => 0.9,
        RailSniper => 1.8,
        RocketLauncher => 1.1,
    }
}

fn on_hit_marker(hit: On<HitMarker>, mut commands: Commands, lib: Option<Res<SfxLibrary>>, master: Res<MasterVolume>) {
    let Some(lib) = lib else { return };
    let hit = *hit.event();
    if hit.killed {
        play(&mut commands, &lib, &master, Sfx::HitKill, 0.9, 0.0, 1.0);
        if hit.headshot {
            play(&mut commands, &lib, &master, Sfx::HitHeadshot, 0.6, 0.0, 1.0);
        }
    } else if hit.headshot {
        play(&mut commands, &lib, &master, Sfx::HitHeadshot, 0.75, 0.0, 1.0);
    } else {
        play(&mut commands, &lib, &master, Sfx::HitTick, 0.7, 0.0, 1.0);
    }
}

fn on_match_result(
    result: On<MatchResult>,
    mut commands: Commands,
    lib: Option<Res<SfxLibrary>>,
    master: Res<MasterVolume>,
    time: Res<Time>,
    mut gate: ResMut<StingGate>,
) {
    let Some(lib) = lib else { return };
    let victory = result.event().placement == 1;
    // A victory always plays; a death sting is skipped if PlayerState already played one.
    if victory || gate.last.is_none_or(|t| time.elapsed_secs() - t > 3.0) {
        gate.last = Some(time.elapsed_secs());
        play(&mut commands, &lib, &master, if victory { Sfx::VictorySting } else { Sfx::DeathSting }, 0.8, 0.0, 1.0);
    }
}

// ---------- Component-change hooks ----------

fn loadout_sounds(
    mut commands: Commands,
    lib: Res<SfxLibrary>,
    master: Res<MasterVolume>,
    local: Query<(Entity, &Loadout), With<LocalPlayer>>,
    mut prev: Local<Option<(Entity, Loadout)>>,
) {
    let Ok((entity, &now)) = local.single() else {
        *prev = None;
        return;
    };
    let Some((prev_entity, before)) = prev.replace((entity, now)) else { return };
    if prev_entity != entity || before == now {
        return;
    }
    if now.reloading && !before.reloading {
        play(&mut commands, &lib, &master, Sfx::Reload, 0.8, 0.0, 1.0);
    }
    if now.medkits < before.medkits {
        play(&mut commands, &lib, &master, Sfx::Medkit, 0.7, 0.0, 1.0);
    }
    let new_weapon = now.slots.iter().zip(before.slots.iter()).any(|(n, b)| n.is_some() && n != b);
    if new_weapon || now.reserve > before.reserve || now.medkits > before.medkits {
        play(&mut commands, &lib, &master, Sfx::Pickup, 0.7, 0.0, 1.0);
    } else if now.active != before.active {
        play(&mut commands, &lib, &master, Sfx::Equip, 0.6, 0.0, 1.0);
    }
}

fn player_state_sounds(
    mut commands: Commands,
    lib: Res<SfxLibrary>,
    master: Res<MasterVolume>,
    time: Res<Time>,
    mut gate: ResMut<StingGate>,
    local: Query<(Entity, &PlayerState), With<LocalPlayer>>,
    mut prev: Local<Option<(Entity, PlayerState)>>,
) {
    let Ok((entity, &state)) = local.single() else {
        *prev = None;
        return;
    };
    let Some((prev_entity, before)) = prev.replace((entity, state)) else { return };
    if prev_entity != entity || before == state {
        return;
    }
    if state == PlayerState::Dead && gate.last.is_none_or(|t| time.elapsed_secs() - t > 3.0) {
        gate.last = Some(time.elapsed_secs());
        play(&mut commands, &lib, &master, Sfx::DeathSting, 0.8, 0.0, 1.0);
    }
}

/// Footsteps on a stride timer, plus jump/land thumps, for the local player.
#[derive(Default)]
struct MoveTracker {
    entity: Option<Entity>,
    last_pos: Vec3,
    speed: f32,
    stride: f32,
    step_parity: bool,
    grounded: bool,
    min_vel_y: f32,
}

fn movement_sounds(
    mut commands: Commands,
    lib: Res<SfxLibrary>,
    master: Res<MasterVolume>,
    time: Res<Time>,
    local: Query<(Entity, &Transform, &NetTransform, &PlayerState), With<LocalPlayer>>,
    mut t: Local<MoveTracker>,
) {
    let Ok((entity, transform, net, &state)) = local.single() else {
        t.entity = None;
        return;
    };
    let pos = transform.translation;
    let dt = time.delta_secs();
    let fresh = t.entity != Some(entity);
    let teleported = pos.distance(t.last_pos) > 8.0;
    if fresh || teleported || dt <= 0.0 {
        *t = MoveTracker { entity: Some(entity), last_pos: pos, grounded: net.grounded, ..default() };
        return;
    }
    let horizontal = Vec2::new(pos.x - t.last_pos.x, pos.z - t.last_pos.z).length() / dt;
    t.last_pos = pos;
    t.speed += (horizontal - t.speed) * (1.0 - (-dt / 0.08).exp());

    let active = matches!(state, PlayerState::Alive | PlayerState::Dropping);
    if !net.grounded {
        t.min_vel_y = t.min_vel_y.min(net.vel_y);
    }
    if active && net.grounded != t.grounded {
        if net.grounded {
            let impact = -t.min_vel_y;
            if impact > 2.0 {
                let vol = (0.35 + impact / 25.0).min(0.9);
                play(&mut commands, &lib, &master, Sfx::Land, vol, 0.0, 1.0);
            }
            t.stride = 0.0;
        } else if net.vel_y > 1.0 && state == PlayerState::Alive {
            play(&mut commands, &lib, &master, Sfx::Jump, 0.55, 0.0, 1.0);
        }
    }
    if net.grounded {
        t.min_vel_y = 0.0;
    }
    t.grounded = net.grounded;

    if state == PlayerState::Alive && net.grounded && t.speed > 1.0 {
        // Distance-based stride: cadence naturally rises with speed; sprinting lengthens strides a bit.
        let stride_len = 1.5 + 0.08 * t.speed;
        t.stride += t.speed * dt;
        if t.stride >= stride_len {
            t.stride -= stride_len;
            t.step_parity = !t.step_parity;
            let sfx = if t.step_parity { Sfx::FootstepA } else { Sfx::FootstepB };
            let vol = (0.25 + t.speed * 0.03).min(0.5);
            let speed = 1.0 + ((time.elapsed_secs() * 733.0).sin() * 0.06);
            play(&mut commands, &lib, &master, sfx, vol, 0.0, speed);
        }
    } else {
        t.stride = t.stride.min(0.9);
    }
}

fn match_phase_sounds(
    mut commands: Commands,
    lib: Res<SfxLibrary>,
    master: Res<MasterVolume>,
    info: Query<&MatchInfo>,
    mut prev_in_progress: Local<Option<bool>>,
) {
    let Ok(info) = info.single() else {
        *prev_in_progress = None;
        return;
    };
    let in_progress = matches!(info.phase, MatchPhase::InProgress);
    if *prev_in_progress == Some(false) && in_progress {
        play(&mut commands, &lib, &master, Sfx::MatchHorn, 0.75, 0.0, 1.0);
    }
    *prev_in_progress = Some(in_progress);
}

/// Wind fades in near the zone edge; a chime plays when shrinking starts.
fn zone_sounds(
    mut commands: Commands,
    lib: Res<SfxLibrary>,
    master: Res<MasterVolume>,
    gesture: Res<UserGesture>,
    time: Res<Time>,
    zone: Query<&ZoneInfo>,
    local: Query<(&Transform, &PlayerState), With<LocalPlayer>>,
    camera: Query<&GlobalTransform, With<MainCamera>>,
    mut drone: Query<(Entity, Option<&mut AudioSink>, &SfxVoice), With<ZoneDrone>>,
    mut prev_shrinking: Local<Option<bool>>,
    mut level: Local<f32>,
) {
    let zone = zone.single().ok();
    let Some(zone) = zone else {
        *prev_shrinking = None;
        *level = 0.0;
        for (e, ..) in &drone {
            commands.entity(e).try_despawn();
        }
        return;
    };
    if *prev_shrinking == Some(false) && zone.shrinking {
        play(&mut commands, &lib, &master, Sfx::ZoneChime, 0.15, 0.0, 1.0);
    }
    *prev_shrinking = Some(zone.shrinking);

    // Listener position: own player while alive, otherwise the camera (spectating).
    let listener = match local.single() {
        Ok((tf, PlayerState::Alive | PlayerState::Dropping)) => Some(tf.translation),
        _ => camera.single().ok().map(|c| c.translation()),
    };
    let target = listener.map_or(0.0, |p| {
        let outside = Vec2::new(p.x, p.z).distance(zone.center) - zone.radius;
        (1.0 + outside / ZONE_EDGE_BAND).clamp(0.0, 1.0)
    });
    *level += (target - *level) * (1.0 - (-time.delta_secs() / 0.6).exp());

    match drone.single_mut() {
        Ok((_, Some(mut sink), voice)) => {
            sink.set_volume(Volume::Linear(*level * voice.base * master.gain()));
        }
        Ok((_, None, _)) => {} // queued, sink not created yet
        Err(_) if gesture.0 && listener.is_some() => {
            commands.spawn((
                Name::new("zone_drone"),
                ZoneDrone,
                AudioPlayer(lib.handle(Sfx::ZoneDrone, 0.0)),
                PlaybackSettings::LOOP.with_volume(Volume::Linear(*level * ZONE_WIND_GAIN * master.gain())),
                SfxVoice { base: ZONE_WIND_GAIN },
            ));
        }
        Err(_) => {}
    }
}
