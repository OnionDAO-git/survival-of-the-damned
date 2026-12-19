//! Game audio. Every sound is synthesized procedurally at startup ([`synth`]) into in-memory
//! 16-bit PCM WAV buffers ([`wav`]) and played through Bevy's audio engine via the custom
//! [`wav::SfxClip`] asset (stereo pan baked per clip instance).
//!
//! Hooks: `ShotFired` / `HitMarker` / `MatchResult` observers, local `Loadout` / `PlayerState` /
//! `NetTransform` changes, `MatchInfo` phase and `ZoneInfo`. `M` toggles mute.
//! Native dev aid: `SOTD_DUMP_SFX=1` writes every sound to `/tmp/sotd-sfx/<name>.wav`.

mod synth;
mod wav;

use std::sync::Arc;

use bevy::audio::{AddAudioSource, AudioSink, AudioSinkPlayback, Volume};
use bevy::ecs::entity::Entities;
use bevy::ecs::query::QuerySingleError;
use bevy::prelude::*;
use sotd_shared::consts::{SPRINT_SPEED, WALK_SPEED};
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
/// Minimum linear volume delta required before messaging an `AudioSink`.
const VOLUME_EPSILON: f32 = 1e-3;
/// Horizontal speed midway between walking and sprinting used to pick sprint footsteps.
const SPRINT_STEP_THRESHOLD: f32 = (WALK_SPEED + SPRINT_SPEED) * 0.5;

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
                    track_gesture.run_if(|g: Res<UserGesture>| !g.0),
                    toggle_mute,
                    cleanup_gunshot_voices,
                    loadout_sounds,
                    player_state_sounds,
                    movement_sounds,
                    match_phase_sounds,
                    zone_sounds.after(toggle_mute),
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

/// Base (pre-master) volume and last applied linear gain of a playing sound,
/// so mute/volume changes only message the audio thread when gain changes meaningfully.
#[derive(Component, Clone, Copy)]
struct SfxVoice {
    base: f32,
    applied: f32,
}

#[derive(Component)]
struct ZoneDrone;

/// Currently playing gunshots, for the concurrency cap.
#[derive(Resource)]
struct GunshotVoices {
    voices: Vec<GunshotVoice>,
    seq: u32,
}

impl Default for GunshotVoices {
    fn default() -> Self {
        Self {
            voices: Vec::with_capacity(MAX_GUNSHOTS),
            seq: 0,
        }
    }
}

struct GunshotVoice {
    entity: Entity,
    volume: f32,
    started: f32,
    ends: f32,
}

enum VoiceSlot {
    Free,
    Evicted(Entity),
    Full,
}

impl GunshotVoices {
    fn prune(&mut self, now: f32) {
        self.voices.retain(|v| v.ends > now);
    }

    fn try_make_room(&mut self, now: f32, new_volume: f32) -> VoiceSlot {
        self.prune(now);
        if self.voices.len() < MAX_GUNSHOTS {
            return VoiceSlot::Free;
        }
        // Drop the quietest (fading with age) voice, or skip the new shot if it's quieter than all.
        let score = |v: &GunshotVoice| {
            let remaining = (1.0 - (now - v.started) / (v.ends - v.started).max(0.01)).clamp(0.0, 1.0);
            v.volume * remaining
        };
        let (idx, min_score) = self
            .voices
            .iter()
            .enumerate()
            .map(|(i, v)| (i, score(v)))
            .fold((0, f32::MAX), |best, cand| if cand.1 < best.1 { cand } else { best });
        if min_score >= new_volume {
            return VoiceSlot::Full;
        }
        VoiceSlot::Evicted(self.voices.swap_remove(idx).entity)
    }

    fn next_pitch(&mut self, now: f32) -> f32 {
        self.seq = self.seq.wrapping_add(1);
        1.0 + ((now * 1000.0 + self.seq as f32 * 1.73).sin() * 0.03)
    }

    fn push(&mut self, voice: GunshotVoice) {
        self.voices.push(voice);
    }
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
        let secs = samples.len() as f32 / wav::SAMPLE_RATE as f32;
        let bytes: Arc<[u8]> = wav::encode_wav(&samples, wav::SAMPLE_RATE).into();
        if let Some(dir) = &dump_dir {
            let (peak, rms) = synth::peak_rms(&samples);
            dump(dir, sfx.name(), &bytes, secs, peak, rms);
        }
        let handles = if sfx.is_shot() {
            (0..PAN_STEPS)
                .map(|i| {
                    let pan = -PAN_MAX + 2.0 * PAN_MAX * i as f32 / (PAN_STEPS - 1) as f32;
                    clips.add(SfxClip { wav: bytes.clone(), pan })
                })
                .collect()
        } else {
            vec![clips.add(SfxClip { wav: bytes, pan: 0.0 })]
        };
        table.push(handles);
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
            "audio: dumped {:<18} {secs:>5.2}s peak {peak:.3} ({:>6.1} dBFS) rms {rms:.3} ({:>6.1} dBFS) -> {}",
            name,
            20.0 * peak.log10(),
            20.0 * rms.max(1e-9).log10(),
            path.display()
        ),
        Err(e) => warn!("audio: failed to write {}: {e}", path.display()),
    }
}

