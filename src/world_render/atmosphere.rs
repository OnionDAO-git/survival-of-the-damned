//! Sun, ambient light, sky dome, per-biome fog/sky tint lerped over time, bloom on the camera.

use std::sync::OnceLock;

use bevy::light::{CascadeShadowConfigBuilder, GlobalAmbientLight, NotShadowCaster, NotShadowReceiver};
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use sotd_shared::map::{Biome, biome_at};
use sotd_shared::pressure::Eclipse;

use super::geo::Geo;
use super::palette::*;
use crate::common::{ClientConfig, MainCamera};

#[derive(Component)]
pub struct Sun;

#[derive(Component)]
pub struct SkyDome;

/// Current interpolated atmosphere.
#[derive(Resource)]
pub struct AtmosState {
    pub current: Atmos,
    pub sky_material: Handle<StandardMaterial>,
}

const SKY_RADIUS: f32 = 850.0;

// Perceptual dirty-check epsilons: keep transitions visually identical (< 0.25 of 1/255 sRGB step)
// while preventing redundant per-frame component/resource/material uniform re-uploads.
const COLOR_EPS: f32 = 2.5e-4;
const FOG_DIST_EPS: f32 = 0.05;
const LUX_EPS: f32 = 1.0;
const BRIGHTNESS_EPS: f32 = 0.25;
/// 1 cm translation threshold on an 850 m sky dome (< 0.0007 deg, < 0.02 px).
const SKY_POS_EPS_SQ: f32 = 1e-4;

// Convergence snap epsilons: strictly tighter than perceptual GPU dirty epsilons, yet safely above
// IEEE-754 f32 half-ULP lerp stagnation (e.g. ~0.2 lux at 11_000 lux @ 500 FPS).
const SNAP_COLOR_EPS: f32 = 1e-4;
const SNAP_DIST_EPS: f32 = 2e-2;
const SNAP_LUX_EPS: f32 = 0.5;
const SNAP_BRIGHTNESS_EPS: f32 = 0.1;

const SETTLE_COLOR_EPS: f32 = 1e-5;
const SETTLE_DIST_EPS: f32 = 1e-3;
const SETTLE_LUX_EPS: f32 = 1e-2;
const SETTLE_BRIGHTNESS_EPS: f32 = 1e-2;

/// Direction toward the low dusk sun (west-south-west, ~17 degrees up).
pub fn sun_dir() -> Vec3 {
    Vec3::new(-0.82, 0.30, 0.48).normalize()
}

/// Precomputed linear biome atmosphere presets (avoids per-frame sRGB->linear `powf` conversions).
fn cached_atmos(biome: Biome) -> Atmos {
    static TABLE: OnceLock<[Atmos; 5]> = OnceLock::new();
    let table = TABLE.get_or_init(|| [
        atmos(Biome::Loop),
        atmos(Biome::Snow),
        atmos(Biome::Desert),
        atmos(Biome::Forest),
        atmos(Biome::Wasteland),
    ]);
    let idx = match biome {
        Biome::Loop => 0,
        Biome::Snow => 1,
        Biome::Desert => 2,
        Biome::Forest => 3,
        Biome::Wasteland => 4,
    };
    table[idx]
}

#[inline]
fn linear_color_close(color: Color, target: Vec3, eps: f32) -> bool {
    let c = color.to_linear();
    (c.red - target.x).abs() <= eps
        && (c.green - target.y).abs() <= eps
        && (c.blue - target.z).abs() <= eps
        && (c.alpha - 1.0).abs() <= eps
}

#[inline]
fn vec3_close(a: Vec3, b: Vec3, eps: f32) -> bool {
    (a.x - b.x).abs() <= eps && (a.y - b.y).abs() <= eps && (a.z - b.z).abs() <= eps
}

#[inline]
fn atmos_close(a: &Atmos, b: &Atmos, color_eps: f32, dist_eps: f32, lux_eps: f32, bright_eps: f32) -> bool {
    vec3_close(a.fog, b.fog, color_eps)
        && (a.fog_start - b.fog_start).abs() <= dist_eps
        && (a.fog_end - b.fog_end).abs() <= dist_eps
        && vec3_close(a.ambient, b.ambient, color_eps)
        && (a.ambient_brightness - b.ambient_brightness).abs() <= bright_eps
        && vec3_close(a.sun, b.sun, color_eps)
        && (a.sun_lux - b.sun_lux).abs() <= lux_eps
}

