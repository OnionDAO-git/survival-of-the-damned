//! Stylized low-poly procedural biome creatures with articulated animation:
//! - Forest / Wildlands (West): 6 Velociraptors + 2 Towering T-Rex Dinosaurs
//! - Sunscorch Desert (South): 3 Giant 14-Segment Breaching Sandworms
//! - Snow / Whiteout (North): 5 Hulking Yetis + 3 Polar Bears
//! - Radioactive Wasteland (East): 8 Shambling Zombies + 4 Glowing Radioactive Ghouls
//!
//! Every creature shares a compact set of low-poly primitive meshes and materials
//! for minimal draw calls, is parented under `WorldRoot` via `ChildOf(root)` so
//! seed rebuilds despawn cleanly, and animates deterministically from `Time`.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use sotd_shared::consts::{MAP_HALF, RIVER_OUTER};
use sotd_shared::map::{Biome, WorldMap, biome_at};
use sotd_shared::rng::SplitMix64;

// ---------- Public components ----------

/// Root motion state for a biome creature spawned under `WorldRoot`.
#[derive(Component)]
pub struct BiomeCreature {
    patrol: PatrolKind,
    phase: f32,
    scale: f32,
}

/// Articulated body part (limb, jaw, head, tail segment, worm ring, etc.) animated
/// independently of `BiomeCreature` in local space.
#[derive(Component)]
pub struct CreaturePart {
    base_pos: Vec3,
    base_rot: Quat,
    phase: f32,
    kind: PartKind,
}

#[derive(Clone, Copy, Debug)]
enum GaitFlavor {
    Raptor,
    TRex,
    Yeti,
    PolarBear,
    Zombie,
    Ghoul,
}

#[derive(Clone, Copy, Debug)]
enum PatrolKind {
    Ground {
        center: Vec2,
        rx: f32,
        rz: f32,
        lobe_x: f32,
        lobe_z: f32,
        skew: f32,
        rot_sin: f32,
        rot_cos: f32,
        loop_speed: f32,
        gait_freq: f32,
        bob_amp: f32,
        bank_gain: f32,
        max_bank: f32,
        base_y: f32,
        gait: GaitFlavor,
    },
    /// Stationary anchor at the center of a sandworm's desert breaching zone;
    /// its 14 articulated `CreaturePart` rings trace the full 3D sinusoidal arc.
    SandwormAnchor { center: Vec2 },
}

#[derive(Clone, Copy, Debug)]
enum PartKind {
    /// Articulated leg or arm swinging primarily around local X with optional Z splay & Y lift.
    LimbSwing {
        freq: f32,
        phase_offset: f32,
        swing_x: f32,
        splay_z: f32,
        lift_y: f32,
        limp: f32,
    },
    /// Outstretched twitching zombie arms: slow reaching sway layered with sharp nervous twitches.
    ZombieArm {
        freq: f32,
        phase_offset: f32,
        side: f32,
    },
    /// Ghoul arms that rake low during crouch prowl and lunge forward-up during the airborne leap.
    GhoulArm {
        gait_freq: f32,
        side: f32,
    },
    /// Ghoul legs that coil during crouch and kick dramatically back during the airborne leap.
    GhoulLeg {
        gait_freq: f32,
        phase_offset: f32,
    },
    /// Head scanning, bobbing, and pitching with the stride.
    HeadBob {
        freq: f32,
        pitch_amp: f32,
        yaw_amp: f32,
        roll_amp: f32,
    },
    /// Articulated lower jaw opening and snapping shut periodically.
    JawSnap {
        freq: f32,
        max_open: f32,
        snap_sharpness: f32,
    },
    /// Articulated dinosaur tail segment with progressive phase lag along the chain.
    TailWag {
        freq: f32,
        lag: f32,
        yaw_amp: f32,
        pitch_amp: f32,
    },
    /// Torso breathing, lean, and stride counter-twist.
    TorsoSway {
        freq: f32,
        pitch_amp: f32,
        roll_amp: f32,
        yaw_amp: f32,
        bob_y: f32,
    },
    /// Subtle pulsing glow scale on radioactive ghoul nodules.
    PulseNode {
        freq: f32,
        amp: f32,
        base_scale: Vec3,
    },
    /// One of the 14 articulated armored rings of a Giant Desert Sandworm.
    WormSegment {
        rx: f32,
        rz: f32,
        rot_sin: f32,
        rot_cos: f32,
        speed: f32,
        seg_lag: f32,
        breach_cycles: f32,
        breach_height: f32,
        dive_depth: f32,
        slither_amp: f32,
        slither_cycles: f32,
        base_scale: Vec3,
        is_head: bool,
    },
}

// ---------- Shared low-poly meshes & materials ----------

struct CreatureAssets {
    // Low-poly primitives (all unit-normalized around origin)
    cube: Handle<Mesh>,     // 1x1x1
    sphere: Handle<Mesh>,   // diameter 1.0 (r = 0.5)
    capsule: Handle<Mesh>,  // diameter 1.0 (r = 0.5), total height 2.0 (cylinder 1.0)
    cylinder: Handle<Mesh>, // diameter 1.0 (r = 0.5), height 1.0
    frustum: Handle<Mesh>,  // bottom r = 0.5, top r = 0.34, height 1.0 (tapers toward +Y)
    cone: Handle<Mesh>,     // base r = 0.5 at y=-0.5, tip at y=+0.5
    torus: Handle<Mesh>,    // outer r = 0.5, inner r = 0.34, axis along Y

    // Forest dinosaurs
    raptor_scale: Handle<StandardMaterial>,
    raptor_stripe: Handle<StandardMaterial>,
    trex_hide: Handle<StandardMaterial>,
    trex_ridge: Handle<StandardMaterial>,
    dino_belly: Handle<StandardMaterial>,
    dino_eye: Handle<StandardMaterial>,
    bone: Handle<StandardMaterial>,
    mouth_inner: Handle<StandardMaterial>,

    // Desert sandworms
    worm_armor: Handle<StandardMaterial>,
    worm_ridge: Handle<StandardMaterial>,
    worm_belly: Handle<StandardMaterial>,
    worm_maw: Handle<StandardMaterial>,

    // Snow yetis & polar bears
    yeti_fur: Handle<StandardMaterial>,
    yeti_skin: Handle<StandardMaterial>,
    yeti_ice_eye: Handle<StandardMaterial>,
    yeti_horn: Handle<StandardMaterial>,
    polar_fur: Handle<StandardMaterial>,
    dark_feature: Handle<StandardMaterial>,

    // Wasteland zombies & radioactive ghouls
    zombie_skin: Handle<StandardMaterial>,
    zombie_rag: Handle<StandardMaterial>,
    zombie_eye: Handle<StandardMaterial>,
    ghoul_skin: Handle<StandardMaterial>,
    ghoul_glow: Handle<StandardMaterial>,
}

fn mat_std(color: Color, roughness: f32, metallic: f32) -> StandardMaterial {
    StandardMaterial {
        base_color: color,
        perceptual_roughness: roughness,
        metallic,
        ..default()
    }
}

fn mat_emissive(color: Color, emissive: LinearRgba, roughness: f32) -> StandardMaterial {
    StandardMaterial {
        base_color: color,
        emissive,
        perceptual_roughness: roughness,
        ..default()
    }
}

impl CreatureAssets {
    fn new(meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>) -> Self {
        Self {
            cube: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
            sphere: meshes.add(Sphere::new(0.5).mesh().uv(10, 7)),
            capsule: meshes.add(Capsule3d::new(0.5, 1.0).mesh().longitudes(10).latitudes(4)),
            cylinder: meshes.add(Cylinder::new(0.5, 1.0).mesh().resolution(10)),
            frustum: meshes.add(
                ConicalFrustum {
                    radius_top: 0.34,
                    radius_bottom: 0.5,
                    height: 1.0,
                }
                .mesh()
                .resolution(8),
            ),
            cone: meshes.add(Cone::new(0.5, 1.0).mesh().resolution(7)),
            torus: meshes.add(Torus::new(0.34, 0.5).mesh().minor_resolution(8).major_resolution(14)),

            // Forest dinosaurs: rich emerald-olive raptors & rust-bronze apex T-Rexes
            raptor_scale: materials.add(mat_std(Color::srgb(0.18, 0.42, 0.24), 0.78, 0.04)),
            raptor_stripe: materials.add(mat_std(Color::srgb(0.08, 0.17, 0.10), 0.82, 0.05)),
            trex_hide: materials.add(mat_std(Color::srgb(0.40, 0.19, 0.12), 0.80, 0.06)),
            trex_ridge: materials.add(mat_std(Color::srgb(0.17, 0.09, 0.07), 0.72, 0.10)),
            dino_belly: materials.add(mat_std(Color::srgb(0.76, 0.66, 0.44), 0.88, 0.0)),
            dino_eye: materials.add(mat_emissive(
                Color::srgb(1.0, 0.74, 0.10),
                LinearRgba::rgb(2.6, 1.5, 0.12),
                0.25,
            )),
            bone: materials.add(mat_std(Color::srgb(0.92, 0.88, 0.76), 0.58, 0.04)),
            mouth_inner: materials.add(mat_std(Color::srgb(0.36, 0.07, 0.09), 0.62, 0.0)),

            // Desert sandworms: sun-baked bronze chitin & dark obsidian ring ridges
            worm_armor: materials.add(mat_std(Color::srgb(0.47, 0.29, 0.15), 0.72, 0.12)),
            worm_ridge: materials.add(mat_std(Color::srgb(0.22, 0.14, 0.08), 0.56, 0.22)),
            worm_belly: materials.add(mat_std(Color::srgb(0.68, 0.50, 0.30), 0.84, 0.05)),
            worm_maw: materials.add(mat_emissive(
                Color::srgb(0.16, 0.04, 0.05),
                LinearRgba::rgb(0.45, 0.07, 0.03),
                0.65,
            )),

            // Snow yetis & polar bears: cool glacier-white fur, deep frost-slate skin & ice-blue eyes
            yeti_fur: materials.add(mat_std(Color::srgb(0.86, 0.92, 0.98), 0.92, 0.0)),
            yeti_skin: materials.add(mat_std(Color::srgb(0.26, 0.35, 0.46), 0.78, 0.05)),
            yeti_ice_eye: materials.add(mat_emissive(
                Color::srgb(0.35, 0.94, 1.0),
                LinearRgba::rgb(0.55, 2.9, 4.4),
                0.18,
            )),
            yeti_horn: materials.add(mat_emissive(
                Color::srgb(0.60, 0.84, 0.98),
                LinearRgba::rgb(0.08, 0.22, 0.34),
                0.26,
            )),
            polar_fur: materials.add(mat_std(Color::srgb(0.95, 0.94, 0.89), 0.94, 0.0)),
            dark_feature: materials.add(mat_std(Color::srgb(0.08, 0.09, 0.11), 0.42, 0.08)),

            // Wasteland zombies & glowing radioactive ghouls
            zombie_skin: materials.add(mat_std(Color::srgb(0.42, 0.51, 0.33), 0.88, 0.0)),
            zombie_rag: materials.add(mat_std(Color::srgb(0.18, 0.15, 0.16), 0.95, 0.02)),
            zombie_eye: materials.add(mat_emissive(
                Color::srgb(0.85, 1.0, 0.35),
                LinearRgba::rgb(1.4, 1.9, 0.28),
                0.30,
            )),
            ghoul_skin: materials.add(mat_std(Color::srgb(0.18, 0.24, 0.19), 0.74, 0.06)),
            ghoul_glow: materials.add(mat_emissive(
                Color::srgb(0.38, 1.0, 0.22),
                LinearRgba::rgb(0.70, 4.2, 0.35),
                0.22,
            )),
        }
    }
}

// ---------- Public spawn entry point ----------

