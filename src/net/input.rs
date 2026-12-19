//! Cursor lock, mouse look and gameplay keys. Movement keys are sampled into `LocalControls`
//! (read by the fixed-rate input sender); one-shot actions are sent as client events here.

use bevy::{
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll},
    prelude::*,
};
#[cfg(not(target_arch = "wasm32"))]
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
use bevy_replicon::prelude::*;
use sotd_shared::{
    consts::TICK_DT,
    draft_series::DraftBoard,
    movement::{yaw_forward, yaw_right},
    protocol::{EsportsInfo, Fire, Loadout, Pickup, Player, PlayerState, Reload, SwitchWeapon, UseMedkit},
    throwables::{GrenadeStock, ThrowGrenade},
    utility::UtilitySlot,
    weapons::WeaponKind,
};

use super::NetSystems;
use crate::common::{AimSettings, BroadcastCamera, BroadcastCameraMode, ClientConfig, LocalPlayer, LocalView, MainCamera, SpectateTarget, weapon_ads_fov, zoom_sensitivity_scale};

const MOUSE_SENSITIVITY: f32 = 0.0025;
const PITCH_MIN: f32 = -1.2;
const PITCH_MAX: f32 = 1.1;
const FREE_PITCH_LIMIT: f32 = 1.45;
const FREE_SPEED: f32 = 22.0;
const FREE_FAST_SPEED: f32 = 64.0;

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<LocalControls>()
        .insert_resource(Autoplay::from_env())
        .add_systems(Update, (cursor_lock, actions, look_and_move, broadcast_controls, maintain_spectate)
            .chain()
            .run_if(|config: Res<ClientConfig>| !config.menu)
            .in_set(NetSystems::Input));
}

/// Continuous controls sampled each frame, consumed by the 30 Hz input sender.
#[derive(Resource, Default)]
pub(super) struct LocalControls {
    pub(super) move_dir: Vec2,
    pub(super) sprint: bool,
    pub(super) jump: bool,
    /// C or either Ctrl held: slide/crouch intent, consumed by prediction.
    pub(super) slide: bool,
    pub(super) interact: bool,
    /// Seconds until the active weapon may fire again (local gate).
    fire_cooldown: f32,
    /// Pending Geiger follow-ups, tied to the slot that started the burst.
    burst_remaining: u16,
    burst_slot: u8,
    guide_open: bool,
    /// The click that locked the cursor must be released before it can fire.
    suppress_fire: bool,
    /// A reload was requested by trying to fire an empty mag (avoid spamming).
    reload_requested: bool,
}

/// Dev aid: `SOTD_AUTOPLAY=1` walks forward while turning, jumps and fires periodically
/// (native only). The cursor is not grabbed while autoplaying.
#[derive(Resource, Default)]
pub(super) struct Autoplay {
    pub(super) enabled: bool,
}

impl Autoplay {
    fn from_env() -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        let enabled = std::env::var("SOTD_AUTOPLAY").is_ok_and(|v| !v.is_empty() && v != "0");
        #[cfg(target_arch = "wasm32")]
        let enabled = false;
        if enabled {
            info!("autoplay enabled");
        }
        Self { enabled }
    }
}

/// State published by index.html. On wasm the JS side coalesces high-frequency pointermove
/// events (including unadjusted/raw movement when the browser grants it) into `dx`/`dy`.
#[derive(Clone, Copy, Default)]
struct WebMouseState {
    available: bool,
    delta: Vec2,
    fallback_available: bool,
    #[allow(dead_code)]
    lock_click: bool,
    dragging: bool,
    canvas_focused: bool,
}