pub fn setup_atmosphere(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>) {
    let a = cached_atmos(Biome::Loop);
    let sun_direction = sun_dir();
    commands.spawn((
        Name::new("Sun"),
        Sun,
        DirectionalLight { color: lin(a.sun), illuminance: a.sun_lux, shadow_maps_enabled: true, ..default() },
        Transform::from_translation(sun_direction * 100.0).looking_at(Vec3::ZERO, Vec3::Y),
        CascadeShadowConfigBuilder { num_cascades: 3, minimum_distance: 0.3, maximum_distance: 150.0, first_cascade_far_bound: 18.0, overlap_proportion: 0.25 }
            .build(),
    ));
    // Cool sky-bounce fill opposing the warm sun: lifts shadowed faces toward the sky tint.
    commands.spawn((
        Name::new("Sky bounce"),
        DirectionalLight { color: Color::srgb(0.61, 0.79, 1.), illuminance: 1450., shadow_maps_enabled: false, ..default() },
        Transform::from_xyz(0.65, 0.64, -0.48).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.insert_resource(GlobalAmbientLight { color: lin(a.ambient), brightness: a.ambient_brightness, ..default() });
    commands.insert_resource(ClearColor(lin(a.fog)));

    // Sky: inverted sphere whose vertex colors encode the horizon->zenith gradient factor;
    // the material tint (= fog color) is lerped per biome so the horizon meets the fog.
    let mut g = Geo::with_colors();
    let (lon, lat) = (32u32, 16u32);
    for j in 0..=lat {
        let theta = j as f32 / lat as f32 * std::f32::consts::PI;
        let (sin_theta, y) = theta.sin_cos();
        // 1 at/below horizon, fading toward the zenith tint ratio.
        let t = y.max(0.0).powf(0.55);
        let horizon_to_zenith = Vec3::ONE.lerp(Vec3::splat(0.28), t);
        let sun_glow_scale = 1.0 - t;
        for i in 0..=lon {
            let phi = i as f32 / lon as f32 * std::f32::consts::TAU;
            let (sin_phi, cos_phi) = phi.sin_cos();
            let unit = Vec3::new(sin_theta * cos_phi, y, sin_theta * sin_phi);
            // Warm glow toward the sun near the horizon.
            let sun_w = unit.dot(sun_direction).max(0.0).powi(6) * sun_glow_scale;
            let base = horizon_to_zenith + Vec3::new(0.55, 0.25, 0.05) * sun_w;
            g.color = [base.x, base.y, base.z, 1.0];
            g.push(unit * SKY_RADIUS, -unit, Vec2::ZERO);
        }
    }
    let row = lon + 1;
    for j in 0..lat {
        let theta = (j as f32 + 0.5) / lat as f32 * std::f32::consts::PI;
        let (sin_theta, cos_theta) = theta.sin_cos();
        for i in 0..lon {
            let a0 = j * row + i;
            let phi = (i as f32 + 0.5) / lon as f32 * std::f32::consts::TAU;
            let (sin_phi, cos_phi) = phi.sin_cos();
            let n = -Vec3::new(sin_theta * cos_phi, cos_theta, sin_theta * sin_phi);
            g.quad(a0, a0 + 1, a0 + row + 1, a0 + row, n);
        }
    }
    let sky_material = mats.add(StandardMaterial { base_color: lin(a.fog), unlit: true, fog_enabled: false, ..default() });
    let sun_mat = mats.add(StandardMaterial { base_color: Color::linear_rgb(14.0, 7.0, 3.0), unlit: true, fog_enabled: false, ..default() });
    commands
        .spawn((
            Name::new("SkyDome"),
            SkyDome,
            Mesh3d(meshes.add(g.into_mesh())),
            MeshMaterial3d(sky_material.clone()),
            Transform::default(),
            NotShadowCaster,
            NotShadowReceiver,
        ))
        .with_children(|p| {
            p.spawn((
                Mesh3d(meshes.add(Sphere::new(1.0).mesh().uv(16, 8))),
                MeshMaterial3d(sun_mat),
                Transform::from_translation(sun_direction * (SKY_RADIUS - 40.0)).with_scale(Vec3::splat(18.0)),
                NotShadowCaster,
                NotShadowReceiver,
            ));
        });
    commands.insert_resource(AtmosState { current: a, sky_material });
}

/// Insert fog + bloom on newly spawned main cameras.
pub fn configure_camera(mut commands: Commands, cams: Query<Entity, (With<MainCamera>, Without<DistanceFog>)>, state: Res<AtmosState>) {
    for e in &cams {
        let a = state.current;
        commands.entity(e).insert((
            DistanceFog {
                color: lin(a.fog),
                directional_light_color: Color::linear_rgba(1.0, 0.55, 0.3, 0.5),
                directional_light_exponent: 18.0,
                falloff: FogFalloff::Linear { start: a.fog_start, end: a.fog_end },
            },
            Bloom { intensity: 0.18, ..Bloom::NATURAL },
        ));
    }
}

#[allow(clippy::too_many_arguments)]
pub fn update_atmosphere(
    time: Res<Time>,
    config: Option<Res<ClientConfig>>,
    eclipse: Query<&sotd_shared::pressure::Eclipse>,
    mut darkness: Local<f32>,
    mut state: ResMut<AtmosState>,
    mut cams: Query<(&GlobalTransform, &mut DistanceFog), With<MainCamera>>,
    mut sky: Query<&mut Transform, With<SkyDome>>,
    mut sun: Query<&mut DirectionalLight, With<Sun>>,
    mut ambient: ResMut<GlobalAmbientLight>,
    mut clear: ResMut<ClearColor>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let dt = time.delta_secs().max(0.0);
    let cam_pos = cams.iter().next().map(|(t, _)| t.translation()).unwrap_or(Vec3::new(0.0, 2.0, 0.0));
    // Blend the target across biome borders by sampling around the camera.
    let p = cam_pos.xz();
    let b0 = biome_at(p);
    let a0 = cached_atmos(b0);
    let neighbors = [
        biome_at(p + Vec2::new(18.0, 0.0)),
        biome_at(p + Vec2::new(-18.0, 0.0)),
        biome_at(p + Vec2::new(0.0, 18.0)),
        biome_at(p + Vec2::new(0.0, -18.0)),
    ];
    let mut target = a0;
    if neighbors.iter().any(|&b| b != b0) {
        for (i, b) in neighbors.into_iter().enumerate() {
            let a = if b == b0 { a0 } else { cached_atmos(b) };
            target = target.lerp(&a, 1.0 / (i as f32 + 2.0));
        }
    }

    let phase = eclipse.single().ok().copied().unwrap_or_default();
    super::pressure::shade(&mut target, phase, &mut darkness, dt);
    if phase == Eclipse::Day && *darkness < 1e-6 {
        *darkness = 0.0;
    }

    // Read via Deref first so settled frames never trigger change detection on `AtmosState`.
    let prev = state.current;
    let cur = if atmos_close(&prev, &target, SNAP_COLOR_EPS, SNAP_DIST_EPS, SNAP_LUX_EPS, SNAP_BRIGHTNESS_EPS) {
        if !atmos_close(&prev, &target, SETTLE_COLOR_EPS, SETTLE_DIST_EPS, SETTLE_LUX_EPS, SETTLE_BRIGHTNESS_EPS) {
            state.current = target;
            target
        } else {
            prev
        }
    } else if dt > 0.0 {
        let t = 1.0 - (-dt * 1.2).exp();
        let next = prev.lerp(&target, t);
        if !atmos_close(&prev, &next, 0.0, 0.0, 0.0, 0.0) {
            state.current = next;
        }
        next
    } else {
        prev
    };

    // A zone overview sits hundreds of metres above the arena. Player-distance
    // fog would hide the entire map from the authorized broadcast camera.
    let (fog_start, fog_end) = if config.as_ref().is_some_and(|c| c.broadcast) {
        (2000., 2500.)
    } else {
        (cur.fog_start, cur.fog_end)
    };
    for (_, mut fog) in &mut cams {
        let color_dirty = !linear_color_close(fog.color, cur.fog, COLOR_EPS);
        let falloff_dirty = !matches!(
            fog.falloff,
            FogFalloff::Linear { start, end }
                if (start - fog_start).abs() <= FOG_DIST_EPS
                    && (end - fog_end).abs() <= FOG_DIST_EPS
        );
        if color_dirty || falloff_dirty {
            if color_dirty {
                fog.color = lin(cur.fog);
            }
            if falloff_dirty {
                fog.falloff = FogFalloff::Linear { start: fog_start, end: fog_end };
            }
        }
    }
    for mut tr in &mut sky {
        if tr.translation.distance_squared(cam_pos) > SKY_POS_EPS_SQ {
            tr.translation = cam_pos;
        }
    }
    for mut l in &mut sun {
        let color_dirty = !linear_color_close(l.color, cur.sun, COLOR_EPS);
        let lux_dirty = (l.illuminance - cur.sun_lux).abs() > LUX_EPS;
        if color_dirty || lux_dirty {
            if color_dirty {
                l.color = lin(cur.sun);
            }
            if lux_dirty {
                l.illuminance = cur.sun_lux;
            }
        }
    }
    let amb_color_dirty = !linear_color_close(ambient.color, cur.ambient, COLOR_EPS);
    let amb_bright_dirty = (ambient.brightness - cur.ambient_brightness).abs() > BRIGHTNESS_EPS;
    if amb_color_dirty || amb_bright_dirty {
        if amb_color_dirty {
            ambient.color = lin(cur.ambient);
        }
        if amb_bright_dirty {
            ambient.brightness = cur.ambient_brightness;
        }
    }
    if !linear_color_close(clear.0, cur.fog, COLOR_EPS) {
        clear.0 = lin(cur.fog);
    }
    // Sky tint: inspect immutably first so unchanged frames never fire `AssetEvent::Modified`.
    let sky_mat_dirty = mats
        .get(&state.sky_material)
        .is_some_and(|m| !linear_color_close(m.base_color, cur.fog, COLOR_EPS));
    if sky_mat_dirty && let Some(mut m) = mats.get_mut(&state.sky_material) {
        m.base_color = lin(cur.fog);
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn test_app() -> App {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default());
        app.insert_resource(Assets::<Mesh>::default());
        app.insert_resource(Assets::<StandardMaterial>::default());
        app.add_message::<AssetEvent<StandardMaterial>>();
        app.add_systems(Startup, setup_atmosphere);
        app.add_systems(Update, (configure_camera, update_atmosphere).chain());
        app
    }

    fn advance_and_update(app: &mut App, dt_ms: u64) {
        app.world_mut().resource_mut::<Time>().advance_by(Duration::from_millis(dt_ms));
        app.update();
    }

    fn modified_material_count(app: &mut App) -> usize {
        let world = app.world_mut();
        let events = world.resource::<Messages<AssetEvent<StandardMaterial>>>();
        let mut reader = events.get_cursor();
        reader.read(events).filter(|e| matches!(e, AssetEvent::Modified { .. })).count()
    }

    #[test]
    fn steady_state_suppresses_all_writes_and_material_uploads() {
        let mut app = test_app();
        app.world_mut().spawn((MainCamera, GlobalTransform::from_xyz(0.0, 2.0, 0.0)));

        // Frame 1: configures camera and snaps SkyDome from origin to (0, 2, 0).
        advance_and_update(&mut app, 16);
        app.world_mut().resource_mut::<Messages<AssetEvent<StandardMaterial>>>().clear();

        // Frame 2: steady state in Loop biome with stationary camera -> zero writes anywhere.
        let tick_before = app.world().read_change_tick();
        advance_and_update(&mut app, 16);

        let world = app.world_mut();
        assert!(!world.resource_ref::<AtmosState>().last_changed().is_newer_than(tick_before, world.read_change_tick()));
        assert!(!world.resource_ref::<GlobalAmbientLight>().last_changed().is_newer_than(tick_before, world.read_change_tick()));
        assert!(!world.resource_ref::<ClearColor>().last_changed().is_newer_than(tick_before, world.read_change_tick()));
        assert!(!world.resource_ref::<Assets<StandardMaterial>>().last_changed().is_newer_than(tick_before, world.read_change_tick()));

        let mut fog_q = world.query_filtered::<Ref<DistanceFog>, With<MainCamera>>();
        let fog = fog_q.single(world).unwrap();
        assert!(!fog.last_changed().is_newer_than(tick_before, world.read_change_tick()));

        let mut sky_q = world.query_filtered::<Ref<Transform>, With<SkyDome>>();
        let sky_tr = sky_q.single(world).unwrap();
        assert!(!sky_tr.last_changed().is_newer_than(tick_before, world.read_change_tick()));

        let mut sun_q = world.query_filtered::<Ref<DirectionalLight>, With<Sun>>();
        let sun_light = sun_q.single(world).unwrap();
        assert!(!sun_light.last_changed().is_newer_than(tick_before, world.read_change_tick()));

        assert_eq!(modified_material_count(&mut app), 0);
    }

    #[test]
    fn biome_transition_updates_smoothly_then_settles_to_zero_writes() {
        let mut app = test_app();
        let cam = app.world_mut().spawn((MainCamera, GlobalTransform::from_xyz(0.0, 2.0, 0.0))).id();
        advance_and_update(&mut app, 16);

        // Move camera deep into the Desert biome (+Z beyond LOOP_RADIUS).
        app.world_mut().entity_mut(cam).insert(GlobalTransform::from_xyz(0.0, 2.0, 300.0));
        advance_and_update(&mut app, 16);

        // Mid-transition: atmosphere and sky dome should have updated.
        let sky_pos = app.world_mut().query_filtered::<&Transform, With<SkyDome>>().single(app.world()).unwrap().translation;
        assert!((sky_pos - Vec3::new(0.0, 2.0, 300.0)).length() < 1e-4);

        // Let the biome transition converge (~15 s at 60 FPS).
        for _ in 0..900 {
            advance_and_update(&mut app, 16);
        }

        let desert = atmos(Biome::Desert);
        let cur = app.world().resource::<AtmosState>().current;
        assert!(atmos_close(&cur, &desert, COLOR_EPS, FOG_DIST_EPS, LUX_EPS, BRIGHTNESS_EPS));

        // Once settled, subsequent frames emit zero writes and zero material AssetEvents.
        app.world_mut().resource_mut::<Messages<AssetEvent<StandardMaterial>>>().clear();
        let tick_before = app.world().read_change_tick();
        advance_and_update(&mut app, 16);

        let world = app.world_mut();
        assert!(!world.resource_ref::<AtmosState>().last_changed().is_newer_than(tick_before, world.read_change_tick()));
        assert!(!world.resource_ref::<GlobalAmbientLight>().last_changed().is_newer_than(tick_before, world.read_change_tick()));
        assert!(!world.resource_ref::<ClearColor>().last_changed().is_newer_than(tick_before, world.read_change_tick()));
        assert!(!world.resource_ref::<Assets<StandardMaterial>>().last_changed().is_newer_than(tick_before, world.read_change_tick()));
        assert_eq!(modified_material_count(&mut app), 0);
    }

    #[test]
    fn eclipse_cycle_converges_at_240fps_without_half_ulp_stagnation() {
        let mut app = test_app();
        app.world_mut().spawn((MainCamera, GlobalTransform::from_xyz(0.0, 2.0, 300.0)));
        let eclipse_ent = app.world_mut().spawn(Eclipse::Night).id();

        // Converge into Desert + Eclipse::Night at 240 FPS (~4 ms frames).
        for _ in 0..8_000 {
            advance_and_update(&mut app, 4);
        }
        app.world_mut().resource_mut::<Messages<AssetEvent<StandardMaterial>>>().clear();
        let tick_night = app.world().read_change_tick();
        advance_and_update(&mut app, 4);
        let world = app.world_mut();
        let now = world.read_change_tick();
        assert!(!world.resource_ref::<AtmosState>().last_changed().is_newer_than(tick_night, now));
        assert!(!world.resource_ref::<GlobalAmbientLight>().last_changed().is_newer_than(tick_night, now));
        assert!(!world.resource_ref::<ClearColor>().last_changed().is_newer_than(tick_night, now));
        assert!(!world.resource_ref::<Assets<StandardMaterial>>().last_changed().is_newer_than(tick_night, now));
        assert_eq!(modified_material_count(&mut app), 0);

        // Return to Eclipse::Day and verify darkness cleanly zeroes without tail churn.
        *app.world_mut().get_mut::<Eclipse>(eclipse_ent).unwrap() = Eclipse::Day;
        for _ in 0..10_000 {
            advance_and_update(&mut app, 4);
        }
        app.world_mut().resource_mut::<Messages<AssetEvent<StandardMaterial>>>().clear();
        let tick_day = app.world().read_change_tick();
        advance_and_update(&mut app, 4);
        let world = app.world_mut();
        let now = world.read_change_tick();
        assert!(!world.resource_ref::<AtmosState>().last_changed().is_newer_than(tick_day, now));
        assert!(!world.resource_ref::<Assets<StandardMaterial>>().last_changed().is_newer_than(tick_day, now));
        assert_eq!(modified_material_count(&mut app), 0);
    }
}
