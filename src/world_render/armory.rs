//! Shared held and pickup models. Origin at the grip's top, muzzle towards -Z.

use bevy::prelude::*;
use sotd_shared::weapons::WeaponKind;

use super::kit::{RenderKit, weapon_index};

pub(super) fn spawn(commands: &mut Commands, kit: &RenderKit, parent: Entity, kind: WeaponKind, pose: Transform) -> Entity {
    use WeaponKind::*;
    let name = kind.name();
    let root = commands.spawn((Name::new(name), pose, Visibility::Inherited, ChildOf(parent))).id();
    let steel = &kit.gunmetal;
    let wood = &kit.walnut;
    let accent = &kit.weapon_accent[weapon_index(kind)];

    // Profile coordinates: height and forward distance, in metres.
    let block = |mat: &Handle<StandardMaterial>, y, forward: f32, width, height, length, pitch| {
        let tr = Transform::from_xyz(0.0, y, -forward)
            .with_scale(Vec3::new(width, height, length))
            .with_rotation(Quat::from_rotation_x(pitch));
        (Mesh3d(kit.cube.clone()), MeshMaterial3d(mat.clone()), tr, ChildOf(root))
    };
    let pipe = |mat: &Handle<StandardMaterial>, y, start: f32, end: f32, radius| {
        // RenderKit cylinders begin at y=0, rather than being centred.
        let tr = Transform::from_xyz(0.0, y, -start)
            .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2))
            .with_scale(Vec3::new(radius, end - start, radius));
        (Mesh3d(kit.cylinder.clone()), MeshMaterial3d(mat.clone()), tr, ChildOf(root))
    };

    let trim = if matches!(kind, Smg | Rifle) { steel } else { wood };
    commands.spawn(block(trim, -0.085, -0.025, 0.078, 0.19, 0.095, 0.30));
    if matches!(kind, Shotgun | Rifle | Sniper | RailSniper | HeavyShotgun | TacticalDmr | IncendiaryHeavy) {
        commands.spawn(block(trim, -0.015, -0.16, 0.092, 0.12, 0.32, 0.21));
        commands.spawn(block(steel, -0.045, -0.32, 0.10, 0.16, 0.035, 0.0));
        commands.spawn(block(steel, 0.025, 0.12, 0.105, 0.13, 0.34, 0.0));
        commands.spawn(block(accent, 0.025, 0.25, 0.113, 0.14, 0.045, 0.0));
    }
    match kind {
        CompoundBow => {
            commands.spawn(block(wood, 0., 0.14, 0.07, 0.7, 0.065, 0.));
            commands.spawn(block(accent, 0.35, 0.20, 0.08, 0.22, 0.055, -0.5));
            commands.spawn(block(accent, -0.35, 0.20, 0.08, 0.22, 0.055, 0.5));
            commands.spawn(block(steel, 0., 0.30, 0.012, 0.85, 0.012, 0.));
        }
        Pistol => {
            commands.spawn(block(steel, 0.035, 0.06, 0.082, 0.11, 0.22, 0.0));
            commands.spawn(pipe(accent, 0.025, 0.04, 0.155, 0.077));
            commands.spawn(pipe(steel, 0.055, 0.14, 0.29, 0.043));
            commands.spawn(block(accent, 0.105, 0.26, 0.025, 0.035, 0.035, 0.0));
        }
        Smg => {
            commands.spawn(block(steel, 0.03, 0.095, 0.11, 0.14, 0.39, 0.0));
            commands.spawn(block(accent, 0.105, 0.09, 0.075, 0.03, 0.27, 0.0));
            commands.spawn(block(steel, -0.155, 0.18, 0.075, 0.27, 0.08, 0.0));
            commands.spawn(pipe(steel, 0.045, 0.28, 0.48, 0.058));
            commands.spawn(pipe(accent, 0.045, 0.32, 0.36, 0.062));
        }
        RocketLauncher => {
            commands.spawn(pipe(steel, 0.1,-0.31,0.67,0.12));
            commands.spawn(pipe(accent, 0.1,0.56,0.7,0.135));
            commands.spawn(block(steel,0.25,0.12,0.06,0.14,0.09,0.0));
        }
        Shotgun | HeavyShotgun => {
            commands.spawn(pipe(steel, 0.055, 0.28, 0.78, 0.043));
            commands.spawn(pipe(steel, -0.025, 0.28, 0.69, 0.032));
            commands.spawn(block(wood, -0.045, 0.46, 0.12, 0.095, 0.23, 0.0));
            for forward in [0.39, 0.46, 0.53] {
                commands.spawn(block(steel, -0.045, forward, 0.13, 0.105, 0.018, 0.0));
            }
            commands.spawn(pipe(accent, 0.055, 0.71, 0.74, 0.049));
            if kind == HeavyShotgun {
                commands.spawn(block(accent, 0.045, 0.54, 0.16, 0.15, 0.31, 0.0));
                commands.spawn(pipe(steel, 0.055, 0.69, 0.82, 0.08));
            }
        }
        Rifle | IncendiaryHeavy => {
            commands.spawn(block(steel, -0.13, 0.19, 0.088, 0.23, 0.12, -0.24));
            commands.spawn(block(accent, -0.22, 0.212, 0.095, 0.04, 0.13, -0.24));
            commands.spawn(pipe(steel, 0.04, 0.28, 0.65, 0.035));
            commands.spawn(pipe(accent, 0.04, 0.29, 0.49, 0.063));
            for start in [0.32, 0.40, 0.47] {
                commands.spawn(pipe(steel, 0.04, start, start + 0.034, 0.07));
            }
            commands.spawn(block(steel, 0.125, 0.065, 0.07, 0.085, 0.08, 0.0));
        }
        Sniper | RailSniper | TacticalDmr => {
            commands.spawn(pipe(steel, 0.045, 0.28, 0.94, 0.037));
            commands.spawn(block(wood, -0.015, 0.39, 0.098, 0.085, 0.22, 0.0));
            commands.spawn(pipe(steel, 0.045, 0.85, 0.96, 0.058));
            commands.spawn(pipe(accent, 0.045, 0.855, 0.885, 0.062));
            commands.spawn(block(steel, 0.12, 0.11, 0.065, 0.08, 0.14, 0.0));
            commands.spawn(pipe(steel, 0.18, -0.07, 0.30, 0.048));
            commands.spawn(pipe(steel, 0.18, 0.22, 0.32, 0.075));
            commands.spawn(pipe(accent, 0.18, 0.315, 0.325, 0.065));
            if kind == RailSniper {
                for start in [0.45, 0.58, 0.71] {
                    commands.spawn(pipe(&kit.port_light, 0.045, start, start + 0.045, 0.068));
                }
            }
        }
    }
    root
}