/// Spawns all stylized low-poly biome creatures as children of `root` (`WorldRoot`) so
/// every creature despawns cleanly whenever the world rebuilds for a new seed.
pub fn spawn_biome_creatures(
    commands: &mut Commands,
    root: Entity,
    map: &WorldMap,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let assets = CreatureAssets::new(meshes, materials);
    let mut rng = SplitMix64::new(map.seed ^ 0xC4EA_704E_B104_E501);
    let mut placed: Vec<(Vec2, f32)> = Vec::with_capacity(32);

    // ---- 1. Forest / Wildlands (West, x: -115..-240, z: -120..120) ----
    // 2 Towering T-Rex Dinosaurs first so they claim the grandest forest clearings
    for idx in 0..2 {
        let scale = rng.range_f32(0.98, 1.12);
        let plan = find_patrol_clearing(
            map,
            &mut rng,
            &placed,
            Biome::Forest,
            (-230.0, -132.0),
            (-96.0, 96.0),
            (13.0, 19.0),
            (9.0, 14.0),
            2.6,
            46.0,
        );
        placed.push((plan.center, 42.0));
        spawn_trex(commands, root, &assets, &mut rng, idx, plan, scale);
    }

    // 6 Velociraptors patrolling clearings & weaving swiftly around the wildlands
    for idx in 0..6 {
        let scale = rng.range_f32(0.94, 1.16);
        let plan = find_patrol_clearing(
            map,
            &mut rng,
            &placed,
            Biome::Forest,
            (-235.0, -122.0),
            (-110.0, 110.0),
            (9.0, 15.0),
            (6.5, 11.5),
            1.4,
            22.0,
        );
        placed.push((plan.center, 20.0));
        spawn_velociraptor(commands, root, &assets, &mut rng, idx, plan, scale);
    }

    // ---- 2. Sunscorch Desert (South, x: -120..120, z: 115..240) ----
    // 3 Giant Multi-Segment Sandworms (14 articulated armored rings + maw teeth each)
    for idx in 0..3 {
        let plan = find_sandworm_zone(map, &mut rng, &placed);
        placed.push((plan.center, 52.0));
        spawn_sandworm(commands, root, &assets, &mut rng, idx, plan);
    }

    // ---- 3. Snow / Whiteout (North, x: -120..120, z: -115..-240) ----
    // 5 Hulking Yetis
    for idx in 0..5 {
        let scale = rng.range_f32(0.96, 1.18);
        let plan = find_patrol_clearing(
            map,
            &mut rng,
            &placed,
            Biome::Snow,
            (-108.0, 108.0),
            (-232.0, -124.0),
            (10.0, 16.0),
            (7.5, 13.0),
            1.8,
            28.0,
        );
        placed.push((plan.center, 26.0));
        spawn_yeti(commands, root, &assets, &mut rng, idx, plan, scale);
    }

    // 3 Polar Bears
    for idx in 0..3 {
        let scale = rng.range_f32(0.95, 1.14);
        let plan = find_patrol_clearing(
            map,
            &mut rng,
            &placed,
            Biome::Snow,
            (-110.0, 110.0),
            (-232.0, -122.0),
            (11.0, 17.0),
            (8.0, 13.0),
            1.5,
            26.0,
        );
        placed.push((plan.center, 24.0));
        spawn_polar_bear(commands, root, &assets, &mut rng, idx, plan, scale);
    }

    // ---- 4. Radioactive Wasteland (East, x: 115..240, z: -120..120) ----
    // 8 Shambling Zombies
    for idx in 0..8 {
        let scale = rng.range_f32(0.95, 1.16);
        let plan = find_patrol_clearing(
            map,
            &mut rng,
            &placed,
            Biome::Wasteland,
            (122.0, 234.0),
            (-110.0, 110.0),
            (6.0, 11.0),
            (5.0, 9.0),
            1.1,
            16.0,
        );
        placed.push((plan.center, 15.0));
        spawn_zombie(commands, root, &assets, &mut rng, idx, plan, scale);
    }

    // 4 Glowing Radioactive Ghouls
    for idx in 0..4 {
        let scale = rng.range_f32(0.98, 1.16);
        let plan = find_patrol_clearing(
            map,
            &mut rng,
            &placed,
            Biome::Wasteland,
            (124.0, 232.0),
            (-108.0, 108.0),
            (10.0, 16.0),
            (7.5, 12.5),
            1.3,
            24.0,
        );
        placed.push((plan.center, 22.0));
        spawn_ghoul(commands, root, &assets, &mut rng, idx, plan, scale);
    }
}

// ---------- Public animation system ----------

/// Updates patrol motion, smooth turn banking, stride bobs, leaping prowls,
/// articulated limbs, snapping jaws, wagging tails, and breaching sandworm rings.
pub fn animate_biome_creatures(
    time: Res<Time>,
    mut creatures: Query<(&BiomeCreature, &mut Transform)>,
    mut parts: Query<(&CreaturePart, &mut Transform), Without<BiomeCreature>>,
) {
    let t = time.elapsed_secs();

    // 1. Animate creature roots (patrol curves, banking into turns, stride bob, leaps)
    for (creature, mut tf) in &mut creatures {
        match creature.patrol {
            PatrolKind::SandwormAnchor { center } => {
                tf.translation = Vec3::new(center.x, 0.0, center.y);
                tf.rotation = Quat::IDENTITY;
                tf.scale = Vec3::ONE;
            }
            PatrolKind::Ground {
                center,
                rx,
                rz,
                lobe_x,
                lobe_z,
                skew,
                rot_sin,
                rot_cos,
                loop_speed,
                gait_freq,
                bob_amp,
                bank_gain,
                max_bank,
                base_y,
                gait,
            } => {
                let a = t * loop_speed + creature.phase;
                let (pos, vel, acc) =
                    eval_patrol_curve(center, rx, rz, lobe_x, lobe_z, skew, rot_sin, rot_cos, a, loop_speed);

                let yaw = vel.x.atan2(vel.y);
                let speed_sq = vel.length_squared().max(0.01);
                // Exact analytical d(atan2(vx, vz))/dt = (vz * ax - vx * az) / (vx^2 + vz^2)
                let yaw_rate = (vel.y * acc.x - vel.x * acc.y) / speed_sq;
                // Negative roll around +Z tilts +Y toward +X (left) when turning left (yaw_rate > 0)
                let mut roll = (-yaw_rate * bank_gain).clamp(-max_bank, max_bank);

                let s = t * gait_freq + creature.phase;
                let (bob, pitch) = match gait {
                    GaitFlavor::Raptor => {
                        let stride = (s * 2.0).sin().abs();
                        (stride * bob_amp, 0.07 + (s * 2.0).cos() * 0.05)
                    }
                    GaitFlavor::TRex => {
                        // Heavy thunderous footfalls with sharp ground impact & recovery rise
                        let step = (s * 2.0).sin().abs().powf(0.65);
                        roll += s.sin() * 0.045;
                        (step * bob_amp, (s * 2.0).cos() * 0.045)
                    }
                    GaitFlavor::Yeti => {
                        // Lumbering side-to-side waddle & heavy stride bounce
                        let step = (s * 2.0).sin().abs();
                        roll += s.sin() * 0.09;
                        (step * bob_amp, 0.05 + (s * 2.0).cos() * 0.04)
                    }
                    GaitFlavor::PolarBear => {
                        // Rolling quadruped shoulder sway
                        let step = (s * 2.0).sin().abs();
                        roll += s.sin() * 0.055;
                        (step * bob_amp, (s * 2.0).cos() * 0.03)
                    }
                    GaitFlavor::Zombie => {
                        // Uneven asymmetric limping shamble
                        let limp_wave = (s.sin() + 0.45 * (2.0 * s + 0.6).sin()) * 0.5;
                        roll += 0.08 + s.sin() * 0.11;
                        (limp_wave.abs() * bob_amp, 0.10 + (s + 0.4).cos() * 0.06)
                    }
                    GaitFlavor::Ghoul => {
                        let (_, leap_arc, leap_pitch) = ghoul_leap_state(t, gait_freq, creature.phase);
                        let stalk_bob = (s * 2.0).sin().abs() * bob_amp * (1.0 - leap_arc);
                        let leap_y = leap_arc * 2.15;
                        (stalk_bob + leap_y, 0.14 * (1.0 - leap_arc) + leap_pitch)
                    }
                };

                tf.translation = Vec3::new(pos.x, (base_y + bob) * creature.scale, pos.y);
                tf.rotation = Quat::from_rotation_y(yaw)
                    * Quat::from_rotation_x(pitch)
                    * Quat::from_rotation_z(roll);
                tf.scale = Vec3::splat(creature.scale);
            }
        }
    }

    // 2. Animate articulated creature parts (limbs, jaws, tails, heads, worm rings)
    for (part, mut tf) in &mut parts {
        match part.kind {
            PartKind::LimbSwing {
                freq,
                phase_offset,
                swing_x,
                splay_z,
                lift_y,
                limp,
            } => {
                let s = t * freq + part.phase + phase_offset;
                let wave = s.sin() + limp * (2.0 * s).sin();
                let rx = wave * swing_x;
                let rz = (s + 0.5).cos() * splay_z;
                let ly = s.cos().max(0.0) * lift_y;
                tf.translation = part.base_pos + Vec3::Y * ly;
                tf.rotation = part.base_rot * Quat::from_rotation_x(rx) * Quat::from_rotation_z(rz);
            }
            PartKind::ZombieArm {
                freq,
                phase_offset,
                side,
            } => {
                let s = t * freq + part.phase + phase_offset;
                // Outstretched shambling sway + nervous rapid undead twitches
                let reach = s.sin() * 0.18 + (t * 9.7 + part.phase * 3.1 + side).sin().powi(3) * 0.16;
                let yaw = (s * 0.7).cos() * 0.14 * side + (t * 13.3 + part.phase).sin().powi(5) * 0.12;
                let roll = (s * 1.1).sin() * 0.08 * side;
                tf.translation = part.base_pos;
                tf.rotation = part.base_rot
                    * Quat::from_rotation_x(reach)
                    * Quat::from_rotation_y(yaw)
                    * Quat::from_rotation_z(roll);
            }
            PartKind::GhoulArm { gait_freq, side } => {
                let (_, leap_arc, _) = ghoul_leap_state(t, gait_freq, part.phase);
                let s = t * gait_freq + part.phase + if side > 0.0 { 0.0 } else { PI };
                let stalk_swing = s.sin() * 0.42;
                // During leap, arms slash aggressively forward-upward (-X rotates -Y toward +Z)
                let rx = stalk_swing * (1.0 - leap_arc) - leap_arc * 1.35;
                let rz = side * (0.14 + leap_arc * 0.24);
                tf.translation = part.base_pos;
                tf.rotation = part.base_rot * Quat::from_rotation_x(rx) * Quat::from_rotation_z(rz);
            }
            PartKind::GhoulLeg {
                gait_freq,
                phase_offset,
            } => {
                let (_, leap_arc, _) = ghoul_leap_state(t, gait_freq, part.phase);
                let s = t * gait_freq + part.phase + phase_offset;
                let stalk_swing = s.sin() * 0.52;
                // During leap, hind legs kick dramatically backward (+X rotates -Y toward -Z)
                let rx = stalk_swing * (1.0 - leap_arc) + leap_arc * 0.85;
                tf.translation = part.base_pos;
                tf.rotation = part.base_rot * Quat::from_rotation_x(rx);
            }
            PartKind::HeadBob {
                freq,
                pitch_amp,
                yaw_amp,
                roll_amp,
            } => {
                let s = t * freq + part.phase;
                let rx = (s * 2.0).sin() * pitch_amp;
                let ry = (s * 0.65).sin() * yaw_amp;
                let rz = (s * 0.9).cos() * roll_amp;
                tf.translation = part.base_pos;
                tf.rotation = part.base_rot
                    * Quat::from_rotation_y(ry)
                    * Quat::from_rotation_x(rx)
                    * Quat::from_rotation_z(rz);
            }
            PartKind::JawSnap {
                freq,
                max_open,
                snap_sharpness,
            } => {
                // Periodically open wide, then snap viciously shut (+X rotates +Z jaw downward)
                let cycle = ((t * freq + part.phase) / TAU).rem_euclid(1.0);
                let open = if cycle < 0.44 {
                    (cycle / 0.44).powf(1.35)
                } else if cycle < 0.55 {
                    1.0 - ((cycle - 0.44) / 0.11).powf(snap_sharpness)
                } else {
                    0.10 + 0.08 * (t * freq * 2.5 + part.phase).sin().abs()
                };
                tf.translation = part.base_pos;
                tf.rotation = part.base_rot * Quat::from_rotation_x(open * max_open);
            }
            PartKind::TailWag {
                freq,
                lag,
                yaw_amp,
                pitch_amp,
            } => {
                let s = t * freq + part.phase - lag;
                let ry = s.sin() * yaw_amp;
                let rx = (s * 2.0).cos() * pitch_amp;
                tf.translation = part.base_pos;
                tf.rotation = part.base_rot * Quat::from_rotation_y(ry) * Quat::from_rotation_x(rx);
            }
            PartKind::TorsoSway {
                freq,
                pitch_amp,
                roll_amp,
                yaw_amp,
                bob_y,
            } => {
                let s = t * freq + part.phase;
                tf.translation = part.base_pos + Vec3::Y * ((s * 2.0).sin() * bob_y);
                tf.rotation = part.base_rot
                    * Quat::from_rotation_y(s.sin() * yaw_amp)
                    * Quat::from_rotation_x((s * 2.0).cos() * pitch_amp)
                    * Quat::from_rotation_z(s.cos() * roll_amp);
            }
            PartKind::PulseNode {
                freq,
                amp,
                base_scale,
            } => {
                let pulse = 1.0 + (t * freq + part.phase).sin() * amp;
                tf.scale = base_scale * pulse;
            }
            PartKind::WormSegment {
                rx,
                rz,
                rot_sin,
                rot_cos,
                speed,
                seg_lag,
                breach_cycles,
                breach_height,
                dive_depth,
                slither_amp,
                slither_cycles,
                base_scale,
                is_head,
            } => {
                let s = t * speed + part.phase - seg_lag;
                let pos = eval_worm_curve(
                    s,
                    rx,
                    rz,
                    rot_sin,
                    rot_cos,
                    breach_cycles,
                    breach_height,
                    dive_depth,
                    slither_amp,
                    slither_cycles,
                );
                let eps = if speed >= 0.0 { 0.015 } else { -0.015 };
                let ahead = eval_worm_curve(
                    s + eps,
                    rx,
                    rz,
                    rot_sin,
                    rot_cos,
                    breach_cycles,
                    breach_height,
                    dive_depth,
                    slither_amp,
                    slither_cycles,
                );
                let behind = eval_worm_curve(
                    s - eps,
                    rx,
                    rz,
                    rot_sin,
                    rot_cos,
                    breach_cycles,
                    breach_height,
                    dive_depth,
                    slither_amp,
                    slither_cycles,
                );
                let forward = (ahead - behind).normalize_or(Vec3::Z);
                let right = Vec3::Y.cross(forward).normalize_or(Vec3::X);
                let up = forward.cross(right);
                let mut rot = Quat::from_mat3(&Mat3::from_cols(right, up, forward));
                if is_head {
                    // Menacing boring roll as the maw breaches through the desert dunes
                    rot *= Quat::from_rotation_z((t * 2.8 + part.phase).sin() * 0.16);
                }
                // Subtle living peristaltic armor pulse down the 14 rings
                let pulse = 1.0 + 0.045 * (t * 4.2 + part.phase - seg_lag * 16.0).sin();
                tf.translation = pos;
                tf.rotation = rot;
                tf.scale = Vec3::new(base_scale.x * pulse, base_scale.y * pulse, base_scale.z);
            }
        }
    }
}

