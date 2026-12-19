//! First-person view-model weapon: the procedural armory model parented to `MainCamera`,
//! with spring recoil on own shots, a reload dip and a client-local inspect animation.
//!
//! Inspect key: **F** (when not a broadcast client, where F toggles the caster free-cam),
//! or **E** when no loot is in pickup range (`NearbyLoot` is empty), so interact is never
//! disturbed — inspect consumes no input and is purely visual.

use bevy::prelude::*;
use sotd_shared::protocol::{Loadout, PlayerState, ShotFired};
use sotd_shared::weapons::WeaponKind;

use super::armory;
use super::kit::RenderKit;
use crate::common::{ClientConfig, LocalPlayer, LocalView, MainCamera, NearbyLoot};

/// Rest pose of the view-model in camera space (x right, y up, -z forward).
const BASE_POS: Vec3 = Vec3::new(0.15, -0.17, -0.36);
/// Pose while aiming down sights: centred under the eye.
const AIM_POS: Vec3 = Vec3::new(0.0, -0.115, -0.30);
const BASE_SCALE: f32 = 0.65;
/// Small toe-in so the muzzle points roughly at screen centre.
const BASE_YAW: f32 = 0.045;
const INSPECT_TIME: f32 = 2.4;
/// Recoil spring stiffness / damping (critically-ish damped for a snappy return).
const SPRING_K: f32 = 220.0;
const SPRING_C: f32 = 15.0;

#[derive(Resource, Default)]
pub(super) struct Viewmodel {
    weapon: Option<WeaponKind>,
    root: Option<Entity>,
    /// Backward kick displacement (metres, +z towards the eye) and velocity.
    kick: f32,
    kick_vel: f32,
    /// Upward muzzle rotation (radians) and velocity.
    rise: f32,
    rise_vel: f32,
    /// Smoothed 0..1 blends for aiming and reloading.
    aim: f32,
    reload: f32,
    /// Inspect animation clock; `None` = idle.
    inspect: Option<f32>,
}

fn kick_strength(kind: WeaponKind) -> f32 {
    use WeaponKind::*;
    match kind {
        Pistol => 0.55,
        Smg => 0.32,
        Rifle => 0.6,
        Shotgun => 1.25,
        HeavyShotgun => 1.45,
        Sniper => 1.35,
        RailSniper => 1.8,
        RocketLauncher => 1.5,
        TacticalDmr => 0.85,
        CompoundBow => 0.5,
        IncendiaryHeavy => 0.45,
    }
}

/// Own shots kick the view-model back/up and cancel any inspect in progress.
pub fn on_own_shot(shot: On<ShotFired>, config: Res<ClientConfig>, mut vm: ResMut<Viewmodel>) {
    let s = *shot.event();
    if s.shooter_client_id != config.client_id {
        return;
    }
    let strength = kick_strength(s.weapon);
    vm.kick_vel += 1.6 * strength;
    vm.rise_vel += 3.2 * strength;
    vm.inspect = None;
}

