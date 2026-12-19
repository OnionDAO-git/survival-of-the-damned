use bevy::light::GlobalAmbientLight;
use bevy::pbr::DistanceFog;
use bevy::prelude::*;
use sotd_shared::{
    pressure::{ECLIPSE_TRANSITION_DURATION, EclipsePhase},
    protocol::EsportsInfo,
};

use super::atmosphere::{AtmosState, Sun};
use super::palette::lin;

#[derive(Resource)]
struct EclipseLighting {
    phase: EclipsePhase,
    amount: f32,
    from: f32,
    target: f32,
    elapsed: f32,
}

impl Default for EclipseLighting {
    fn default() -> Self {
        Self {
            phase: EclipsePhase::Clear,
            amount: 0.0,
            from: 0.0,
            target: 0.0,
            elapsed: ECLIPSE_TRANSITION_DURATION,
        }
    }
}

pub fn build(app: &mut App) {
    app.init_resource::<EclipseLighting>().add_systems(
        Update,
        update_eclipse.after(super::atmosphere::update_atmosphere),
    );
}

#[allow(clippy::too_many_arguments)]
fn update_eclipse(
    time: Res<Time>,
    info: Query<&EsportsInfo>,
    mut lighting: ResMut<EclipseLighting>,
    atmosphere: Res<AtmosState>,
    mut ambient: ResMut<GlobalAmbientLight>,
    mut clear: ResMut<ClearColor>,
    mut sun: Query<&mut DirectionalLight, With<Sun>>,
    mut fog: Query<&mut DistanceFog>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let phase = info
        .iter()
        .next()
        .map_or(EclipsePhase::Clear, |state| state.eclipse_phase);
    if phase != lighting.phase {
        lighting.phase = phase;
        lighting.from = lighting.amount;
        lighting.target = match phase {
            EclipsePhase::Clear => 0.0,
            EclipsePhase::Warning => 0.2,
            EclipsePhase::Night => 0.72,
        };
        lighting.elapsed = 0.0;
    }
    lighting.elapsed = (lighting.elapsed + time.delta_secs()).min(ECLIPSE_TRANSITION_DURATION);
    let t = (lighting.elapsed / ECLIPSE_TRANSITION_DURATION).clamp(0.0, 1.0);
    lighting.amount = lighting.from + (lighting.target - lighting.from) * t;
    let darkness = lighting.amount;
    let current = atmosphere.current;
    let sun_factor = 1.0 - 0.58 * darkness;
    let ambient_factor = 1.0 - 0.32 * darkness;
    let fog_factor = 1.0 - 0.18 * darkness;

    ambient.color = dim(lin(current.ambient), ambient_factor);
    ambient.brightness = current.ambient_brightness * ambient_factor;
    clear.0 = dim(lin(current.fog), fog_factor);
    for mut light in &mut sun {
        light.color = dim(lin(current.sun), sun_factor);
        light.illuminance = current.sun_lux * sun_factor;
    }
    for mut distance_fog in &mut fog {
        distance_fog.color = dim(lin(current.fog), fog_factor);
    }
    if let Some(mut sky) = materials.get_mut(&atmosphere.sky_material) {
        sky.base_color = dim(lin(current.fog), fog_factor);
    }
}

fn dim(color: Color, factor: f32) -> Color {
    let linear = color.to_linear();
    Color::linear_rgb(
        linear.red * factor,
        linear.green * factor,
        linear.blue * factor,
    )
}