// ---------- Curve & gait mathematics ----------

#[allow(clippy::too_many_arguments)]
fn eval_patrol_curve(
    center: Vec2,
    rx: f32,
    rz: f32,
    lobe_x: f32,
    lobe_z: f32,
    skew: f32,
    rot_sin: f32,
    rot_cos: f32,
    a: f32,
    omega: f32,
) -> (Vec2, Vec2, Vec2) {
    let (sa, ca) = a.sin_cos();
    let (s2, c2) = (2.0 * a + skew).sin_cos();

    let lx = rx * ca + lobe_x * c2;
    let lz = rz * sa + lobe_z * s2;

    let dlx = (-rx * sa - 2.0 * lobe_x * s2) * omega;
    let dlz = (rz * ca + 2.0 * lobe_z * c2) * omega;

    let ddlx = (-rx * ca - 4.0 * lobe_x * c2) * omega * omega;
    let ddlz = (-rz * sa - 4.0 * lobe_z * s2) * omega * omega;

    let rot = |x: f32, z: f32| Vec2::new(x * rot_cos - z * rot_sin, x * rot_sin + z * rot_cos);
    (center + rot(lx, lz), rot(dlx, dlz), rot(ddlx, ddlz))
}

#[allow(clippy::too_many_arguments)]
fn eval_worm_curve(
    s: f32,
    rx: f32,
    rz: f32,
    rot_sin: f32,
    rot_cos: f32,
    breach_cycles: f32,
    breach_height: f32,
    dive_depth: f32,
    slither_amp: f32,
    slither_cycles: f32,
) -> Vec3 {
    let (ss, cs) = s.sin_cos();
    let slither = slither_amp * (s * slither_cycles).sin();
    let lx = (rx + slither) * cs;
    let lz = (rz + slither) * ss;
    let wx = lx * rot_cos - lz * rot_sin;
    let wz = lx * rot_sin + lz * rot_cos;

    let mid_y = (breach_height - dive_depth) * 0.5;
    let amp_y = (breach_height + dive_depth) * 0.5;
    let wy = mid_y + amp_y * (s * breach_cycles).sin();
    Vec3::new(wx, wy, wz)
}

/// Synchronized leaping prowl waveform shared by a radioactive ghoul's root & limbs.
fn ghoul_leap_state(t: f32, gait_freq: f32, phase: f32) -> (f32, f32, f32) {
    let cycle_freq = gait_freq * 0.22;
    let u = ((t * cycle_freq + phase * 0.17) / TAU).rem_euclid(1.0);
    if u < 0.62 {
        (0.0, 0.0, 0.0)
    } else {
        let p = (u - 0.62) / 0.38;
        let arc = 4.0 * p * (1.0 - p);
        // Negative X rotation noses UP on takeoff (p < 0.5) and dives DOWN into landing (p > 0.5)
        let pitch = (0.5 - p) * -0.92;
        (p, arc, pitch)
    }
}

// ---------- Biome clearing & zone placement ----------

struct PatrolPlan {
    center: Vec2,
    rx: f32,
    rz: f32,
    lobe_x: f32,
    lobe_z: f32,
    skew: f32,
    rot_sin: f32,
    rot_cos: f32,
}

fn in_biome_interior(p: Vec2, target: Biome, margin: f32) -> bool {
    if biome_at(p) != target {
        return false;
    }
    let lim = MAP_HALF - 18.0;
    if p.x.abs() > lim || p.y.abs() > lim || p.length() < RIVER_OUTER + 16.0 {
        return false;
    }
    match target {
        Biome::Forest => -p.x > p.y.abs() + margin,
        Biome::Wasteland => p.x > p.y.abs() + margin,
        Biome::Snow => -p.y > p.x.abs() + margin,
        Biome::Desert => p.y > p.x.abs() + margin,
        Biome::Loop => false,
    }
}

#[allow(clippy::too_many_arguments)]
fn find_patrol_clearing(
    map: &WorldMap,
    rng: &mut SplitMix64,
    placed: &[(Vec2, f32)],
    target: Biome,
    x_range: (f32, f32),
    z_range: (f32, f32),
    rx_range: (f32, f32),
    rz_range: (f32, f32),
    clearance: f32,
    min_sep: f32,
) -> PatrolPlan {
    // Progressive relaxation so creatures find spacious obstacle-free clearings
    // while guaranteeing deterministic placement on every map seed without panicking.
    for &(radius_scale, clear_scale, sep_scale, tries) in &[
        (1.00, 1.00, 1.00, 180usize),
        (0.72, 0.85, 0.82, 160),
        (0.48, 0.65, 0.65, 140),
        (0.32, 0.45, 0.40, 120),
    ] {
        let req_clear = (clearance * clear_scale).max(0.65);
        for _ in 0..tries {
            let center = Vec2::new(rng.range_f32(x_range.0, x_range.1), rng.range_f32(z_range.0, z_range.1));
            if !in_biome_interior(center, target, 14.0) {
                continue;
            }
            if placed
                .iter()
                .any(|(other, r)| center.distance_squared(*other) < (min_sep.max(*r) * sep_scale).powi(2))
            {
                continue;
            }

            let rx = rng.range_f32(rx_range.0, rx_range.1) * radius_scale;
            let rz = rng.range_f32(rz_range.0, rz_range.1) * radius_scale;
            let lobe_x = rx * rng.range_f32(0.08, 0.22);
            let lobe_z = rz * rng.range_f32(0.08, 0.22);
            let skew = rng.range_f32(0.0, TAU);
            let (rot_sin, rot_cos) = rng.range_f32(0.0, TAU).sin_cos();

            // Verify 12 sample points along the loop stay in the biome and clear of obstacles
            let mut ok = true;
            for k in 0..12 {
                let a = (k as f32 / 12.0) * TAU;
                let (pt, _, _) = eval_patrol_curve(center, rx, rz, lobe_x, lobe_z, skew, rot_sin, rot_cos, a, 1.0);
                if !in_biome_interior(pt, target, 6.0) || !map.is_open_spot(pt, req_clear) {
                    ok = false;
                    break;
                }
            }
            if ok {
                return PatrolPlan {
                    center,
                    rx,
                    rz,
                    lobe_x,
                    lobe_z,
                    skew,
                    rot_sin,
                    rot_cos,
                };
            }
        }
    }

    // Safe deterministic fallback: find any open spot inside the biome with a compact orbit
    let mut fallback_center = match target {
        Biome::Forest => Vec2::new(-175.0, 0.0),
        Biome::Desert => Vec2::new(0.0, 175.0),
        Biome::Snow => Vec2::new(0.0, -175.0),
        Biome::Wasteland => Vec2::new(175.0, 0.0),
        Biome::Loop => Vec2::ZERO,
    };
    for _ in 0..300 {
        let p = Vec2::new(rng.range_f32(x_range.0, x_range.1), rng.range_f32(z_range.0, z_range.1));
        if in_biome_interior(p, target, 12.0) && map.is_open_spot(p, 1.2) {
            fallback_center = p;
            break;
        }
    }
    let (rot_sin, rot_cos) = rng.range_f32(0.0, TAU).sin_cos();
    PatrolPlan {
        center: fallback_center,
        rx: 3.6,
        rz: 3.0,
        lobe_x: 0.35,
        lobe_z: 0.35,
        skew: 0.0,
        rot_sin,
        rot_cos,
    }
}

struct SandwormZone {
    center: Vec2,
    rx: f32,
    rz: f32,
    rot_sin: f32,
    rot_cos: f32,
    breach_cycles: f32,
}

fn find_sandworm_zone(map: &WorldMap, rng: &mut SplitMix64, placed: &[(Vec2, f32)]) -> SandwormZone {
    for &(sep_scale, clear_req, tries) in &[(1.0f32, 3.2f32, 160usize), (0.75, 1.8, 120), (0.5, 0.8, 80)] {
        for _ in 0..tries {
            let center = Vec2::new(rng.range_f32(-88.0, 88.0), rng.range_f32(146.0, 214.0));
            if !in_biome_interior(center, Biome::Desert, 22.0) {
                continue;
            }
            if placed
                .iter()
                .any(|(other, r)| center.distance_squared(*other) < (52.0_f32.max(*r) * sep_scale).powi(2))
            {
                continue;
            }
            let rx = rng.range_f32(20.0, 26.5);
            let rz = rng.range_f32(15.5, 21.0);
            let (rot_sin, rot_cos) = rng.range_f32(0.0, TAU).sin_cos();
            let breach_cycles = if rng.chance(0.55) { 2.0 } else { 3.0 };

            // Ensure the entire loop sits in Desert and breach entry/exit points clear big monuments
            let mut ok = true;
            for k in 0..16 {
                let s = (k as f32 / 16.0) * TAU;
                let wp = eval_worm_curve(s, rx, rz, rot_sin, rot_cos, breach_cycles, 9.5, 5.5, 2.4, 4.0);
                let xz = center + Vec2::new(wp.x, wp.z);
                if !in_biome_interior(xz, Biome::Desert, 8.0) {
                    ok = false;
                    break;
                }
                if wp.y.abs() < 4.5 && !map.is_open_spot(xz, clear_req) {
                    ok = false;
                    break;
                }
            }
            if ok {
                return SandwormZone {
                    center,
                    rx,
                    rz,
                    rot_sin,
                    rot_cos,
                    breach_cycles,
                };
            }
        }
    }

    let (rot_sin, rot_cos) = rng.range_f32(0.0, TAU).sin_cos();
    SandwormZone {
        center: Vec2::new(rng.range_f32(-65.0, 65.0), rng.range_f32(155.0, 205.0)),
        rx: 21.0,
        rz: 16.5,
        rot_sin,
        rot_cos,
        breach_cycles: 2.0,
    }
}

// ---------- Mesh & pivot helper functions ----------

fn spawn_mesh(
    commands: &mut Commands,
    parent: Entity,
    mesh: &Handle<Mesh>,
    mat: &Handle<StandardMaterial>,
    transform: Transform,
    cast_shadows: bool,
) -> Entity {
    let mut entity = commands.spawn((
        Mesh3d(mesh.clone()),
        MeshMaterial3d(mat.clone()),
        transform,
        ChildOf(parent),
    ));
    if !cast_shadows {
        entity.insert(NotShadowCaster);
    }
    entity.id()
}

fn spawn_part_pivot(
    commands: &mut Commands,
    parent: Entity,
    base_pos: Vec3,
    base_rot: Quat,
    phase: f32,
    kind: PartKind,
) -> Entity {
    commands
        .spawn((
            Transform::from_translation(base_pos).with_rotation(base_rot),
            Visibility::default(),
            CreaturePart {
                base_pos,
                base_rot,
                phase,
                kind,
            },
            ChildOf(parent),
        ))
        .id()
}

// ============================================================================
// 1. FOREST BIOME: VELOCIRAPTORS (6) + TOWERING T-REX DINOSAURS (2)
// ============================================================================

