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
    protocol::{Fire, Loadout, Pickup, Player, PlayerState, Reload, SwitchWeapon, UseMedkit},
};

use super::NetSystems;
use crate::common::{LocalPlayer, LocalView, MainCamera, SpectateTarget};

const MOUSE_SENSITIVITY: f32 = 0.0025;
const AIM_SENSITIVITY_MULT: f32 = 0.5;
const PITCH_MIN: f32 = -1.2;
const PITCH_MAX: f32 = 1.1;

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<LocalControls>()
        .insert_resource(Autoplay::from_env())
        .add_systems(Update, (actions, cursor_lock, look_and_move, maintain_spectate).chain().in_set(NetSystems::Input));
}

/// Continuous controls sampled each frame, consumed by the 30 Hz input sender.
#[derive(Resource, Default)]
pub(super) struct LocalControls {
    pub(super) move_dir: Vec2,
    pub(super) sprint: bool,
    pub(super) jump: bool,
    /// Seconds until the active weapon may fire again (local gate).
    fire_cooldown: f32,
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
    mut controls: ResMut<LocalControls>,
    mut view: ResMut<LocalView>,
    mut windows: Query<(&Window, &mut CursorOptions), With<PrimaryWindow>>,
) {
    let Ok((window, mut cursor)) = windows.single_mut() else { return };
    let locked = cursor.grab_mode == CursorGrabMode::Locked;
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

/// Web: pointer lock is requested from index.html on canvas mousedown (browsers require a
/// user-gesture JS call). Here we only mirror the real lock state into `view.cursor_locked`;
/// Bevy's `CursorOptions` grab mode is a no-op on wasm.
#[cfg(target_arch = "wasm32")]
fn cursor_lock(mut controls: ResMut<LocalControls>, mut view: ResMut<LocalView>) {
    let locked = web_sys::window()
        .and_then(|w| w.document())
        .map(|d| d.pointer_lock_element().is_some())
        .unwrap_or(false);
    if locked && !view.cursor_locked {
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
    mut controls: ResMut<LocalControls>,
    mut view: ResMut<LocalView>,
) {
    if autoplay.enabled {
        let t = time.elapsed_secs();
        view.yaw += 0.35 * time.delta_secs();
        view.pitch = -0.1 + 0.15 * (t * 0.5).sin();
        view.aiming = (t % 8.0) > 6.0;
        controls.move_dir = Vec2::new(0.0, 1.0);
        controls.sprint = (t % 10.0) < 5.0;
        controls.jump = (t % 4.0) < 0.1;
        return;
    }
    if !view.cursor_locked {
        controls.move_dir = Vec2::ZERO;
        controls.sprint = false;
        controls.jump = false;
        view.aiming = false;
        return;
    }
    view.aiming = mouse.pressed(MouseButton::Right);
    let sens = MOUSE_SENSITIVITY * if view.aiming { AIM_SENSITIVITY_MULT } else { 1.0 };
    let delta = motion.delta;
    view.yaw = (view.yaw - delta.x * sens).rem_euclid(std::f32::consts::TAU);
    view.pitch = (view.pitch - delta.y * sens).clamp(PITCH_MIN, PITCH_MAX);

    let axis = |pos: KeyCode, neg: KeyCode| keys.pressed(pos) as i32 as f32 - keys.pressed(neg) as i32 as f32;
    controls.move_dir = Vec2::new(axis(KeyCode::KeyD, KeyCode::KeyA), axis(KeyCode::KeyW, KeyCode::KeyS)).normalize_or_zero();
    controls.sprint = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    controls.jump = keys.pressed(KeyCode::Space);
}

/// One-shot actions. Runs before `cursor_lock`, so the click that locks the cursor doesn't fire.
fn actions(
    mut commands: Commands,
    time: Res<Time>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    scroll: Res<AccumulatedMouseScroll>,
    autoplay: Res<Autoplay>,
    mut controls: ResMut<LocalControls>,
    mut view: ResMut<LocalView>,
    mut spectate: ResMut<SpectateTarget>,
    local: Query<(Entity, &PlayerState, Option<&Loadout>), With<LocalPlayer>>,
    players: Query<(Entity, &PlayerState), With<Player>>,
    camera: Query<&GlobalTransform, With<MainCamera>>,
) {
    controls.fire_cooldown = (controls.fire_cooldown - time.delta_secs()).max(-1.0);
    if !mouse.pressed(MouseButton::Left) {
        controls.suppress_fire = false;
    }
    let Ok((local_entity, &state, loadout)) = local.single() else { return };
    // Spectators may cycle targets with LMB even without pointer lock.
    let active = view.cursor_locked
        || autoplay.enabled
        || matches!(state, PlayerState::Dead | PlayerState::Spectating);
    if !active {
        return;
    }

    if keys.just_pressed(KeyCode::KeyQ) {
        view.shoulder = -view.shoulder;
    }

    if matches!(state, PlayerState::Dead | PlayerState::Spectating) {
        if mouse.just_pressed(MouseButton::Left) && !controls.suppress_fire {
            let mut alive: Vec<Entity> =
                players.iter().filter(|(e, s)| *e != local_entity && matches!(**s, PlayerState::Alive | PlayerState::Dropping)).map(|(e, _)| e).collect();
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

    // Fire.
    let t = time.elapsed_secs();
    let (held, fresh) = if autoplay.enabled {
        let burst = (t % 3.0) < 0.6;
        (burst, burst)
    } else {
        (mouse.pressed(MouseButton::Left), mouse.just_pressed(MouseButton::Left))
    };
    if let Some(weapon) = loadout.active_weapon() {
        let stats = weapon.stats();
        let want = !controls.suppress_fire && if stats.auto { held } else { fresh };
        let mag = loadout.mags[loadout.active as usize & 1];
        if mag > 0 || loadout.reloading {
            controls.reload_requested = false;
        }
        if want && controls.fire_cooldown <= 0.0 && !loadout.reloading {
            if mag == 0 {
                if !controls.reload_requested && loadout.reserve > 0 {
                    commands.client_trigger(Reload);
                    controls.reload_requested = true;
                }
            } else if let Ok(cam) = camera.single() {
                let origin = cam.translation();
                let dir = cam.forward().as_vec3();
                commands.client_trigger(Fire { origin, dir });
                controls.fire_cooldown = stats.fire_interval;
            }
        }
    }

    if keys.just_pressed(KeyCode::KeyR) {
        commands.client_trigger(Reload);
    }
    if keys.just_pressed(KeyCode::KeyE) {
        commands.client_trigger(Pickup);
    }
    if keys.just_pressed(KeyCode::KeyH) {
        commands.client_trigger(UseMedkit);
    }
    if keys.just_pressed(KeyCode::Digit1) {
        commands.client_trigger(SwitchWeapon(0));
    }
    if keys.just_pressed(KeyCode::Digit2) {
        commands.client_trigger(SwitchWeapon(1));
    }
    if scroll.delta.y.abs() > 0.0 {
        commands.client_trigger(SwitchWeapon(1 - (loadout.active & 1)));
    }
}

/// While dead/spectating keep `SpectateTarget` on an alive player; clear it otherwise.
fn maintain_spectate(
    mut spectate: ResMut<SpectateTarget>,
    local: Query<(Entity, &PlayerState), With<LocalPlayer>>,
    players: Query<(Entity, &PlayerState), With<Player>>,
) {
    let spectating = local.single().ok().filter(|(_, s)| matches!(s, PlayerState::Dead | PlayerState::Spectating));
    let Some((local_entity, _)) = spectating else {
        if spectate.0.is_some() {
            spectate.0 = None;
        }
        return;
    };
    let valid = spectate.0.is_some_and(|e| players.get(e).is_ok_and(|(_, s)| matches!(*s, PlayerState::Alive | PlayerState::Dropping)));
    if !valid {
        let next = players.iter().filter(|(e, s)| *e != local_entity && matches!(**s, PlayerState::Alive | PlayerState::Dropping)).map(|(e, _)| e).min();
        if spectate.0 != next {
            spectate.0 = next;
        }
    }
}