#[cfg(target_arch = "wasm32")]
fn web_mouse_state(drain: bool) -> WebMouseState {
    let Some(window) = web_sys::window() else { return WebMouseState::default() };
    let Ok(mouse) = js_sys::Reflect::get(&window, &"__sotdMouse".into()) else { return WebMouseState::default() };
    if mouse.is_undefined() || mouse.is_null() {
        return WebMouseState::default();
    }
    let bool_prop = |key: &str| js_sys::Reflect::get(&mouse, &key.into()).ok().and_then(|v| v.as_bool()).unwrap_or(false);
    let number_prop = |key: &str| js_sys::Reflect::get(&mouse, &key.into()).ok().and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
    let state = WebMouseState {
        available: true,
        delta: Vec2::new(number_prop("dx"), number_prop("dy")),
        fallback_available: bool_prop("fallbackAvailable"),
        lock_click: bool_prop("lockClick"),
        dragging: bool_prop("dragging"),
        canvas_focused: bool_prop("canvasFocused"),
    };
    if drain {
        let _ = js_sys::Reflect::set(&mouse, &"dx".into(), &0.0_f64.into());
        let _ = js_sys::Reflect::set(&mouse, &"dy".into(), &0.0_f64.into());
    }
    state
}

#[cfg(not(target_arch = "wasm32"))]
fn web_mouse_state(_drain: bool) -> WebMouseState {
    WebMouseState::default()
}

fn fallback_input_active(config: &ClientConfig, mouse: WebMouseState) -> bool {
    mouse.fallback_available && mouse.canvas_focused && !config.broadcast && !config.spectate
}

#[cfg(not(target_arch = "wasm32"))]
fn set_locked(cursor: &mut CursorOptions, locked: bool) {
    cursor.grab_mode = if locked { CursorGrabMode::Locked } else { CursorGrabMode::None };
    cursor.visible = !locked;
}

/// Native: grab the cursor on click, release on Esc/defocus.
#[cfg(not(target_arch = "wasm32"))]
fn cursor_lock(
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    autoplay: Res<Autoplay>,
    config: Res<ClientConfig>,
    mut controls: ResMut<LocalControls>,
    mut view: ResMut<LocalView>,
    mut windows: Query<(&Window, &mut CursorOptions), With<PrimaryWindow>>,
    draft: Query<&DraftBoard>,
) {
    let Ok((window, mut cursor)) = windows.single_mut() else { return };
    let locked = cursor.grab_mode == CursorGrabMode::Locked;
    if config.broadcast || config.spectate || !draft.is_empty() {
        if locked || !cursor.visible {
            set_locked(&mut cursor, false);
        }
        view.cursor_locked = false;
        return;
    }
    if locked {
        if keys.just_pressed(KeyCode::Escape) || !window.focused {
            set_locked(&mut cursor, false);
        }
    } else if mouse.just_pressed(MouseButton::Left) && !autoplay.enabled {
        set_locked(&mut cursor, true);
        controls.suppress_fire = true;
    }
    let locked = cursor.grab_mode == CursorGrabMode::Locked;
    if view.cursor_locked != locked {
        view.cursor_locked = locked;
    }
}

/// Web: pointer lock is requested from index.html on canvas pointerdown (browsers require a
/// user-gesture JS call). Here we only mirror the real lock state into `view.cursor_locked`;
/// Bevy's `CursorOptions` grab mode is a no-op on wasm.
#[cfg(target_arch = "wasm32")]
fn cursor_lock(config: Res<ClientConfig>, mut controls: ResMut<LocalControls>, mut view: ResMut<LocalView>, draft: Query<&DraftBoard>) {
    controls.guide_open = web_sys::window()
        .and_then(|w| js_sys::Reflect::get(&w, &"__sotdGuideOpen".into()).ok())
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let drafting = !draft.is_empty();
    if let Some(window) = web_sys::window() {
        let _ = js_sys::Reflect::set(&window, &"__sotdDrafting".into(), &drafting.into());
    }
    let web_mouse = web_mouse_state(false);
    let document = web_sys::window().and_then(|w| w.document());
    let locked = document.as_ref().map(|d| d.pointer_lock_element().is_some()).unwrap_or(false);
    if locked && (config.broadcast || config.spectate || drafting) {
        if let Some(document) = &document {
            document.exit_pointer_lock();
        }
        view.cursor_locked = false;
        return;
    }
    if (locked && !view.cursor_locked) || web_mouse.lock_click {
        controls.suppress_fire = true;
    }
    view.cursor_locked = locked;
}