fn spawn_velociraptor(
    commands: &mut Commands,
    world_root: Entity,
    assets: &CreatureAssets,
    rng: &mut SplitMix64,
    idx: usize,
    plan: PatrolPlan,
    scale: f32,
) {
    let phase = rng.range_f32(0.0, TAU);
    let dir_sign = if rng.chance(0.5) { 1.0 } else { -1.0 };
    let avg_r = (plan.rx + plan.rz) * 0.5;
    let linear_speed = rng.range_f32(6.4, 8.2);
    let loop_speed = dir_sign * (linear_speed / avg_r.max(3.5)).clamp(0.30, 1.05);
    let gait_freq = rng.range_f32(7.0, 8.6);

    let creature_root = commands
        .spawn((
            Name::new(format!("Velociraptor {idx}")),
            BiomeCreature {
                patrol: PatrolKind::Ground {
                    center: plan.center,
                    rx: plan.rx,
                    rz: plan.rz,
                    lobe_x: plan.lobe_x,
                    lobe_z: plan.lobe_z,
                    skew: plan.skew,
                    rot_sin: plan.rot_sin,
                    rot_cos: plan.rot_cos,
                    loop_speed,
                    gait_freq,
                    bob_amp: 0.16,
                    bank_gain: 0.42,
                    max_bank: 0.28,
                    base_y: 0.0,
                    gait: GaitFlavor::Raptor,
                },
                phase,
                scale,
            },
            Transform::from_xyz(plan.center.x, 0.0, plan.center.y),
            Visibility::default(),
            ChildOf(world_root),
        ))
        .id();

    // Forward-leaning predator torso
    let torso = spawn_part_pivot(
        commands,
        creature_root,
        Vec3::new(0.0, 1.14, 0.05),
        Quat::from_rotation_x(0.16),
        phase,
        PartKind::TorsoSway {
            freq: gait_freq,
            pitch_amp: 0.04,
            roll_amp: 0.05,
            yaw_amp: 0.06,
            bob_y: 0.03,
        },
    );
    // Streamlined ribcage & underbelly
    spawn_mesh(
        commands,
        torso,
        &assets.capsule,
        &assets.raptor_scale,
        Transform::from_xyz(0.0, 0.0, 0.0)
            .with_rotation(Quat::from_rotation_x(FRAC_PI_2))
            .with_scale(Vec3::new(0.56, 0.68, 0.50)),
        true,
    );
    spawn_mesh(
        commands,
        torso,
        &assets.cube,
        &assets.dino_belly,
        Transform::from_xyz(0.0, -0.18, 0.04).with_scale(Vec3::new(0.36, 0.20, 0.96)),
        false,
    );
    // Dark predator dorsal tiger stripes & spine crest
    for &z_off in &[-0.38, -0.12, 0.14, 0.38] {
        spawn_mesh(
            commands,
            torso,
            &assets.cube,
            &assets.raptor_stripe,
            Transform::from_xyz(0.0, 0.23, z_off).with_scale(Vec3::new(0.46, 0.10, 0.11)),
            false,
        );
    }

    // Articulated S-curve neck + sleek triangular predator skull + snapping jaw
    let head_pivot = spawn_part_pivot(
        commands,
        torso,
        Vec3::new(0.0, 0.16, 0.64),
        Quat::from_rotation_x(-0.16),
        phase,
        PartKind::HeadBob {
            freq: gait_freq * 0.5,
            pitch_amp: 0.09,
            yaw_amp: 0.24,
            roll_amp: 0.06,
        },
    );
    // Neck leaning up and forward
    spawn_mesh(
        commands,
        head_pivot,
        &assets.capsule,
        &assets.raptor_scale,
        Transform::from_xyz(0.0, 0.28, 0.14)
            .with_rotation(Quat::from_rotation_x(0.42))
            .with_scale(Vec3::new(0.24, 0.34, 0.26)),
        true,
    );
    // Cranium & elongated upper snout
    spawn_mesh(
        commands,
        head_pivot,
        &assets.cube,
        &assets.raptor_scale,
        Transform::from_xyz(0.0, 0.58, 0.36).with_scale(Vec3::new(0.30, 0.26, 0.42)),
        true,
    );
    spawn_mesh(
        commands,
        head_pivot,
        &assets.frustum,
        &assets.raptor_scale,
        Transform::from_xyz(0.0, 0.56, 0.72)
            .with_rotation(Quat::from_rotation_x(FRAC_PI_2))
            .with_scale(Vec3::new(0.24, 0.48, 0.20)),
        true,
    );
    // Swept-back head crest & glowing amber eyes
    spawn_mesh(
        commands,
        head_pivot,
        &assets.cone,
        &assets.raptor_stripe,
        Transform::from_xyz(0.0, 0.72, 0.20)
            .with_rotation(Quat::from_rotation_x(-1.1))
            .with_scale(Vec3::new(0.14, 0.34, 0.16)),
        false,
    );
    for side in [-1.0f32, 1.0] {
        spawn_mesh(
            commands,
            head_pivot,
            &assets.sphere,
            &assets.dino_eye,
            Transform::from_xyz(side * 0.145, 0.63, 0.44).with_scale(Vec3::splat(0.085)),
            false,
        );
    }
    // Upper teeth
    for &z_t in &[0.62, 0.74, 0.85] {
        for side in [-1.0f32, 1.0] {
            spawn_mesh(
                commands,
                head_pivot,
                &assets.cone,
                &assets.bone,
                Transform::from_xyz(side * 0.085, 0.45, z_t)
                    .with_rotation(Quat::from_rotation_x(PI))
                    .with_scale(Vec3::new(0.032, 0.09, 0.032)),
                false,
            );
        }
    }
    // Articulated snapping lower jaw
    let jaw = spawn_part_pivot(
        commands,
        head_pivot,
        Vec3::new(0.0, 0.46, 0.38),
        Quat::IDENTITY,
        phase + 0.7,
        PartKind::JawSnap {
            freq: rng.range_f32(1.4, 2.0),
            max_open: 0.56,
            snap_sharpness: 2.4,
        },
    );
    spawn_mesh(
        commands,
        jaw,
        &assets.cube,
        &assets.dino_belly,
        Transform::from_xyz(0.0, -0.04, 0.26).with_scale(Vec3::new(0.20, 0.08, 0.52)),
        false,
    );
    spawn_mesh(
        commands,
        jaw,
        &assets.cube,
        &assets.mouth_inner,
        Transform::from_xyz(0.0, 0.01, 0.22).with_scale(Vec3::new(0.16, 0.04, 0.40)),
        false,
    );

    // Articulated predator legs with unmistakable curved sickle claws (feet at y = 0.0)
    for (side, p_off) in [(-1.0f32, 0.0f32), (1.0, PI)] {
        let hip = spawn_part_pivot(
            commands,
            creature_root,
            Vec3::new(side * 0.28, 1.02, -0.04),
            Quat::IDENTITY,
            phase,
            PartKind::LimbSwing {
                freq: gait_freq,
                phase_offset: p_off,
                swing_x: 0.64,
                splay_z: 0.03 * side,
                lift_y: 0.07,
                limp: 0.0,
            },
        );
        // Muscular thigh
        spawn_mesh(
            commands,
            hip,
            &assets.capsule,
            &assets.raptor_scale,
            Transform::from_xyz(0.0, -0.22, 0.06)
                .with_rotation(Quat::from_rotation_x(-0.28))
                .with_scale(Vec3::new(0.24, 0.28, 0.28)),
            true,
        );
        // Digitigrade shin
        spawn_mesh(
            commands,
            hip,
            &assets.frustum,
            &assets.raptor_scale,
            Transform::from_xyz(0.0, -0.66, -0.04)
                .with_rotation(Quat::from_rotation_x(PI + 0.22))
                .with_scale(Vec3::new(0.16, 0.56, 0.16)),
            true,
        );
        // Foot pad resting cleanly at y = 0.0 (1.02 - 0.97 - 0.05 = 0.0)
        spawn_mesh(
            commands,
            hip,
            &assets.cube,
            &assets.raptor_stripe,
            Transform::from_xyz(0.0, -0.97, 0.09).with_scale(Vec3::new(0.20, 0.10, 0.34)),
            false,
        );
        // Raised razor sickle claw
        spawn_mesh(
            commands,
            hip,
            &assets.cone,
            &assets.bone,
            Transform::from_xyz(-side * 0.08, -0.89, 0.27)
                .with_rotation(Quat::from_rotation_x(1.15))
                .with_scale(Vec3::new(0.055, 0.24, 0.08)),
            false,
        );
    }

    // Tucked-in slashing raptor forearms
    for (side, p_off) in [(-1.0f32, PI), (1.0, 0.0f32)] {
        let shoulder = spawn_part_pivot(
            commands,
            torso,
            Vec3::new(side * 0.26, -0.08, 0.44),
            Quat::from_rotation_x(-0.65),
            phase,
            PartKind::LimbSwing {
                freq: gait_freq,
                phase_offset: p_off,
                swing_x: 0.28,
                splay_z: 0.08 * side,
                lift_y: 0.0,
                limp: 0.0,
            },
        );
        spawn_mesh(
            commands,
            shoulder,
            &assets.capsule,
            &assets.raptor_scale,
            Transform::from_xyz(0.0, -0.18, 0.06).with_scale(Vec3::new(0.11, 0.19, 0.11)),
            false,
        );
        spawn_mesh(
            commands,
            shoulder,
            &assets.cone,
            &assets.bone,
            Transform::from_xyz(0.0, -0.34, 0.15)
                .with_rotation(Quat::from_rotation_x(1.35))
                .with_scale(Vec3::new(0.04, 0.18, 0.04)),
            false,
        );
    }

    // 3-segment counter-swinging stiffened raptor whip tail
    let tail0 = spawn_part_pivot(
        commands,
        torso,
        Vec3::new(0.0, 0.08, -0.58),
        Quat::from_rotation_x(-0.14),
        phase,
        PartKind::TailWag {
            freq: gait_freq,
            lag: 0.0,
            yaw_amp: 0.22,
            pitch_amp: 0.04,
        },
    );
    spawn_mesh(
        commands,
        tail0,
        &assets.frustum,
        &assets.raptor_scale,
        Transform::from_xyz(0.0, 0.0, -0.40)
            .with_rotation(Quat::from_rotation_x(-FRAC_PI_2))
            .with_scale(Vec3::new(0.38, 0.84, 0.34)),
        true,
    );
    let tail1 = spawn_part_pivot(
        commands,
        tail0,
        Vec3::new(0.0, 0.0, -0.78),
        Quat::IDENTITY,
        phase,
        PartKind::TailWag {
            freq: gait_freq,
            lag: 0.65,
            yaw_amp: 0.28,
            pitch_amp: 0.05,
        },
    );
    spawn_mesh(
        commands,
        tail1,
        &assets.frustum,
        &assets.raptor_scale,
        Transform::from_xyz(0.0, 0.0, -0.38)
            .with_rotation(Quat::from_rotation_x(-FRAC_PI_2))
            .with_scale(Vec3::new(0.26, 0.80, 0.24)),
        true,
    );
    spawn_mesh(
        commands,
        tail1,
        &assets.cube,
        &assets.raptor_stripe,
        Transform::from_xyz(0.0, 0.11, -0.35).with_scale(Vec3::new(0.18, 0.06, 0.42)),
        false,
    );
    let tail2 = spawn_part_pivot(
        commands,
        tail1,
        Vec3::new(0.0, 0.0, -0.74),
        Quat::IDENTITY,
        phase,
        PartKind::TailWag {
            freq: gait_freq,
            lag: 1.35,
            yaw_amp: 0.34,
            pitch_amp: 0.06,
        },
    );
    spawn_mesh(
        commands,
        tail2,
        &assets.cone,
        &assets.raptor_stripe,
        Transform::from_xyz(0.0, 0.0, -0.38)
            .with_rotation(Quat::from_rotation_x(-FRAC_PI_2))
            .with_scale(Vec3::new(0.18, 0.78, 0.18)),
        false,
    );
}