#[allow(clippy::too_many_arguments)]
pub fn update_viewmodel(
    mut commands: Commands,
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    config: Res<ClientConfig>,
    view: Res<LocalView>,
    nearby: Res<NearbyLoot>,
    kit: Res<RenderKit>,
    mut vm: ResMut<Viewmodel>,
    camera: Query<Entity, With<MainCamera>>,
    local: Query<(&Loadout, &PlayerState), With<LocalPlayer>>,
    mut roots: Query<&mut Transform, Without<MainCamera>>,
    mut vis: Query<&mut Visibility>,
) {
    let dt = time.delta_secs();
    let Ok(cam) = camera.single() else {
        return;
    };
    let Ok((loadout, state)) = local.single() else {
        // No local player (menu/orbit/spectating): drop any view-model.
        if let Some(root) = vm.root.take() {
            commands.entity(root).despawn();
            vm.weapon = None;
            vm.inspect = None;
        }
        return;
    };
    let alive = matches!(*state, PlayerState::Alive | PlayerState::Downed);
    let weapon = loadout.active_weapon();

    // (Re)spawn the view-model when the active weapon changes.
    if weapon != vm.weapon {
        if let Some(old) = vm.root.take() {
            commands.entity(old).despawn();
        }
        vm.weapon = weapon;
        vm.inspect = None;
        if let Some(kind) = weapon {
            let root = armory::spawn(&mut commands, &kit, cam, kind, viewmodel_pose(BASE_POS, Quat::from_rotation_y(BASE_YAW)));
            commands.entity(root).insert(Name::new("Viewmodel"));
            vm.root = Some(root);
        }
    }
    let Some(root) = vm.root else {
        return;
    };

    // Visible only in first person while alive; hidden when scoped in with a long-range
    // optic because the scope overlay owns the whole screen.
    let scoped = view.aiming && matches!(weapon, Some(WeaponKind::Sniper | WeaponKind::RailSniper));
    let visible = alive && view.first_person && !scoped;
    if let Ok(mut v) = vis.get_mut(root) {
        v.set_if_neq(if visible { Visibility::Inherited } else { Visibility::Hidden });
    }
    if !visible {
        vm.inspect = None;
        return;
    }
    if dt <= 0.0 {
        return;
    }

    // --- inspect trigger ---------------------------------------------------
    let inspect_key = keys.just_pressed(KeyCode::KeyF) && !config.broadcast;
    let interact_free = keys.just_pressed(KeyCode::KeyE) && nearby.0.is_none() && !config.broadcast;
    if (inspect_key || interact_free) && vm.inspect.is_none() && !view.aiming {
        vm.inspect = Some(0.0);
    }
    // Aiming cancels the inspect.
    if view.aiming {
        vm.inspect = None;
    }

    // --- smoothed blends ---------------------------------------------------
    let blend = |cur: f32, target: f32| cur + (target - cur) * (1.0 - (-10.0 * dt).exp());
    vm.aim = blend(vm.aim, if view.aiming { 1.0 } else { 0.0 });
    vm.reload = blend(vm.reload, if loadout.reloading { 1.0 } else { 0.0 });

    // --- recoil spring -----------------------------------------------------
    fn spring_step(x: f32, v: f32, dt: f32) -> (f32, f32) {
        let acc = -SPRING_K * x - SPRING_C * v;
        let v = v + acc * dt;
        let x = x + v * dt;
        if x.abs() < 1e-5 && v.abs() < 1e-4 { (0.0, 0.0) } else { (x, v) }
    }
    {
        let vm = &mut *vm;
        let (k, kv) = spring_step(vm.kick, vm.kick_vel, dt);
        vm.kick = k;
        vm.kick_vel = kv;
        let (r, rv) = spring_step(vm.rise, vm.rise_vel, dt);
        vm.rise = r;
        vm.rise_vel = rv;
    }
    let kick = vm.kick.clamp(-0.05, 0.12);
    let rise = vm.rise.clamp(-0.2, 0.5);

    // --- pose composition --------------------------------------------------
    let mut pos = BASE_POS.lerp(AIM_POS, vm.aim);
    // Recoil: backwards (+z) and slightly up.
    pos.z += kick;
    pos.y += kick * 0.25;
    // Reload dip: sink and roll the weapon while the mag is out.
    pos.y -= 0.075 * vm.reload;
    pos.z += 0.02 * vm.reload;
    let mut rot = Quat::from_rotation_y(BASE_YAW * (1.0 - vm.aim));
    rot = Quat::from_rotation_x(-rise) * rot;
    rot = rot * Quat::from_rotation_z(0.22 * vm.reload) * Quat::from_rotation_x(0.3 * vm.reload);

    // Inspect: canned figure — raise, roll inward to show the receiver, then flip back.
    if let Some(t) = vm.inspect.as_mut() {
        *t += dt;
        let u = *t / INSPECT_TIME;
        if u >= 1.0 {
            vm.inspect = None;
        } else {
            // Two smooth lobes: inspect the left side, then the top/muzzle.
            let lobe = |center: f32, width: f32| {
                let d = ((u - center) / width).clamp(-1.0, 1.0);
                (1.0 - d * d).max(0.0)
            };
            let a = lobe(0.32, 0.34);
            let b = lobe(0.78, 0.30);
            pos.y += 0.05 * a + 0.03 * b;
            pos.x -= 0.06 * a;
            rot = rot
                * Quat::from_rotation_z(0.9 * a)
                * Quat::from_rotation_y(-0.55 * a + 0.35 * b)
                * Quat::from_rotation_x(-0.25 * b);
        }
    }

    if let Ok(mut tr) = roots.get_mut(root) {
        *tr = viewmodel_pose(pos, rot);
    }
}

fn viewmodel_pose(pos: Vec3, rot: Quat) -> Transform {
    Transform::from_translation(pos).with_rotation(rot).with_scale(Vec3::splat(BASE_SCALE))
}