fn look_and_move(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    autoplay: Res<Autoplay>,
    settings: Res<AimSettings>,
    config: Res<ClientConfig>,
    mut controls: ResMut<LocalControls>,
    mut view: ResMut<LocalView>,
    local: Query<Option<&Loadout>, With<LocalPlayer>>,
) {
    // Drain every frame, including menu/guide/inactive frames, so stale browser movement can
    // never jump the camera when input becomes active again.
    let web_mouse = web_mouse_state(true);
    let fallback = fallback_input_active(&config, web_mouse);
    if config.broadcast || controls.guide_open || (!view.cursor_locked && !fallback && !autoplay.enabled) {
        controls.move_dir = Vec2::ZERO;
        controls.sprint = false;
        controls.jump = false;
        controls.slide = false;
        view.aiming = false;
        return;
    }
    if autoplay.enabled {
        let t = time.elapsed_secs();
        view.yaw += 0.35 * time.delta_secs();
        view.pitch = -0.1 + 0.15 * (t * 0.5).sin();
        view.aiming = (t % 8.0) > 6.0;
        controls.move_dir = Vec2::new(0.0, 1.0);
        controls.sprint = (t % 10.0) < 5.0;
        controls.jump = (t % 4.0) < 0.1;
        controls.slide = false;
        return;
    }
    view.aiming = mouse.pressed(MouseButton::Right);
    let active_weapon = local.single().ok().flatten().and_then(Loadout::active_weapon);
    let mut sens = MOUSE_SENSITIVITY * settings.sensitivity;
    if view.aiming {
        let ads_fov = weapon_ads_fov(settings.base_fov, active_weapon);
        sens *= zoom_sensitivity_scale(settings.base_fov, ads_fov);
    }
    let prefer_web = web_mouse.available && (view.cursor_locked || web_mouse.dragging);
    let delta = if prefer_web { web_mouse.delta } else { motion.delta };
    let drag_aiming = fallback && (web_mouse.dragging || mouse.pressed(MouseButton::Left));
    if view.cursor_locked || drag_aiming {
        // Rotation is a direct, unsmoothed input mapping. The optional web accumulator is
        // already high-frequency/raw mouse data; no acceleration or easing is applied here.
        view.yaw = (view.yaw - delta.x * sens).rem_euclid(std::f32::consts::TAU);
        let y_sign = if settings.invert_y { -1.0 } else { 1.0 };
        view.pitch = (view.pitch - delta.y * sens * y_sign).clamp(PITCH_MIN, PITCH_MAX);
    }

    let axis = |pos: KeyCode, neg: KeyCode| keys.pressed(pos) as i32 as f32 - keys.pressed(neg) as i32 as f32;
    controls.move_dir = Vec2::new(axis(KeyCode::KeyD, KeyCode::KeyA), axis(KeyCode::KeyW, KeyCode::KeyS)).normalize_or_zero();
    // Sprint stays active while aiming or reloading so players can reload and scope on the move.
    controls.sprint = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    controls.jump = keys.pressed(KeyCode::Space);
    controls.slide = keys.pressed(KeyCode::KeyC) || keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight);
}