fn spawn_trex(
    commands: &mut Commands,
    world_root: Entity,
    assets: &CreatureAssets,
    rng: &mut SplitMix64,
    idx: usize,
    plan: PatrolPlan,
    scale: f32,
) {
    let phase = rng.range_f32(0.0, TAU);
    let dir_sign = if idx % 2 == 0 { 1.0 } else { -1.0 };
    let avg_r = (plan.rx + plan.rz) * 0.5;
    let linear_speed = rng.range_f32(4.2, 5.2);
    let loop_speed = dir_sign * (linear_speed / avg_r.max(5.0)).clamp(0.16, 0.48);
    let gait_freq = rng.range_f32(2.7, 3.2);

    let creature_root = commands
        .spawn((
            Name::new(format!("T-Rex {idx}")),
            BiomeCreature {
                patrol: PatrolKind::Ground {
                    center: plan.center,
                    rx: plan.rx,
                    rz: plan.rz,
                    lobe_x: plan.lobe_x,
                    lobe_z: plan.lobe_z,
                    skew: plan.skew,
                    rot_sin: plan.rot_sin,
                    rot_cos: plan.rot_cos,
                    loop_speed,
                    gait_freq,
                    bob_amp: 0.28,
                    bank_gain: 0.30,
                    max_bank: 0.16,
                    base_y: 0.0,
                    gait: GaitFlavor::TRex,
                },
                phase,
                scale,
            },
            Transform::from_xyz(plan.center.x, 0.0, plan.center.y),
            Visibility::default(),
            ChildOf(world_root),
        ))
        .id();

    // Colossal forward-leaning Tyrannosaur torso
    let torso = spawn_part_pivot(
        commands,
        creature_root,
        Vec3::new(0.0, 3.55, 0.15),
        Quat::from_rotation_x(0.18),
        phase,
        PartKind::TorsoSway {
            freq: gait_freq,
            pitch_amp: 0.045,
            roll_amp: 0.055,
            yaw_amp: 0.05,
            bob_y: 0.08,
        },
    );
    // Barrel ribcage + muscular haunches + ochre underbelly
    spawn_mesh(
        commands,
        torso,
        &assets.capsule,
        &assets.trex_hide,
        Transform::from_xyz(0.0, 0.0, 0.0)
            .with_rotation(Quat::from_rotation_x(FRAC_PI_2))
            .with_scale(Vec3::new(1.95, 2.15, 1.85)),
        true,
    );
    spawn_mesh(
        commands,
        torso,
        &assets.cube,
        &assets.dino_belly,
        Transform::from_xyz(0.0, -0.68, 0.15).with_scale(Vec3::new(1.22, 0.62, 2.95)),
        false,
    );
    // Armored osteoderm dorsal plates along the spine
    for &z_off in &[-1.35, -0.80, -0.25, 0.30, 0.85, 1.35] {
        spawn_mesh(
            commands,
            torso,
            &assets.cone,
            &assets.trex_ridge,
            Transform::from_xyz(0.0, 0.98, z_off).with_scale(Vec3::new(0.42, 0.44, 0.48)),
            false,
        );
    }

    // Thick bull neck & towering boxy T-Rex skull with huge snapping jaws
    let head_pivot = spawn_part_pivot(
        commands,
        torso,
        Vec3::new(0.0, 0.48, 1.88),
        Quat::from_rotation_x(-0.18),
        phase,
        PartKind::HeadBob {
            freq: gait_freq * 0.5,
            pitch_amp: 0.08,
            yaw_amp: 0.22,
            roll_amp: 0.05,
        },
    );
    spawn_mesh(
        commands,
        head_pivot,
        &assets.cylinder,
        &assets.trex_hide,
        Transform::from_xyz(0.0, 0.62, 0.30)
            .with_rotation(Quat::from_rotation_x(0.46))
            .with_scale(Vec3::new(1.08, 1.48, 1.12)),
        true,
    );
    // Colossal boxy cranium & deep upper snout
    spawn_mesh(
        commands,
        head_pivot,
        &assets.cube,
        &assets.trex_hide,
        Transform::from_xyz(0.0, 1.32, 0.92).with_scale(Vec3::new(1.18, 0.96, 1.28)),
        true,
    );
    spawn_mesh(
        commands,
        head_pivot,
        &assets.cube,
        &assets.trex_hide,
        Transform::from_xyz(0.0, 1.22, 1.92).with_scale(Vec3::new(0.92, 0.72, 1.28)),
        true,
    );
    // Dark brow crests + blazing amber predator eyes
    for side in [-1.0f32, 1.0] {
        spawn_mesh(
            commands,
            head_pivot,
            &assets.cube,
            &assets.trex_ridge,
            Transform::from_xyz(side * 0.56, 1.66, 1.16).with_scale(Vec3::new(0.24, 0.20, 0.68)),
            false,
        );
        spawn_mesh(
            commands,
            head_pivot,
            &assets.sphere,
            &assets.dino_eye,
            Transform::from_xyz(side * 0.58, 1.46, 1.18).with_scale(Vec3::splat(0.22)),
            false,
        );
    }
    // Upper jaw dagger teeth
    for &z_t in &[1.45, 1.75, 2.05, 2.34] {
        for side in [-1.0f32, 1.0] {
            spawn_mesh(
                commands,
                head_pivot,
                &assets.cone,
                &assets.bone,
                Transform::from_xyz(side * 0.36, 0.78, z_t)
                    .with_rotation(Quat::from_rotation_x(PI))
                    .with_scale(Vec3::new(0.11, 0.28, 0.11)),
                false,
            );
        }
    }
    // Massive hinged lower mandible snapping open & shut
    let jaw = spawn_part_pivot(
        commands,
        head_pivot,
        Vec3::new(0.0, 0.88, 0.92),
        Quat::IDENTITY,
        phase + 1.1,
        PartKind::JawSnap {
            freq: rng.range_f32(0.85, 1.15),
            max_open: 0.62,
            snap_sharpness: 2.8,
        },
    );
    spawn_mesh(
        commands,
        jaw,
        &assets.cube,
        &assets.trex_hide,
        Transform::from_xyz(0.0, -0.18, 0.82).with_scale(Vec3::new(0.84, 0.34, 1.68)),
        true,
    );
    spawn_mesh(
        commands,
        jaw,
        &assets.cube,
        &assets.mouth_inner,
        Transform::from_xyz(0.0, 0.02, 0.72).with_scale(Vec3::new(0.68, 0.14, 1.38)),
        false,
    );
    for &z_t in &[0.68, 1.02, 1.36] {
        for side in [-1.0f32, 1.0] {
            spawn_mesh(
                commands,
                jaw,
                &assets.cone,
                &assets.bone,
                Transform::from_xyz(side * 0.30, 0.06, z_t).with_scale(Vec3::new(0.10, 0.24, 0.10)),
                false,
            );
        }
    }

    // Thunderous pillar thighs & 3-toed stomp feet (bottom cleanly at y = 0.0)
    for (side, p_off) in [(-1.0f32, 0.0f32), (1.0, PI)] {
        let hip = spawn_part_pivot(
            commands,
            creature_root,
            Vec3::new(side * 0.98, 3.15, -0.22),
            Quat::IDENTITY,
            phase,
            PartKind::LimbSwing {
                freq: gait_freq,
                phase_offset: p_off,
                swing_x: 0.42,
                splay_z: 0.03 * side,
                lift_y: 0.18,
                limp: 0.0,
            },
        );
        // Huge muscular thigh
        spawn_mesh(
            commands,
            hip,
            &assets.capsule,
            &assets.trex_hide,
            Transform::from_xyz(0.0, -0.78, 0.14)
                .with_rotation(Quat::from_rotation_x(-0.22))
                .with_scale(Vec3::new(0.88, 0.92, 1.04)),
            true,
        );
        // Heavy digitigrade shin
        spawn_mesh(
            commands,
            hip,
            &assets.frustum,
            &assets.trex_hide,
            Transform::from_xyz(0.0, -2.06, -0.14)
                .with_rotation(Quat::from_rotation_x(PI + 0.18))
                .with_scale(Vec3::new(0.64, 1.56, 0.68)),
            true,
        );
        // Stomp foot planted at y = 0.0 (3.15 - 2.98 - 0.17 = 0.0)
        spawn_mesh(
            commands,
            hip,
            &assets.cube,
            &assets.trex_ridge,
            Transform::from_xyz(0.0, -2.98, 0.24).with_scale(Vec3::new(0.84, 0.34, 1.24)),
            true,
        );
        for toe_x in [-0.26f32, 0.0, 0.26] {
            spawn_mesh(
                commands,
                hip,
                &assets.cone,
                &assets.bone,
                Transform::from_xyz(toe_x, -2.98, 0.96)
                    .with_rotation(Quat::from_rotation_x(1.42))
                    .with_scale(Vec3::new(0.14, 0.36, 0.16)),
                false,
            );
        }
    }

    // Iconic tiny T-Rex forearms with twin claws
    for (side, p_off) in [(-1.0f32, PI), (1.0, 0.0f32)] {
        let shoulder = spawn_part_pivot(
            commands,
            torso,
            Vec3::new(side * 0.86, -0.32, 1.48),
            Quat::from_rotation_x(-0.78),
            phase,
            PartKind::LimbSwing {
                freq: gait_freq,
                phase_offset: p_off,
                swing_x: 0.24,
                splay_z: 0.06 * side,
                lift_y: 0.0,
                limp: 0.0,
            },
        );
        spawn_mesh(
            commands,
            shoulder,
            &assets.capsule,
            &assets.trex_hide,
            Transform::from_xyz(0.0, -0.34, 0.08).with_scale(Vec3::new(0.24, 0.34, 0.24)),
            false,
        );
        for c_off in [-0.06f32, 0.06] {
            spawn_mesh(
                commands,
                shoulder,
                &assets.cone,
                &assets.bone,
                Transform::from_xyz(c_off, -0.64, 0.20)
                    .with_rotation(Quat::from_rotation_x(1.35))
                    .with_scale(Vec3::new(0.07, 0.24, 0.07)),
                false,
            );
        }
    }

    // Massive 3-segment counter-balancing T-Rex tail (~6.2 m)
    let tail0 = spawn_part_pivot(
        commands,
        torso,
        Vec3::new(0.0, 0.18, -1.85),
        Quat::from_rotation_x(-0.16),
        phase,
        PartKind::TailWag {
            freq: gait_freq,
            lag: 0.0,
            yaw_amp: 0.20,
            pitch_amp: 0.035,
        },
    );
    spawn_mesh(
        commands,
        tail0,
        &assets.frustum,
        &assets.trex_hide,
        Transform::from_xyz(0.0, 0.0, -1.15)
            .with_rotation(Quat::from_rotation_x(-FRAC_PI_2))
            .with_scale(Vec3::new(1.34, 2.38, 1.24)),
        true,
    );
    let tail1 = spawn_part_pivot(
        commands,
        tail0,
        Vec3::new(0.0, 0.0, -2.25),
        Quat::IDENTITY,
        phase,
        PartKind::TailWag {
            freq: gait_freq,
            lag: 0.72,
            yaw_amp: 0.25,
            pitch_amp: 0.04,
        },
    );
    spawn_mesh(
        commands,
        tail1,
        &assets.frustum,
        &assets.trex_hide,
        Transform::from_xyz(0.0, 0.0, -1.05)
            .with_rotation(Quat::from_rotation_x(-FRAC_PI_2))
            .with_scale(Vec3::new(0.90, 2.15, 0.84)),
        true,
    );
    let tail2 = spawn_part_pivot(
        commands,
        tail1,
        Vec3::new(0.0, 0.0, -2.02),
        Quat::IDENTITY,
        phase,
        PartKind::TailWag {
            freq: gait_freq,
            lag: 1.45,
            yaw_amp: 0.30,
            pitch_amp: 0.05,
        },
    );
    spawn_mesh(
        commands,
        tail2,
        &assets.cone,
        &assets.trex_ridge,
        Transform::from_xyz(0.0, 0.0, -0.95)
            .with_rotation(Quat::from_rotation_x(-FRAC_PI_2))
            .with_scale(Vec3::new(0.58, 1.95, 0.56)),
        true,
    );
}

// ============================================================================
// 2. SUNSCORCH DESERT BIOME: 3 GIANT 14-SEGMENT BREACHING SANDWORMS
// ============================================================================