#[inline]
fn should_update_volume(current: f32, target: f32) -> bool {
    (target - current).abs() > VOLUME_EPSILON || (target == 0.0 && current != 0.0)
}

/// Updates an `AudioSink` only when its linear volume changes by more than `VOLUME_EPSILON`
/// (or transitions cleanly to exact silence), avoiding unnecessary audio-thread locks and
/// ECS change detection churn.
#[inline]
fn update_sink_volume(sink: &mut Mut<AudioSink>, voice: &mut Mut<SfxVoice>, target: f32) -> bool {
    if should_update_volume(voice.applied, target) {
        sink.set_volume(Volume::Linear(target));
        voice.applied = target;
        true
    } else {
        false
    }
}

/// Spawns a one-shot (despawned when finished). Returns the entity.
fn play(commands: &mut Commands, lib: &SfxLibrary, master: &MasterVolume, sfx: Sfx, volume: f32, pan: f32, speed: f32) -> Entity {
    let initial_vol = volume * master.gain();
    let settings = PlaybackSettings::DESPAWN.with_volume(Volume::Linear(initial_vol)).with_speed(speed);
    commands
        .spawn((
            Name::new(sfx.name()),
            AudioPlayer(lib.handle(sfx, pan)),
            settings,
            SfxVoice { base: volume, applied: initial_vol },
        ))
        .id()
}

fn track_gesture(mut gesture: ResMut<UserGesture>, mouse: Res<ButtonInput<MouseButton>>, keys: Res<ButtonInput<KeyCode>>) {
    if mouse.get_just_pressed().next().is_some() || keys.get_just_pressed().next().is_some() {
        gesture.0 = true;
    }
}

#[cfg(target_arch = "wasm32")]
fn music_event(name: &str) {
    if let Some(window) = web_sys::window() && let Ok(event) = web_sys::Event::new(name) {
        let _ = window.dispatch_event(&event);
    }
}

fn toggle_mute(
    keys: Res<ButtonInput<KeyCode>>,
    mut master: ResMut<MasterVolume>,
    mut sinks: Query<(&mut AudioSink, &mut SfxVoice), Without<ZoneDrone>>,
) {
    if keys.just_pressed(KeyCode::KeyM) {
        master.muted = !master.muted;
        #[cfg(target_arch = "wasm32")]
        music_event(if master.muted { "sotd-audio-muted" } else { "sotd-audio-unmuted" });
        info!("audio: {}", if master.muted { "muted" } else { "unmuted" });
    }
    if master.is_changed() {
        let gain = master.gain();
        for (mut sink, mut voice) in &mut sinks {
            let target = voice.base * gain;
            update_sink_volume(&mut sink, &mut voice, target);
        }
    }
}