/// Sample lock loss before any pending shot. `suppress_fire` consumes the lock click.
fn actions(
    mut commands: Commands,
    time: Res<Time>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    scroll: Res<AccumulatedMouseScroll>,
    autoplay: Res<Autoplay>,
    config: Res<ClientConfig>,
    mut controls: ResMut<LocalControls>,
    mut view: ResMut<LocalView>,
    mut spectate: ResMut<SpectateTarget>,
    mut local: Query<(Entity, &PlayerState, Option<&Loadout>, Option<&mut GrenadeStock>, Option<&UtilitySlot>), With<LocalPlayer>>,
    players: Query<(Entity, &PlayerState), With<Player>>,
    camera: Query<&GlobalTransform, With<MainCamera>>,
    esports_info: Query<(), With<EsportsInfo>>,
) {
    controls.interact = keys.pressed(KeyCode::KeyE) && !config.broadcast;
    let fallback = fallback_input_active(&config, web_mouse_state(false));
    controls.fire_cooldown = (controls.fire_cooldown - time.delta_secs()).max(-1.0);
    if controls.guide_open || config.broadcast {
        controls.burst_remaining = 0;
        controls.suppress_fire = true;
        controls.reload_requested = false;
        return;
    }
    if !mouse.pressed(MouseButton::Left) && !mouse.just_pressed(MouseButton::Left) {
        controls.suppress_fire = false;
    }
    let Ok((local_entity, &state, loadout, mut stock, utility_slot)) = local.single_mut() else {
        controls.burst_remaining = 0;
        return;
    };
    if state != PlayerState::Alive || loadout.is_none() || (!view.cursor_locked && !fallback && !autoplay.enabled) {
        controls.burst_remaining = 0;
    }
    // Spectators may cycle targets with LMB even without pointer lock. In normal gameplay the
    // pointer-lock fallback also counts as active once its canvas click focused the game.
    let active = view.cursor_locked
        || fallback
        || autoplay.enabled
        || matches!(state, PlayerState::Dead | PlayerState::Spectating);
    if !active {
        return;
    }

    if keys.just_pressed(KeyCode::KeyQ) {
        view.shoulder = -view.shoulder;
    }
    if keys.just_pressed(KeyCode::KeyV) {
        view.first_person = !view.first_person;
    }

    if matches!(state, PlayerState::Dead | PlayerState::Spectating) {
        if mouse.just_pressed(MouseButton::Left) {
            let mut alive: Vec<Entity> =
                players.iter().filter(|(e, s)| *e != local_entity && matches!(**s, PlayerState::Alive | PlayerState::Dropping | PlayerState::Downed)).map(|(e, _)| e).collect();
            alive.sort();
            if !alive.is_empty() {
                let next = match spectate.0.and_then(|cur| alive.iter().position(|e| *e == cur)) {
                    Some(i) => alive[(i + 1) % alive.len()],
                    None => alive[0],
                };
                spectate.0 = Some(next);
            }
        }
        return;
    }
    if state != PlayerState::Alive {
        return;
    }
    let Some(loadout) = loadout else { return };
    let reload = keys.just_pressed(KeyCode::KeyR);
    let switch = if scroll.delta.y.abs() > 0.0 {
        Some(1 - (loadout.active & 1))
    } else if keys.just_pressed(KeyCode::Digit2) {
        Some(1)
    } else if keys.just_pressed(KeyCode::Digit1) {
        Some(0)
    } else {
        None
    };
    let weapon = loadout.active_weapon();
    let mag = loadout.mags[loadout.active as usize & 1];
    if reload || switch.is_some() || loadout.reloading || mag == 0 || weapon != Some(WeaponKind::Rifle) || loadout.active != controls.burst_slot {
        controls.burst_remaining = 0;
    }

    // Fire.
    let t = time.elapsed_secs();
    let (held, fresh) = if autoplay.enabled {
        let burst = (t % 3.0) < 0.6;
        (burst, burst)
    } else {
        (mouse.pressed(MouseButton::Left), mouse.just_pressed(MouseButton::Left))
    };
    if let Some(weapon) = weapon {
        let stats = weapon.stats_for_mode(!esports_info.is_empty());
        let trigger = if stats.auto { held } else { fresh };
        let want = !controls.suppress_fire && !reload && switch.is_none() && (trigger || controls.burst_remaining > 0);
        if mag > 0 || loadout.reloading {
            controls.reload_requested = false;
        }
        if want && controls.fire_cooldown <= 0.0 && !loadout.reloading {
            if mag == 0 {
                if !weapon.limited() && !controls.reload_requested && loadout.reserve > 0 {
                    commands.client_trigger(Reload);
                    controls.reload_requested = true;
                }
            } else if let Ok(cam) = camera.single() {
                let origin = cam.translation();
                let dir = cam.forward().as_vec3();
                commands.client_trigger(Fire { origin, dir });
                let recoil = match weapon {
                    WeaponKind::Smg => 0.0045,
                    WeaponKind::Pistol => 0.008,
                    WeaponKind::Rifle => 0.007,
                    WeaponKind::Shotgun => 0.020,
                    WeaponKind::Sniper => 0.030,
                    WeaponKind::HeavyShotgun => 0.026,
                    WeaponKind::RailSniper => 0.040,
                    WeaponKind::RocketLauncher => 0.018,
                    _ => 0.010,
                };
                view.pitch = (view.pitch + recoil).clamp(PITCH_MIN, PITCH_MAX);
                if weapon == WeaponKind::Rifle {
                    // Each round is a separate server-validated request. Don't queue
                    // more than the known mag or extend a burst with another click.
                    let rounds = if controls.burst_remaining == 0 { 3 } else { controls.burst_remaining };
                    controls.burst_remaining = rounds.min(mag) - 1;
                    controls.burst_slot = loadout.active;
                    // Round up: 120 ms is four server ticks, not three.
                    controls.fire_cooldown = (stats.fire_interval / TICK_DT).ceil() * TICK_DT;
                } else {
                    controls.fire_cooldown = stats.fire_interval;
                }
            }
        }
    }

    if reload {
        commands.client_trigger(Reload);
    }
    if keys.just_pressed(KeyCode::KeyE) {
        commands.client_trigger(Pickup);
    }
    if keys.just_pressed(KeyCode::KeyH) {
        commands.client_trigger(UseMedkit);
    }
    if keys.just_pressed(KeyCode::KeyX) {
        if let Some(ref mut s) = stock {
            s.cycle_next();
        }
    }
    let has_tactical = !esports_info.is_empty() && utility_slot.is_some();
    let throw_key = keys.just_pressed(KeyCode::KeyT)
        || keys.just_pressed(KeyCode::Digit3)
        || (!has_tactical && keys.just_pressed(KeyCode::KeyG));
    if has_tactical && keys.just_pressed(KeyCode::KeyG) {
        commands.client_trigger(sotd_shared::utility::TacticalAction);
    }
    if throw_key {
        let kind = stock.as_deref().map_or(sotd_shared::throwables::ThrowableKind::Frag, |s| s.selected);
        let has_ammo = stock.as_deref().map_or(true, |s| s.count(kind) > 0);
        if has_ammo && let Ok(cam) = camera.single() {
            commands.client_trigger(ThrowGrenade {
                origin: cam.translation(),
                dir: cam.forward().as_vec3(),
                kind,
            });
        }
    }
    if let Some(slot) = switch {
        commands.client_trigger(SwitchWeapon(slot));
    }
}