fn spawn_sandworm(
    commands: &mut Commands,
    world_root: Entity,
    assets: &CreatureAssets,
    rng: &mut SplitMix64,
    idx: usize,
    zone: SandwormZone,
) {
    const SEGMENTS: usize = 14;
    let phase = rng.range_f32(0.0, TAU);
    let dir_sign = if idx % 2 == 0 { 1.0 } else { -1.0 };
    let avg_r = (zone.rx + zone.rz) * 0.5;
    let speed = dir_sign * rng.range_f32(0.28, 0.35);
    let breach_height = rng.range_f32(9.2, 11.4);
    let dive_depth = rng.range_f32(5.2, 6.2);
    let slither_amp = rng.range_f32(2.0, 3.0);
    let slither_cycles = 4.0;
    // Arc spacing between adjacent armored rings (~2.2 m along the curve)
    let lag_step = dir_sign * (2.20 / avg_r.max(12.0));

    let worm_root = commands
        .spawn((
            Name::new(format!("Sandworm {idx}")),
            BiomeCreature {
                patrol: PatrolKind::SandwormAnchor { center: zone.center },
                phase,
                scale: 1.0,
            },
            Transform::from_xyz(zone.center.x, 0.0, zone.center.y),
            Visibility::default(),
            ChildOf(world_root),
        ))
        .id();

    for seg in 0..SEGMENTS {
        let u = seg as f32 / (SEGMENTS - 1) as f32;
        // Full colossal girth across head & forebody, gracefully tapering to an armored tail spire
        let diameter = if seg == 0 {
            4.55
        } else if u < 0.32 {
            4.70 - u * 0.55
        } else {
            let tail_t = (u - 0.32) / 0.68;
            4.52 * (1.0 - 0.72 * tail_t.powf(1.25))
        };
        let seg_len = if seg == 0 { 2.55 } else { 2.50 - u * 0.45 };
        let seg_lag = seg as f32 * lag_step;

        let seg_entity = commands
            .spawn((
                Transform::default(),
                Visibility::default(),
                CreaturePart {
                    base_pos: Vec3::ZERO,
                    base_rot: Quat::IDENTITY,
                    phase,
                    kind: PartKind::WormSegment {
                        rx: zone.rx,
                        rz: zone.rz,
                        rot_sin: zone.rot_sin,
                        rot_cos: zone.rot_cos,
                        speed,
                        seg_lag,
                        breach_cycles: zone.breach_cycles,
                        breach_height,
                        dive_depth,
                        slither_amp,
                        slither_cycles,
                        base_scale: Vec3::ONE,
                        is_head: seg == 0,
                    },
                },
                ChildOf(worm_root),
            ))
            .id();

        if seg == 0 {
            // Armored head carapace + wide beveled chitin collar
            spawn_mesh(
                commands,
                seg_entity,
                &assets.cylinder,
                &assets.worm_armor,
                Transform::from_xyz(0.0, 0.0, -0.10)
                    .with_rotation(Quat::from_rotation_x(FRAC_PI_2))
                    .with_scale(Vec3::new(diameter, seg_len, diameter)),
                true,
            );
            spawn_mesh(
                commands,
                seg_entity,
                &assets.torus,
                &assets.worm_ridge,
                Transform::from_xyz(0.0, 0.0, seg_len * 0.34)
                    .with_rotation(Quat::from_rotation_x(FRAC_PI_2))
                    .with_scale(Vec3::new(diameter * 1.08, diameter * 0.42, diameter * 1.08)),
                true,
            );
            spawn_mesh(
                commands,
                seg_entity,
                &assets.torus,
                &assets.worm_ridge,
                Transform::from_xyz(0.0, 0.0, -seg_len * 0.32)
                    .with_rotation(Quat::from_rotation_x(FRAC_PI_2))
                    .with_scale(Vec3::new(diameter * 1.06, diameter * 0.34, diameter * 1.06)),
                false,
            );
            // Abyssal dark crimson recessed maw gullet
            spawn_mesh(
                commands,
                seg_entity,
                &assets.cylinder,
                &assets.worm_maw,
                Transform::from_xyz(0.0, 0.0, seg_len * 0.22)
                    .with_rotation(Quat::from_rotation_x(FRAC_PI_2))
                    .with_scale(Vec3::new(diameter * 0.78, seg_len * 0.65, diameter * 0.78)),
                false,
            );

            // Outer ring of 12 razor-sharp inward-curving ivory maw teeth
            let outer_r = diameter * 0.41;
            let tooth_z = seg_len * 0.56;
            for k in 0..12 {
                let theta = (k as f32 / 12.0) * TAU;
                let radial = Vec3::new(theta.cos(), theta.sin(), 0.0);
                let dir = (Vec3::Z * 0.88 - radial * 0.47).normalize();
                spawn_mesh(
                    commands,
                    seg_entity,
                    &assets.cone,
                    &assets.bone,
                    Transform::from_translation(radial * outer_r + Vec3::Z * tooth_z)
                        .with_rotation(Quat::from_rotation_arc(Vec3::Y, dir))
                        .with_scale(Vec3::new(0.38, 1.30, 0.38)),
                    false,
                );
            }
            // Inner pharyngeal ring of 6 wicked fangs inside the throat
            let inner_r = diameter * 0.27;
            let inner_z = seg_len * 0.32;
            for k in 0..6 {
                let theta = ((k as f32 + 0.5) / 6.0) * TAU;
                let radial = Vec3::new(theta.cos(), theta.sin(), 0.0);
                let dir = (Vec3::Z * 0.62 - radial * 0.78).normalize();
                spawn_mesh(
                    commands,
                    seg_entity,
                    &assets.cone,
                    &assets.bone,
                    Transform::from_translation(radial * inner_r + Vec3::Z * inner_z)
                        .with_rotation(Quat::from_rotation_arc(Vec3::Y, dir))
                        .with_scale(Vec3::new(0.28, 0.92, 0.28)),
                    false,
                );
            }
        } else {
            // Alternating slightly tapered chitin plate + raised dark armored rib ring
            let ring_mat = if seg % 2 == 1 { &assets.worm_armor } else { &assets.worm_belly };
            if seg == SEGMENTS - 1 {
                // Armored conical tail tip
                spawn_mesh(
                    commands,
                    seg_entity,
                    &assets.cone,
                    &assets.worm_ridge,
                    Transform::from_xyz(0.0, 0.0, -0.25)
                        .with_rotation(Quat::from_rotation_x(-FRAC_PI_2))
                        .with_scale(Vec3::new(diameter * 1.15, seg_len * 1.45, diameter * 1.15)),
                    true,
                );
            } else {
                spawn_mesh(
                    commands,
                    seg_entity,
                    &assets.frustum,
                    ring_mat,
                    Transform::from_xyz(0.0, 0.0, 0.0)
                        .with_rotation(Quat::from_rotation_x(-FRAC_PI_2))
                        .with_scale(Vec3::new(diameter, seg_len, diameter)),
                    true,
                );
                // Raised overlapping armored ring collar
                spawn_mesh(
                    commands,
                    seg_entity,
                    &assets.torus,
                    &assets.worm_ridge,
                    Transform::from_xyz(0.0, 0.0, seg_len * 0.16)
                        .with_rotation(Quat::from_rotation_x(FRAC_PI_2))
                        .with_scale(Vec3::new(diameter * 1.07, diameter * 0.34, diameter * 1.07)),
                    false,
                );
                // Dorsal sand-keel ridge spike
                spawn_mesh(
                    commands,
                    seg_entity,
                    &assets.cone,
                    &assets.worm_ridge,
                    Transform::from_xyz(0.0, diameter * 0.50, 0.0)
                        .with_rotation(Quat::from_rotation_x(-0.35))
                        .with_scale(Vec3::new(diameter * 0.18, diameter * 0.30, diameter * 0.34)),
                    false,
                );
            }
        }
    }
}

// ============================================================================
// 3. SNOW / WHITEOUT BIOME: 5 HULKING YETIS + 3 POLAR BEARS
// ============================================================================

fn spawn_yeti(
    commands: &mut Commands,
    world_root: Entity,
    assets: &CreatureAssets,
    rng: &mut SplitMix64,
    idx: usize,
    plan: PatrolPlan,
    scale: f32,
) {
    let phase = rng.range_f32(0.0, TAU);
    let dir_sign = if rng.chance(0.5) { 1.0 } else { -1.0 };
    let avg_r = (plan.rx + plan.rz) * 0.5;
    let linear_speed = rng.range_f32(3.0, 4.0);
    let loop_speed = dir_sign * (linear_speed / avg_r.max(4.0)).clamp(0.18, 0.55);
    let gait_freq = rng.range_f32(3.1, 3.8);

    let creature_root = commands
        .spawn((
            Name::new(format!("Yeti {idx}")),
            BiomeCreature {
                patrol: PatrolKind::Ground {
                    center: plan.center,
                    rx: plan.rx,
                    rz: plan.rz,
                    lobe_x: plan.lobe_x,
                    lobe_z: plan.lobe_z,
                    skew: plan.skew,
                    rot_sin: plan.rot_sin,
                    rot_cos: plan.rot_cos,
                    loop_speed,
                    gait_freq,
                    bob_amp: 0.20,
                    bank_gain: 0.24,
                    max_bank: 0.14,
                    base_y: 0.0,
                    gait: GaitFlavor::Yeti,
                },
                phase,
                scale,
            },
            Transform::from_xyz(plan.center.x, 0.0, plan.center.y),
            Visibility::default(),
            ChildOf(world_root),
        ))
        .id();

    // Massive hunched upper body & broad frosty white shoulders (~2.8 m wide!)
    let torso = spawn_part_pivot(
        commands,
        creature_root,
        Vec3::new(0.0, 2.08, 0.05),
        Quat::from_rotation_x(0.16),
        phase,
        PartKind::TorsoSway {
            freq: gait_freq,
            pitch_amp: 0.05,
            roll_amp: 0.08,
            yaw_amp: 0.11,
            bob_y: 0.05,
        },
    );
    // Thick barrel chest
    spawn_mesh(
        commands,
        torso,
        &assets.capsule,
        &assets.yeti_fur,
        Transform::from_xyz(0.0, 0.05, 0.0).with_scale(Vec3::new(1.75, 0.96, 1.32)),
        true,
    );
    // Massive broad snow-fur shoulder mantle
    spawn_mesh(
        commands,
        torso,
        &assets.capsule,
        &assets.yeti_fur,
        Transform::from_xyz(0.0, 0.80, 0.06)
            .with_rotation(Quat::from_rotation_z(FRAC_PI_2))
            .with_scale(Vec3::new(1.10, 1.38, 1.18)),
        true,
    );
    // Contrasting frost-slate chest plate so the Yeti pops against bright snow
    spawn_mesh(
        commands,
        torso,
        &assets.cube,
        &assets.yeti_skin,
        Transform::from_xyz(0.0, 0.10, 0.56).with_scale(Vec3::new(1.02, 1.05, 0.34)),
        false,
    );
    // Glacial frost ice-horn crests on the hulking shoulders
    for side in [-1.0f32, 1.0] {
        spawn_mesh(
            commands,
            torso,
            &assets.cone,
            &assets.yeti_horn,
            Transform::from_xyz(side * 0.96, 1.24, -0.06)
                .with_rotation(Quat::from_rotation_z(-side * 0.52) * Quat::from_rotation_x(-0.24))
                .with_scale(Vec3::new(0.28, 0.68, 0.28)),
            false,
        );
    }

    // Low-set snarling Yeti head with blazing ice-blue glowing eyes
    let head = spawn_part_pivot(
        commands,
        torso,
        Vec3::new(0.0, 1.16, 0.48),
        Quat::from_rotation_x(-0.14),
        phase,
        PartKind::HeadBob {
            freq: gait_freq * 0.5,
            pitch_amp: 0.07,
            yaw_amp: 0.24,
            roll_amp: 0.06,
        },
    );
    spawn_mesh(
        commands,
        head,
        &assets.sphere,
        &assets.yeti_fur,
        Transform::from_xyz(0.0, 0.20, 0.0).with_scale(Vec3::new(0.96, 0.92, 0.92)),
        true,
    );
    // Deep slate-frost ape face & heavy jutting brow
    spawn_mesh(
        commands,
        head,
        &assets.cube,
        &assets.yeti_skin,
        Transform::from_xyz(0.0, 0.12, 0.36).with_scale(Vec3::new(0.62, 0.56, 0.32)),
        false,
    );
    spawn_mesh(
        commands,
        head,
        &assets.cube,
        &assets.yeti_fur,
        Transform::from_xyz(0.0, 0.38, 0.42).with_scale(Vec3::new(0.74, 0.18, 0.28)),
        false,
    );
    // Piercing glowing ice-blue eyes
    for side in [-1.0f32, 1.0] {
        spawn_mesh(
            commands,
            head,
            &assets.sphere,
            &assets.yeti_ice_eye,
            Transform::from_xyz(side * 0.18, 0.24, 0.50).with_scale(Vec3::splat(0.14)),
            false,
        );
    }
    // Roaring fanged Yeti jaw
    let jaw = spawn_part_pivot(
        commands,
        head,
        Vec3::new(0.0, -0.06, 0.26),
        Quat::IDENTITY,
        phase + 0.8,
        PartKind::JawSnap {
            freq: rng.range_f32(0.75, 1.05),
            max_open: 0.42,
            snap_sharpness: 1.8,
        },
    );
    spawn_mesh(
        commands,
        jaw,
        &assets.cube,
        &assets.yeti_skin,
        Transform::from_xyz(0.0, -0.08, 0.18).with_scale(Vec3::new(0.50, 0.18, 0.36)),
        false,
    );
    for side in [-1.0f32, 1.0] {
        spawn_mesh(
            commands,
            jaw,
            &assets.cone,
            &assets.bone,
            Transform::from_xyz(side * 0.16, 0.06, 0.30).with_scale(Vec3::new(0.08, 0.20, 0.08)),
            false,
        );
    }

    // Articulated heavy swinging gorilla-like Yeti arms
    for (side, p_off) in [(-1.0f32, PI), (1.0, 0.0f32)] {
        let shoulder = spawn_part_pivot(
            commands,
            torso,
            Vec3::new(side * 1.18, 0.72, 0.12),
            Quat::from_rotation_z(side * 0.12),
            phase,
            PartKind::LimbSwing {
                freq: gait_freq,
                phase_offset: p_off,
                swing_x: 0.58,
                splay_z: 0.07 * side,
                lift_y: 0.0,
                limp: 0.0,
            },
        );
        // Huge shaggy upper arm
        spawn_mesh(
            commands,
            shoulder,
            &assets.capsule,
            &assets.yeti_fur,
            Transform::from_xyz(0.0, -0.56, 0.0).with_scale(Vec3::new(0.56, 0.58, 0.56)),
            true,
        );
        // Massive club-like forearm angled slightly forward
        spawn_mesh(
            commands,
            shoulder,
            &assets.capsule,
            &assets.yeti_fur,
            Transform::from_xyz(0.0, -1.42, 0.18)
                .with_rotation(Quat::from_rotation_x(-0.24))
                .with_scale(Vec3::new(0.64, 0.58, 0.64)),
            true,
        );
        // Frost-slate clawed fist
        spawn_mesh(
            commands,
            shoulder,
            &assets.cube,
            &assets.yeti_skin,
            Transform::from_xyz(0.0, -2.02, 0.32).with_scale(Vec3::new(0.50, 0.42, 0.54)),
            false,
        );
        for c_x in [-0.15f32, 0.0, 0.15] {
            spawn_mesh(
                commands,
                shoulder,
                &assets.cone,
                &assets.yeti_horn,
                Transform::from_xyz(c_x, -2.26, 0.48)
                    .with_rotation(Quat::from_rotation_x(2.65))
                    .with_scale(Vec3::new(0.08, 0.28, 0.08)),
                false,
            );
        }
    }

    // Heavy pillar snow-stomping legs (feet bottom cleanly at y = 0.0)
    for (side, p_off) in [(-1.0f32, 0.0f32), (1.0, PI)] {
        let hip = spawn_part_pivot(
            commands,
            creature_root,
            Vec3::new(side * 0.58, 1.38, 0.0),
            Quat::IDENTITY,
            phase,
            PartKind::LimbSwing {
                freq: gait_freq,
                phase_offset: p_off,
                swing_x: 0.40,
                splay_z: 0.03 * side,
                lift_y: 0.10,
                limp: 0.0,
            },
        );
        spawn_mesh(
            commands,
            hip,
            &assets.capsule,
            &assets.yeti_fur,
            Transform::from_xyz(0.0, -0.58, 0.0).with_scale(Vec3::new(0.62, 0.62, 0.64)),
            true,
        );
        // Wide snow-stomping Yeti foot (1.38 - 1.26 - 0.12 = 0.0)
        spawn_mesh(
            commands,
            hip,
            &assets.cube,
            &assets.yeti_skin,
            Transform::from_xyz(0.0, -1.26, 0.14).with_scale(Vec3::new(0.62, 0.24, 0.86)),
            true,
        );
    }
}

