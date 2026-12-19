//! Sun, ambient light, sky dome, per-biome fog/sky tint lerped over time, bloom on the camera.

use bevy::light::{CascadeShadowConfigBuilder, GlobalAmbientLight, NotShadowCaster, NotShadowReceiver};
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use sotd_shared::map::biome_at;

use super::geo::Geo;
use super::palette::*;
use crate::common::MainCamera;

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
/// Direction toward the low dusk sun (west-south-west, ~17 degrees up).
pub fn sun_dir() -> Vec3 {
    Vec3::new(-0.82, 0.30, 0.48).normalize()
}

pub fn setup_atmosphere(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>) {
    let a = atmos(sotd_shared::map::Biome::Loop);
    commands.spawn((
        Name::new("Sun"),
        Sun,
        DirectionalLight { color: lin(a.sun), illuminance: a.sun_lux, shadow_maps_enabled: true, ..default() },
        Transform::from_translation(sun_dir() * 100.0).looking_at(Vec3::ZERO, Vec3::Y),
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
        let y = theta.cos();
        // 1 at/below horizon, fading toward the zenith tint ratio.
        let t = y.max(0.0).powf(0.55);
        for i in 0..=lon {
            let phi = i as f32 / lon as f32 * std::f32::consts::TAU;
            let unit = Vec3::new(theta.sin() * phi.cos(), y, theta.sin() * phi.sin());
            // Warm glow toward the sun near the horizon.
            let sun_w = unit.dot(sun_dir()).max(0.0).powi(6) * (1.0 - t);
            let base = Vec3::ONE.lerp(Vec3::splat(0.28), t) + Vec3::new(0.55, 0.25, 0.05) * sun_w;
            g.color = [base.x, base.y, base.z, 1.0];
            g.push(unit * SKY_RADIUS, -unit, Vec2::ZERO);
        }
    }
    let row = lon + 1;
    for j in 0..lat {
        for i in 0..lon {
            let a0 = j * row + i;
            let n = {
                let theta = (j as f32 + 0.5) / lat as f32 * std::f32::consts::PI;
                let phi = (i as f32 + 0.5) / lon as f32 * std::f32::consts::TAU;
                -Vec3::new(theta.sin() * phi.cos(), theta.cos(), theta.sin() * phi.sin())
            };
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
                Transform::from_translation(sun_dir() * (SKY_RADIUS - 40.0)).with_scale(Vec3::splat(18.0)),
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
    let cam_pos = cams.iter().next().map(|(t, _)| t.translation()).unwrap_or(Vec3::new(0.0, 2.0, 0.0));
    // Blend the target across biome borders by sampling around the camera.
    let p = cam_pos.xz();
    let mut target: Option<Atmos> = None;
    let offs = [(0.0, 0.0), (18.0, 0.0), (-18.0, 0.0), (0.0, 18.0), (0.0, -18.0)];
    for (k, (dx, dz)) in offs.iter().enumerate() {
        let a = atmos(biome_at(p + Vec2::new(*dx, *dz)));
        target = Some(match target {
            None => a,
            Some(t) => t.lerp(&a, 1.0 / (k as f32 + 1.0)),
        });
    }
    let Some(mut target) = target else { return };
    super::pressure::shade(&mut target, eclipse.single().ok().copied().unwrap_or_default(), &mut darkness, time.delta_secs());
    let t = 1.0 - (-time.delta_secs() * 1.2).exp();
    let cur = state.current.lerp(&target, t);
    state.current = cur;

    for (_, mut fog) in &mut cams {
        fog.color = lin(cur.fog);
        fog.falloff = FogFalloff::Linear { start: cur.fog_start, end: cur.fog_end };
    }
    for mut tr in &mut sky {
        tr.translation = cam_pos;
    }
    for mut l in &mut sun {
        l.color = lin(cur.sun);
        l.illuminance = cur.sun_lux;
    }
    ambient.color = lin(cur.ambient);
    ambient.brightness = cur.ambient_brightness;
    clear.0 = lin(cur.fog);
    // Sky tint: vertex gradient * tint lerp toward the zenith color.
    if let Some(mut m) = mats.get_mut(&state.sky_material) {
        m.base_color = lin(cur.fog);
    }
}