/// Broadcast caster controls: stable target selection plus free-fly movement. Unlike normal
/// spectator input this never depends on pointer lock; free-camera look is RMB-drag only.
#[allow(clippy::too_many_arguments)]
fn broadcast_controls(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    config: Res<ClientConfig>,
    controls: Res<LocalControls>,
    mut caster: ResMut<BroadcastCamera>,
    mut spectate: ResMut<SpectateTarget>,
    players: Query<(Entity, &Player, &PlayerState)>,
    camera: Query<&Transform, With<MainCamera>>,
) {
    if !config.broadcast || controls.guide_open {
        return;
    }

    if keys.just_pressed(KeyCode::KeyF) {
        if caster.mode == BroadcastCameraMode::Free {
            caster.mode = BroadcastCameraMode::Follow;
        } else {
            if let Ok(cam) = camera.single() {
                let forward = cam.forward().as_vec3();
                caster.pos = cam.translation;
                caster.yaw = (-forward.x).atan2(-forward.z);
                caster.pitch = forward.y.clamp(-1.0, 1.0).asin();
            }
            caster.mode = BroadcastCameraMode::Free;
        }
    }
    if keys.just_pressed(KeyCode::KeyO) {
        caster.mode = if caster.mode == BroadcastCameraMode::Overview {
            BroadcastCameraMode::Follow
        } else {
            BroadcastCameraMode::Overview
        };
    }

    if caster.mode == BroadcastCameraMode::Free {
        if mouse.pressed(MouseButton::Right) {
            let delta = motion.delta;
            caster.yaw = (caster.yaw - delta.x * MOUSE_SENSITIVITY).rem_euclid(std::f32::consts::TAU);
            caster.pitch = (caster.pitch - delta.y * MOUSE_SENSITIVITY).clamp(-FREE_PITCH_LIMIT, FREE_PITCH_LIMIT);
        }
        let axis = |pos: KeyCode, neg: KeyCode| keys.pressed(pos) as i32 as f32 - keys.pressed(neg) as i32 as f32;
        let horizontal = axis(KeyCode::KeyD, KeyCode::KeyA);
        let forward_axis = axis(KeyCode::KeyW, KeyCode::KeyS);
        let down = keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight);
        let up = keys.pressed(KeyCode::Space) as i32 as f32 - down as i32 as f32;
        // WASD stays in the horizontal plane; pitch is only for RMB-drag look direction.
        let wish = yaw_forward(caster.yaw) * forward_axis + yaw_right(caster.yaw) * horizontal + Vec3::Y * up;
        if wish.length_squared() > 0.0 {
            let speed = if keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight) { FREE_FAST_SPEED } else { FREE_SPEED };
            caster.pos += wish.normalize() * speed * time.delta_secs();
        }
    }

    let digit = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
        KeyCode::Digit8,
        KeyCode::Digit9,
    ]
    .iter()
    .position(|key| keys.just_pressed(*key));
    let cycle_step = if keys.just_pressed(KeyCode::BracketRight) {
        1
    } else if keys.just_pressed(KeyCode::BracketLeft) {
        -1
    } else {
        0
    };
    if digit.is_none() && cycle_step == 0 {
        return;
    }

    // Entity ids depend on replication order, so caster hotkeys use a deterministic
    // client_id/name ordering instead. Dropping players are still match-alive.
    let mut alive: Vec<(Entity, u64, &str)> = players
        .iter()
        .filter(|(_, _, state)| matches!(state, PlayerState::Alive | PlayerState::Dropping | PlayerState::Downed))
        .map(|(entity, player, _)| (entity, player.client_id, player.name.as_str()))
        .collect();
    alive.sort_by(|a, b| (a.1, a.2).cmp(&(b.1, b.2)));
    if alive.is_empty() {
        return;
    }

    let next = if let Some(index) = digit {
        alive.get(index).map(|(entity, _, _)| *entity)
    } else {
        let len = alive.len() as isize;
        let current = spectate.0.and_then(|target| alive.iter().position(|(entity, _, _)| *entity == target)).map(|i| i as isize);
        let index = match current {
            Some(i) => (i + cycle_step).rem_euclid(len),
            None if cycle_step < 0 => len - 1,
            None => 0,
        };
        alive.get(index as usize).map(|(entity, _, _)| *entity)
    };
    if let Some(entity) = next {
        spectate.0 = Some(entity);
        caster.mode = BroadcastCameraMode::Follow;
    }
}