fn spawn_polar_bear(
    commands: &mut Commands,
    world_root: Entity,
    assets: &CreatureAssets,
    rng: &mut SplitMix64,
    idx: usize,
    plan: PatrolPlan,
    scale: f32,
) {
    let phase = rng.range_f32(0.0, TAU);
    let dir_sign = if rng.chance(0.5) { 1.0 } else { -1.0 };
    let avg_r = (plan.rx + plan.rz) * 0.5;
    let linear_speed = rng.range_f32(3.6, 4.8);
    let loop_speed = dir_sign * (linear_speed / avg_r.max(4.0)).clamp(0.20, 0.60);
    let gait_freq = rng.range_f32(3.8, 4.6);

    let creature_root = commands
        .spawn((
            Name::new(format!("PolarBear {idx}")),
            BiomeCreature {
                patrol: PatrolKind::Ground {
                    center: plan.center,
                    rx: plan.rx,
                    rz: plan.rz,
                    lobe_x: plan.lobe_x,
                    lobe_z: plan.lobe_z,
                    skew: plan.skew,
                    rot_sin: plan.rot_sin,
                    rot_cos: plan.rot_cos,
                    loop_speed,
                    gait_freq,
                    bob_amp: 0.10,
                    bank_gain: 0.26,
                    max_bank: 0.15,
                    base_y: 0.0,
                    gait: GaitFlavor::PolarBear,
                },
                phase,
                scale,
            },
            Transform::from_xyz(plan.center.x, 0.0, plan.center.y),
            Visibility::default(),
            ChildOf(world_root),
        ))
        .id();

    // Elongated powerful quadruped bear torso + shoulder hump + stubby tail
    let torso = spawn_part_pivot(
        commands,
        creature_root,
        Vec3::new(0.0, 1.26, 0.0),
        Quat::IDENTITY,
        phase,
        PartKind::TorsoSway {
            freq: gait_freq,
            pitch_amp: 0.03,
            roll_amp: 0.06,
            yaw_amp: 0.06,
            bob_y: 0.03,
        },
    );
    spawn_mesh(
        commands,
        torso,
        &assets.capsule,
        &assets.polar_fur,
        Transform::from_xyz(0.0, 0.0, 0.0)
            .with_rotation(Quat::from_rotation_x(FRAC_PI_2))
            .with_scale(Vec3::new(1.18, 1.32, 1.12)),
        true,
    );
    // Muscular arctic shoulder hump & rounded hindquarters
    spawn_mesh(
        commands,
        torso,
        &assets.sphere,
        &assets.polar_fur,
        Transform::from_xyz(0.0, 0.24, 0.62).with_scale(Vec3::new(1.14, 0.96, 1.04)),
        true,
    );
    spawn_mesh(
        commands,
        torso,
        &assets.sphere,
        &assets.polar_fur,
        Transform::from_xyz(0.0, 0.12, -0.78).with_scale(Vec3::new(1.12, 0.98, 1.06)),
        true,
    );
    // Stubby white bear tail
    spawn_mesh(
        commands,
        torso,
        &assets.sphere,
        &assets.polar_fur,
        Transform::from_xyz(0.0, 0.18, -1.36).with_scale(Vec3::splat(0.28)),
        false,
    );

    // Bear neck, elongated snout, rounded ears & dark glossy nose
    let head = spawn_part_pivot(
        commands,
        torso,
        Vec3::new(0.0, 0.16, 1.16),
        Quat::IDENTITY,
        phase,
        PartKind::HeadBob {
            freq: gait_freq * 0.5,
            pitch_amp: 0.08,
            yaw_amp: 0.20,
            roll_amp: 0.05,
        },
    );
    spawn_mesh(
        commands,
        head,
        &assets.capsule,
        &assets.polar_fur,
        Transform::from_xyz(0.0, 0.06, 0.18)
            .with_rotation(Quat::from_rotation_x(1.35))
            .with_scale(Vec3::new(0.68, 0.42, 0.68)),
        true,
    );
    spawn_mesh(
        commands,
        head,
        &assets.sphere,
        &assets.polar_fur,
        Transform::from_xyz(0.0, 0.12, 0.52).with_scale(Vec3::new(0.66, 0.60, 0.68)),
        true,
    );
    // Tapered bear muzzle
    spawn_mesh(
        commands,
        head,
        &assets.frustum,
        &assets.polar_fur,
        Transform::from_xyz(0.0, 0.05, 0.96)
            .with_rotation(Quat::from_rotation_x(FRAC_PI_2))
            .with_scale(Vec3::new(0.42, 0.56, 0.36)),
        true,
    );
    // Glossy black nose + beady eyes + rounded ears
    spawn_mesh(
        commands,
        head,
        &assets.sphere,
        &assets.dark_feature,
        Transform::from_xyz(0.0, 0.08, 1.24).with_scale(Vec3::new(0.18, 0.14, 0.14)),
        false,
    );
    for side in [-1.0f32, 1.0] {
        spawn_mesh(
            commands,
            head,
            &assets.sphere,
            &assets.dark_feature,
            Transform::from_xyz(side * 0.22, 0.22, 0.76).with_scale(Vec3::splat(0.09)),
            false,
        );
        spawn_mesh(
            commands,
            head,
            &assets.sphere,
            &assets.polar_fur,
            Transform::from_xyz(side * 0.26, 0.38, 0.40).with_scale(Vec3::new(0.18, 0.18, 0.12)),
            false,
        );
    }
    // Articulated lower jaw
    let jaw = spawn_part_pivot(
        commands,
        head,
        Vec3::new(0.0, -0.08, 0.64),
        Quat::IDENTITY,
        phase + 0.5,
        PartKind::JawSnap {
            freq: rng.range_f32(0.8, 1.1),
            max_open: 0.30,
            snap_sharpness: 1.6,
        },
    );
    spawn_mesh(
        commands,
        jaw,
        &assets.cube,
        &assets.polar_fur,
        Transform::from_xyz(0.0, -0.04, 0.24).with_scale(Vec3::new(0.28, 0.12, 0.46)),
        false,
    );

    // 4 sturdy quadrupedal bear legs with realistic diagonal gait phase offsets (feet at y = 0.0)
    let legs = [
        (-0.46f32, 0.84f32, 0.0f32),        // Front-Right
        (0.46, 0.84, PI),                   // Front-Left
        (-0.46, -0.84, PI + 0.35),          // Back-Right
        (0.46, -0.84, 0.35),                // Back-Left
    ];
    for (lx, lz, p_off) in legs {
        let leg = spawn_part_pivot(
            commands,
            creature_root,
            Vec3::new(lx, 1.02, lz),
            Quat::IDENTITY,
            phase,
            PartKind::LimbSwing {
                freq: gait_freq,
                phase_offset: p_off,
                swing_x: 0.42,
                splay_z: 0.02 * lx.signum(),
                lift_y: 0.06,
                limp: 0.0,
            },
        );
        spawn_mesh(
            commands,
            leg,
            &assets.capsule,
            &assets.polar_fur,
            Transform::from_xyz(0.0, -0.44, 0.0).with_scale(Vec3::new(0.42, 0.44, 0.44)),
            true,
        );
        // Wide bear paw resting cleanly at y = 0.0 (1.02 - 0.93 - 0.09 = 0.0)
        spawn_mesh(
            commands,
            leg,
            &assets.cube,
            &assets.polar_fur,
            Transform::from_xyz(0.0, -0.93, 0.08).with_scale(Vec3::new(0.42, 0.18, 0.56)),
            true,
        );
        spawn_mesh(
            commands,
            leg,
            &assets.cube,
            &assets.dark_feature,
            Transform::from_xyz(0.0, -0.96, 0.34).with_scale(Vec3::new(0.32, 0.09, 0.10)),
            false,
        );
    }
}

// ============================================================================
// 4. RADIOACTIVE WASTELAND BIOME: 8 SHAMBLING ZOMBIES + 4 RADIOACTIVE GHOULS
// ============================================================================