/// Reclaims finished or despawned gunshot voice slots so stale entries do not linger between fights.
fn cleanup_gunshot_voices(time: Res<Time>, entities: &Entities, mut voices: ResMut<GunshotVoices>) {
    if voices.voices.is_empty() {
        return;
    }
    let now = time.elapsed_secs();
    let is_stale = |v: &GunshotVoice| v.ends <= now || (now > v.started + 0.05 && !entities.contains(v.entity));
    if voices.voices.iter().any(is_stale) {
        voices.voices.retain(|v| !is_stale(v));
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
    if shot.weapon == sotd_shared::weapons::WeaponKind::CompoundBow { return; }
    let sfx = Sfx::shot(shot.weapon);
    let own = shot.shooter_client_id == config.client_id;
    let (volume, pan) = if own {
        (0.9, 0.0)
    } else if let Ok(cam) = camera.single() {
        let to = shot.from - cam.translation();
        let d = to.length();
        let range = SHOT_RANGE * shot_range_scale(shot.weapon);
        let vol = 0.75 * (1.0 - d / range).clamp(0.0, 1.0);
        let pan = if vol >= 0.02 && d > 0.5 { (to / d).dot(*cam.right()) * PAN_MAX } else { 0.0 };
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
    match voices.try_make_room(now, volume) {
        VoiceSlot::Full => return,
        VoiceSlot::Evicted(old) => commands.entity(old).try_despawn(),
        VoiceSlot::Free => {}
    }
    // Slight pitch variation keeps rapid/simultaneous fire from sounding robotic or comb-filtered.
    let speed = voices.next_pitch(now);
    let entity = play(&mut commands, &lib, &master, sfx, volume, pan, speed);
    let dur = lib.durations[sfx as usize] / speed;
    voices.push(GunshotVoice { entity, volume, started: now, ends: now + dur });
}

fn shot_range_scale(weapon: sotd_shared::weapons::WeaponKind) -> f32 {
    use sotd_shared::weapons::WeaponKind::*;
    match weapon {
        Pistol => 0.9,
        Smg => 0.8,
        Rifle => 1.1,
        Shotgun => 0.9,
        Sniper => 1.8,
        RailSniper | RocketLauncher => 2.2,
        HeavyShotgun => 1.4,
        TacticalDmr => 1.3,
        CompoundBow => 0.,
        IncendiaryHeavy => 1.2,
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

/// Selects the footstep clip, soft volume, and subtle pitch rate for the current speed.
/// Sprint footsteps use the shorter sprint clips with softer gain and slightly higher pitch
/// so rapid movement stays crisp and light rather than heavy or clunky.
fn footstep_params(speed: f32, parity: bool, elapsed: f32) -> (Sfx, f32, f32) {
    let sprinting = speed > SPRINT_STEP_THRESHOLD;
    let sfx = match (sprinting, parity) {
        (false, true) => Sfx::FootstepA,
        (false, false) => Sfx::FootstepB,
        (true, true) => Sfx::FootstepSprintA,
        (true, false) => Sfx::FootstepSprintB,
    };
    let jitter = (elapsed * 733.0).sin();
    if sprinting {
        let sprint_t = ((speed - SPRINT_STEP_THRESHOLD) / (SPRINT_SPEED - SPRINT_STEP_THRESHOLD)).clamp(0.0, 1.0);
        let vol = 0.22 - 0.03 * sprint_t;
        let pitch = 1.04 + jitter * 0.045;
        (sfx, vol, pitch)
    } else {
        let walk_t = (speed / WALK_SPEED).clamp(0.0, 1.0);
        let vol = 0.16 + 0.10 * walk_t;
        let pitch = 1.0 + jitter * 0.04;
        (sfx, vol, pitch)
    }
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
    if fresh || dt <= 0.0 || pos.distance_squared(t.last_pos) > 64.0 {
        *t = MoveTracker { entity: Some(entity), last_pos: pos, grounded: net.grounded, ..default() };
        return;
    }
    let dx = pos.x - t.last_pos.x;
    let dz = pos.z - t.last_pos.z;
    let horizontal = ((dx * dx + dz * dz).sqrt() / dt).min(SPRINT_SPEED * 1.25);
    t.last_pos = pos;
    t.speed += (horizontal - t.speed) * (1.0 - (-dt / 0.08).exp());

    let audible = master.gain() > 0.0;
    let active = matches!(state, PlayerState::Alive | PlayerState::Dropping);
    if !net.grounded {
        t.min_vel_y = t.min_vel_y.min(net.vel_y);
    }
    if active && net.grounded != t.grounded {
        if net.grounded {
            let impact = -t.min_vel_y;
            if audible && impact > 2.0 {
                let vol = (0.35 + impact / 25.0).min(0.9);
                play(&mut commands, &lib, &master, Sfx::Land, vol, 0.0, 1.0);
            }
            t.stride = 0.0;
        } else if audible && net.vel_y > 1.0 && state == PlayerState::Alive {
            play(&mut commands, &lib, &master, Sfx::Jump, 0.55, 0.0, 1.0);
        }
    }
    if net.grounded {
        t.min_vel_y = 0.0;
    }
    t.grounded = net.grounded;

    if state == PlayerState::Alive && net.grounded && t.speed > 1.0 {
        // Distance-based stride: cadence rises naturally with speed without rapid double-step clunks.
        let stride_len = 1.75 + 0.09 * t.speed;
        t.stride += t.speed * dt.min(0.1);
        if t.stride >= stride_len {
            t.stride = (t.stride - stride_len).min(stride_len * 0.5);
            t.step_parity = !t.step_parity;
            if audible {
                let (sfx, vol, pitch) = footstep_params(t.speed, t.step_parity, time.elapsed_secs());
                play(&mut commands, &lib, &master, sfx, vol, 0.0, pitch);
            }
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
    mut drone: Query<(Entity, Option<&mut AudioSink>, &mut SfxVoice), With<ZoneDrone>>,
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
    if (*level - target).abs() > 1e-4 {
        *level += (target - *level) * (1.0 - (-time.delta_secs() / 0.6).exp());
        if (*level - target).abs() <= 1e-4 {
            *level = target;
        }
    }

    match drone.single_mut() {
        Ok((_, Some(mut sink), mut voice)) => {
            let target_vol = (*level * voice.base * master.gain()).max(0.0);
            if should_update_volume(voice.applied, target_vol) {
                if target_vol <= 0.0 {
                    sink.set_volume(Volume::Linear(0.0));
                    sink.pause();
                    voice.applied = 0.0;
                } else {
                    let was_silent = voice.applied == 0.0;
                    sink.set_volume(Volume::Linear(target_vol));
                    if was_silent {
                        sink.play();
                    }
                    voice.applied = target_vol;
                }
            }
        }
        Ok((_, None, _)) => {} // queued, sink not created yet
        Err(QuerySingleError::NoEntities(_)) if gesture.0 && listener.is_some() => {
            let initial_vol = (*level * ZONE_WIND_GAIN * master.gain()).max(0.0);
            let mut settings = PlaybackSettings::LOOP.with_volume(Volume::Linear(initial_vol));
            settings.paused = initial_vol <= 0.0;
            commands.spawn((
                Name::new("zone_drone"),
                ZoneDrone,
                AudioPlayer(lib.handle(Sfx::ZoneDrone, 0.0)),
                settings,
                SfxVoice { base: ZONE_WIND_GAIN, applied: initial_vol },
            ));
        }
        Err(_) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sotd_shared::weapons::WeaponKind;

    #[test]
    fn volume_update_threshold_skips_tiny_changes() {
        assert!(!should_update_volume(0.0, 0.0));
        assert!(!should_update_volume(0.5, 0.5));
        assert!(!should_update_volume(0.5, 0.5 + 5e-4));
        assert!(!should_update_volume(0.5, 0.5 - 9.9e-4));
        assert!(should_update_volume(0.5, 0.5 + 1.1e-3));
        assert!(should_update_volume(0.5, 0.5 - 1.1e-3));
        // Clean transition to exact silence always updates once, then stops.
        assert!(should_update_volume(5e-4, 0.0));
        assert!(!should_update_volume(0.0, 5e-4));
    }

    #[test]
    fn gunshot_voices_prune_and_evict_quietest() {
        let mut voices = GunshotVoices::default();
        for i in 0..MAX_GUNSHOTS {
            let e = Entity::from_raw_u32(i as u32 + 1).unwrap();
            let vol = if i == 3 { 0.1 } else { 0.8 };
            voices.push(GunshotVoice { entity: e, volume: vol, started: 0.0, ends: 1.0 });
        }

        // Quieter than every active voice is rejected.
        assert!(matches!(voices.try_make_room(0.0, 0.05), VoiceSlot::Full));
        assert_eq!(voices.voices.len(), MAX_GUNSHOTS);

        // Louder incoming shot evicts the quietest voice (index 3 -> raw id 4).
        let evicted = match voices.try_make_room(0.0, 0.5) {
            VoiceSlot::Evicted(e) => e,
            _ => panic!("expected eviction"),
        };
        assert_eq!(evicted, Entity::from_raw_u32(4).unwrap());
        assert_eq!(voices.voices.len(), MAX_GUNSHOTS - 1);

        // Once time advances past `ends`, all expired voices are pruned.
        voices.prune(1.5);
        assert!(voices.voices.is_empty());
    }

    #[test]
    fn footstep_params_sprint_softer_and_higher_than_walk() {
        let (walk_sfx, walk_vol, walk_pitch) = footstep_params(WALK_SPEED, true, 0.0);
        let (sprint_sfx, sprint_vol, sprint_pitch) = footstep_params(SPRINT_SPEED, true, 0.0);
        assert_eq!(walk_sfx, Sfx::FootstepA);
        assert_eq!(sprint_sfx, Sfx::FootstepSprintA);
        assert!(walk_vol <= 0.28, "walk volume too loud: {walk_vol}");
        assert!(sprint_vol < walk_vol, "sprint vol {sprint_vol} should be softer than walk vol {walk_vol}");
        assert!(sprint_pitch > walk_pitch, "sprint pitch {sprint_pitch} should be crisper/shorter than walk {walk_pitch}");

        let (walk_b, ..) = footstep_params(WALK_SPEED, false, 0.0);
        let (sprint_b, ..) = footstep_params(SPRINT_SPEED, false, 0.0);
        assert_eq!(walk_b, Sfx::FootstepB);
        assert_eq!(sprint_b, Sfx::FootstepSprintB);
    }

    #[test]
    fn storm_volume_and_power_weapon_ranges_preserved() {
        assert_eq!(ZONE_WIND_GAIN, 0.03);
        assert_eq!(shot_range_scale(WeaponKind::RailSniper), 2.2);
        assert_eq!(shot_range_scale(WeaponKind::RocketLauncher), 2.2);
        assert_eq!(shot_range_scale(WeaponKind::HeavyShotgun), 1.4);
    }
}