/// While dead/spectating keep `SpectateTarget` on an alive player; clear it otherwise.
fn maintain_spectate(
    mut spectate: ResMut<SpectateTarget>,
    config: Res<ClientConfig>,
    local: Query<(Entity, &PlayerState), With<LocalPlayer>>,
    players: Query<(Entity, &Player, &PlayerState), With<Player>>,
) {
    if config.broadcast {
        let valid = spectate.0.is_some_and(|e| players.get(e).is_ok_and(|(_, _, s)| matches!(*s, PlayerState::Alive | PlayerState::Dropping | PlayerState::Downed)));
        if !valid {
            let mut alive: Vec<(Entity, u64, &str)> = players
                .iter()
                .filter(|(_, _, state)| matches!(*state, PlayerState::Alive | PlayerState::Dropping | PlayerState::Downed))
                .map(|(entity, player, _)| (entity, player.client_id, player.name.as_str()))
                .collect();
            alive.sort_by(|a, b| (a.1, a.2).cmp(&(b.1, b.2)));
            let next = alive.first().map(|(entity, _, _)| *entity);
            if spectate.0 != next {
                spectate.0 = next;
            }
        }
        return;
    }

    let spectating = local.single().ok().filter(|(_, s)| matches!(s, PlayerState::Dead | PlayerState::Spectating));
    let Some((local_entity, _)) = spectating else {
        if spectate.0.is_some() {
            spectate.0 = None;
        }
        return;
    };
    let valid = spectate.0.is_some_and(|e| players.get(e).is_ok_and(|(_, _, s)| matches!(*s, PlayerState::Alive | PlayerState::Dropping | PlayerState::Downed)));
    if !valid {
        let next = players.iter().filter(|(e, _, s)| *e != local_entity && matches!(**s, PlayerState::Alive | PlayerState::Dropping | PlayerState::Downed)).map(|(e, _, _)| e).min();
        if spectate.0 != next {
            spectate.0 = next;
        }
    }
}