fn spawn_zombie(
    commands: &mut Commands,
    world_root: Entity,
    assets: &CreatureAssets,
    rng: &mut SplitMix64,
    idx: usize,
    plan: PatrolPlan,
    scale: f32,
) {
    let phase = rng.range_f32(0.0, TAU);
    let dir_sign = if rng.chance(0.5) { 1.0 } else { -1.0 };
    let avg_r = (plan.rx + plan.rz) * 0.5;
    let linear_speed = rng.range_f32(1.4, 2.2);
    let loop_speed = dir_sign * (linear_speed / avg_r.max(3.0)).clamp(0.14, 0.45);
    let gait_freq = rng.range_f32(2.6, 3.5);
    let limp_side = if idx % 2 == 0 { 1.0f32 } else { -1.0 };

    let creature_root = commands
        .spawn((
            Name::new(format!("Zombie {idx}")),
            BiomeCreature {
                patrol: PatrolKind::Ground {
                    center: plan.center,
                    rx: plan.rx,
                    rz: plan.rz,
                    lobe_x: plan.lobe_x,
                    lobe_z: plan.lobe_z,
                    skew: plan.skew,
                    rot_sin: plan.rot_sin,
                    rot_cos: plan.rot_cos,
                    loop_speed,
                    gait_freq,
                    bob_amp: 0.11,
                    bank_gain: 0.18,
                    max_bank: 0.12,
                    base_y: 0.0,
                    gait: GaitFlavor::Zombie,
                },
                phase,
                scale,
            },
            Transform::from_xyz(plan.center.x, 0.0, plan.center.y),
            Visibility::default(),
            ChildOf(world_root),
        ))
        .id();

    // Hunched asymmetric undead torso in tattered dark wasteland rags
    let torso = spawn_part_pivot(
        commands,
        creature_root,
        Vec3::new(0.0, 1.02, 0.0),
        Quat::from_rotation_x(0.28) * Quat::from_rotation_z(0.10 * limp_side),
        phase,
        PartKind::TorsoSway {
            freq: gait_freq,
            pitch_amp: 0.07,
            roll_amp: 0.10,
            yaw_amp: 0.12,
            bob_y: 0.02,
        },
    );
    // Tattered coat torso + exposed decayed olive shoulder patch
    spawn_mesh(
        commands,
        torso,
        &assets.cube,
        &assets.zombie_rag,
        Transform::from_xyz(0.0, 0.34, 0.0).with_scale(Vec3::new(0.56, 0.72, 0.32)),
        true,
    );
    spawn_mesh(
        commands,
        torso,
        &assets.cube,
        &assets.zombie_skin,
        Transform::from_xyz(0.14 * limp_side, 0.56, 0.08).with_scale(Vec3::new(0.26, 0.24, 0.22)),
        false,
    );
    // Hunched upper back / collar
    spawn_mesh(
        commands,
        torso,
        &assets.sphere,
        &assets.zombie_rag,
        Transform::from_xyz(0.0, 0.62, -0.08).with_scale(Vec3::new(0.56, 0.32, 0.36)),
        false,
    );

    // Lolling decayed zombie head with sickly glowing eyes
    let head = spawn_part_pivot(
        commands,
        torso,
        Vec3::new(0.0, 0.76, 0.10),
        Quat::from_rotation_x(-0.14) * Quat::from_rotation_z(-0.22 * limp_side),
        phase + 0.3,
        PartKind::HeadBob {
            freq: gait_freq * 0.7,
            pitch_amp: 0.12,
            yaw_amp: 0.18,
            roll_amp: 0.14,
        },
    );
    spawn_mesh(
        commands,
        head,
        &assets.sphere,
        &assets.zombie_skin,
        Transform::from_xyz(0.0, 0.18, 0.02).with_scale(Vec3::new(0.38, 0.42, 0.38)),
        true,
    );
    spawn_mesh(
        commands,
        head,
        &assets.cube,
        &assets.mouth_inner,
        Transform::from_xyz(0.0, 0.04, 0.17).with_scale(Vec3::new(0.16, 0.10, 0.08)),
        false,
    );
    for side in [-1.0f32, 1.0] {
        spawn_mesh(
            commands,
            head,
            &assets.sphere,
            &assets.zombie_eye,
            Transform::from_xyz(side * 0.09, 0.21, 0.18).with_scale(Vec3::splat(0.065)),
            false,
        );
    }

    // Outstretched twitching undead arms reaching straight ahead (+Z)
    for (side, p_off) in [(-1.0f32, 0.0f32), (1.0, 1.8)] {
        let droop = if side * limp_side > 0.0 { -0.06 } else { 0.04 };
        let arm = spawn_part_pivot(
            commands,
            torso,
            Vec3::new(side * 0.36, 0.60 + droop, 0.08),
            // Rotate hanging -Y arm by -1.48 rad around X so it points straight out toward +Z!
            Quat::from_rotation_x(-1.48 + droop) * Quat::from_rotation_y(-side * 0.10),
            phase,
            PartKind::ZombieArm {
                freq: gait_freq,
                phase_offset: p_off,
                side,
            },
        );
        // Ragged sleeve upper arm + decayed gaunt forearm + grasping hand
        spawn_mesh(
            commands,
            arm,
            &assets.cylinder,
            &assets.zombie_rag,
            Transform::from_xyz(0.0, -0.22, 0.0).with_scale(Vec3::new(0.16, 0.42, 0.16)),
            true,
        );
        spawn_mesh(
            commands,
            arm,
            &assets.capsule,
            &assets.zombie_skin,
            Transform::from_xyz(0.0, -0.58, 0.04)
                .with_rotation(Quat::from_rotation_x(-0.18))
                .with_scale(Vec3::new(0.13, 0.22, 0.13)),
            true,
        );
        spawn_mesh(
            commands,
            arm,
            &assets.cube,
            &assets.zombie_skin,
            Transform::from_xyz(0.0, -0.82, 0.08).with_scale(Vec3::new(0.14, 0.16, 0.10)),
            false,
        );
    }

    // Uneven shambling legs: one stiff dragging leg, one lurching step (feet at y = 0.0)
    for (side, p_off) in [(-1.0f32, 0.0f32), (1.0, PI)] {
        let is_drag = side * limp_side > 0.0;
        let hip = spawn_part_pivot(
            commands,
            creature_root,
            Vec3::new(side * 0.18, 0.96, 0.0),
            Quat::IDENTITY,
            phase,
            PartKind::LimbSwing {
                freq: gait_freq,
                phase_offset: p_off,
                swing_x: if is_drag { 0.22 } else { 0.54 },
                splay_z: if is_drag { 0.08 * side } else { 0.02 * side },
                lift_y: if is_drag { 0.01 } else { 0.07 },
                limp: if is_drag { 0.28 } else { 0.10 },
            },
        );
        spawn_mesh(
            commands,
            hip,
            &assets.cylinder,
            &assets.zombie_rag,
            Transform::from_xyz(0.0, -0.44, 0.0).with_scale(Vec3::new(0.20, 0.84, 0.20)),
            true,
        );
        // Dragging foot resting at y = 0.0 (0.96 - 0.90 - 0.06 = 0.0)
        spawn_mesh(
            commands,
            hip,
            &assets.cube,
            &assets.dark_feature,
            Transform::from_xyz(0.0, -0.90, 0.07).with_scale(Vec3::new(0.20, 0.12, 0.32)),
            false,
        );
    }
}

fn spawn_ghoul(
    commands: &mut Commands,
    world_root: Entity,
    assets: &CreatureAssets,
    rng: &mut SplitMix64,
    idx: usize,
    plan: PatrolPlan,
    scale: f32,
) {
    let phase = rng.range_f32(0.0, TAU);
    let dir_sign = if idx % 2 == 0 { 1.0 } else { -1.0 };
    let avg_r = (plan.rx + plan.rz) * 0.5;
    let linear_speed = rng.range_f32(5.4, 6.8);
    let loop_speed = dir_sign * (linear_speed / avg_r.max(3.5)).clamp(0.28, 0.85);
    let gait_freq = rng.range_f32(6.4, 7.6);

    let creature_root = commands
        .spawn((
            Name::new(format!("RadioactiveGhoul {idx}")),
            BiomeCreature {
                patrol: PatrolKind::Ground {
                    center: plan.center,
                    rx: plan.rx,
                    rz: plan.rz,
                    lobe_x: plan.lobe_x,
                    lobe_z: plan.lobe_z,
                    skew: plan.skew,
                    rot_sin: plan.rot_sin,
                    rot_cos: plan.rot_cos,
                    loop_speed,
                    gait_freq,
                    bob_amp: 0.14,
                    bank_gain: 0.36,
                    max_bank: 0.26,
                    base_y: 0.0,
                    gait: GaitFlavor::Ghoul,
                },
                phase,
                scale,
            },
            Transform::from_xyz(plan.center.x, 0.0, plan.center.y),
            Visibility::default(),
            ChildOf(world_root),
        ))
        .id();

    // Deeply crouched gaunt irradiated predator torso studded with glowing toxic nodules
    let torso = spawn_part_pivot(
        commands,
        creature_root,
        Vec3::new(0.0, 1.04, 0.04),
        Quat::from_rotation_x(0.68),
        phase,
        PartKind::TorsoSway {
            freq: gait_freq,
            pitch_amp: 0.07,
            roll_amp: 0.07,
            yaw_amp: 0.09,
            bob_y: 0.03,
        },
    );
    spawn_mesh(
        commands,
        torso,
        &assets.capsule,
        &assets.ghoul_skin,
        Transform::from_xyz(0.0, 0.24, 0.0).with_scale(Vec3::new(0.56, 0.44, 0.38)),
        true,
    );
    spawn_mesh(
        commands,
        torso,
        &assets.cube,
        &assets.ghoul_skin,
        Transform::from_xyz(0.0, 0.48, 0.04).with_scale(Vec3::new(0.68, 0.28, 0.36)),
        true,
    );

    // Blazing emissive toxic-green radioactive dorsal spines & pulsing nodules
    for (k, &(y_off, z_off, sz)) in [
        (0.08f32, -0.22f32, 0.18f32),
        (0.30, -0.24, 0.24),
        (0.52, -0.22, 0.28),
        (0.66, -0.14, 0.20),
    ]
    .iter()
    .enumerate()
    {
        let base_scale = Vec3::new(sz, sz * 1.45, sz);
        commands.spawn((
            Mesh3d(assets.cone.clone()),
            MeshMaterial3d(assets.ghoul_glow.clone()),
            Transform::from_xyz(0.0, y_off, z_off)
                .with_rotation(Quat::from_rotation_x(-1.15))
                .with_scale(base_scale),
            NotShadowCaster,
            CreaturePart {
                base_pos: Vec3::new(0.0, y_off, z_off),
                base_rot: Quat::from_rotation_x(-1.15),
                phase: phase + k as f32 * 0.9,
                kind: PartKind::PulseNode {
                    freq: 5.5,
                    amp: 0.22,
                    base_scale,
                },
            },
            ChildOf(torso),
        ));
    }
    // Glowing green radiation pustules on shoulders
    for side in [-1.0f32, 1.0] {
        spawn_mesh(
            commands,
            torso,
            &assets.sphere,
            &assets.ghoul_glow,
            Transform::from_xyz(side * 0.30, 0.56, -0.06).with_scale(Vec3::splat(0.16)),
            false,
        );
    }

    // Snarling mutant skull with blazing emissive toxic-green eyes
    let head = spawn_part_pivot(
        commands,
        torso,
        Vec3::new(0.0, 0.72, 0.16),
        Quat::from_rotation_x(-0.56),
        phase,
        PartKind::HeadBob {
            freq: gait_freq * 0.5,
            pitch_amp: 0.10,
            yaw_amp: 0.26,
            roll_amp: 0.08,
        },
    );
    spawn_mesh(
        commands,
        head,
        &assets.sphere,
        &assets.ghoul_skin,
        Transform::from_xyz(0.0, 0.14, 0.08).with_scale(Vec3::new(0.40, 0.38, 0.44)),
        true,
    );
    spawn_mesh(
        commands,
        head,
        &assets.cube,
        &assets.ghoul_skin,
        Transform::from_xyz(0.0, 0.02, 0.24).with_scale(Vec3::new(0.28, 0.18, 0.24)),
        false,
    );
    // Blazing toxic green ghoul eyes & glowing mouth slit
    for side in [-1.0f32, 1.0] {
        spawn_mesh(
            commands,
            head,
            &assets.sphere,
            &assets.ghoul_glow,
            Transform::from_xyz(side * 0.11, 0.18, 0.27).with_scale(Vec3::splat(0.095)),
            false,
        );
    }
    spawn_mesh(
        commands,
        head,
        &assets.cube,
        &assets.ghoul_glow,
        Transform::from_xyz(0.0, -0.02, 0.35).with_scale(Vec3::new(0.18, 0.045, 0.06)),
        false,
    );

    // Long predatory glowing-clawed ghoul arms that lunge forward on every leap
    for side in [-1.0f32, 1.0] {
        let arm = spawn_part_pivot(
            commands,
            creature_root,
            Vec3::new(side * 0.38, 1.32, 0.38),
            Quat::from_rotation_x(-0.62),
            phase,
            PartKind::GhoulArm { gait_freq, side },
        );
        spawn_mesh(
            commands,
            arm,
            &assets.capsule,
            &assets.ghoul_skin,
            Transform::from_xyz(0.0, -0.34, 0.0).with_scale(Vec3::new(0.15, 0.34, 0.15)),
            true,
        );
        // Glowing radioactive forearm vein ring
        spawn_mesh(
            commands,
            arm,
            &assets.torus,
            &assets.ghoul_glow,
            Transform::from_xyz(0.0, -0.58, 0.08).with_scale(Vec3::new(0.18, 0.14, 0.18)),
            false,
        );
        spawn_mesh(
            commands,
            arm,
            &assets.capsule,
            &assets.ghoul_skin,
            Transform::from_xyz(0.0, -0.78, 0.14)
                .with_rotation(Quat::from_rotation_x(-0.28))
                .with_scale(Vec3::new(0.13, 0.28, 0.13)),
            true,
        );
        // 3 long glowing toxic-green slashing claws
        for c_x in [-0.07f32, 0.0, 0.07] {
            spawn_mesh(
                commands,
                arm,
                &assets.cone,
                &assets.ghoul_glow,
                Transform::from_xyz(c_x, -1.08, 0.28)
                    .with_rotation(Quat::from_rotation_x(2.55))
                    .with_scale(Vec3::new(0.045, 0.28, 0.045)),
                false,
            );
        }
    }

    // Spring-loaded crouched digitigrade legs that kick back during leaps (feet at y = 0.0)
    for (side, p_off) in [(-1.0f32, 0.0f32), (1.0, PI)] {
        let hip = spawn_part_pivot(
            commands,
            creature_root,
            Vec3::new(side * 0.24, 0.90, -0.14),
            Quat::IDENTITY,
            phase,
            PartKind::GhoulLeg {
                gait_freq,
                phase_offset: p_off,
            },
        );
        spawn_mesh(
            commands,
            hip,
            &assets.capsule,
            &assets.ghoul_skin,
            Transform::from_xyz(0.0, -0.22, 0.08)
                .with_rotation(Quat::from_rotation_x(-0.42))
                .with_scale(Vec3::new(0.20, 0.26, 0.22)),
            true,
        );
        spawn_mesh(
            commands,
            hip,
            &assets.frustum,
            &assets.ghoul_skin,
            Transform::from_xyz(0.0, -0.60, -0.04)
                .with_rotation(Quat::from_rotation_x(PI + 0.34))
                .with_scale(Vec3::new(0.16, 0.50, 0.16)),
            true,
        );
        // Clawed ghoul foot touching y = 0.0 (0.90 - 0.85 - 0.05 = 0.0)
        spawn_mesh(
            commands,
            hip,
            &assets.cube,
            &assets.ghoul_skin,
            Transform::from_xyz(0.0, -0.85, 0.12).with_scale(Vec3::new(0.18, 0.10, 0.34)),
            false,
        );
        spawn_mesh(
            commands,
            hip,
            &assets.cone,
            &assets.ghoul_glow,
            Transform::from_xyz(0.0, -0.86, 0.34)
                .with_rotation(Quat::from_rotation_x(FRAC_PI_2))
                .with_scale(Vec3::new(0.06, 0.16, 0.06)),
            false,
        );
    }
}
