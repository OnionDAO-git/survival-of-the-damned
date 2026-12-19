use bevy::prelude::*;
use sotd_shared::{
    consts::MAP_HALF,
    pressure::{EclipsePhase, ExposureLevel, NOISE_DURATION},
    protocol::{
        EclipseChanged, EndgameStarted, EsportsInfo, NoisePing, ScentWarning, Squad,
        SquadExposurePing,
    },
};

use super::{AMBER, HudCtx, HudSet, RED, WHITE, label, layer, panel, set_text, set_visible};
use crate::common::{ClientConfig, LocalPlayer};

const MAP_SIZE: f32 = 200.0;
const PING_LIFETIME: f32 = 16.0;
const MAX_NOISE_TICKS: usize = 16;

#[derive(Clone, Copy)]
pub(crate) struct ExposureDisplay {
    pub squad: u8,
    pub level: ExposureLevel,
    pub pos: Vec2,
    pub radius: f32,
    received_at: f32,
}

#[derive(Clone, Copy)]
pub(crate) struct NoiseDisplay {
    pub pos: Vec2,
    pub radius: f32,
    received_at: f32,
}

#[derive(Resource, Default)]
pub(crate) struct PressureHudState {
    pub exposure_pings: Vec<ExposureDisplay>,
    pub noise_pings: Vec<NoiseDisplay>,
    warning_until: f32,
    announcement: Option<(PressureAlert, f32)>,
}

#[derive(Clone, Copy)]
enum PressureAlert {
    Eclipse(EclipsePhase),
    Endgame,
}

#[derive(Component)]
struct ScentWarningRoot;
#[derive(Component)]
struct ExposureStatus;
#[derive(Component)]
struct EclipseBannerRoot;
#[derive(Component)]
struct EclipseBannerText;
#[derive(Component)]
struct EclipseStatus;
#[derive(Component)]
struct ExposureCircle(usize);
#[derive(Component)]
struct NoiseTick(usize);

pub(super) fn build(app: &mut App) {
    app.init_resource::<PressureHudState>()
        .add_observer(on_scent_warning)
        .add_observer(on_exposure_ping)
        .add_observer(on_noise_ping)
        .add_observer(on_eclipse_changed)
        .add_observer(on_endgame_started)
        .add_systems(Startup, (spawn_pressure_ui, spawn_minimap_markers))
        .add_systems(
            Update,
            (update_pressure_ui, update_minimap_markers).in_set(HudSet::Update),
        );
}

fn on_scent_warning(
    event: On<ScentWarning>,
    mut state: ResMut<PressureHudState>,
    time: Res<Time>,
    config: Res<ClientConfig>,
    local_squad: Query<&Squad, With<LocalPlayer>>,
) {
    if !config.broadcast && local_squad.iter().any(|squad| squad.0 == event.squad) {
        state.warning_until = time.elapsed_secs() + 8.0;
    }
}

fn on_exposure_ping(
    event: On<SquadExposurePing>,
    mut state: ResMut<PressureHudState>,
    time: Res<Time>,
) {
    state
        .exposure_pings
        .retain(|ping| ping.squad != event.squad);
    state.exposure_pings.push(ExposureDisplay {
        squad: event.squad,
        level: event.level,
        pos: event.pos,
        radius: event.uncertainty_radius,
        received_at: time.elapsed_secs(),
    });
}

fn on_noise_ping(event: On<NoisePing>, mut state: ResMut<PressureHudState>, time: Res<Time>) {
    state.noise_pings.push(NoiseDisplay {
        pos: event.pos,
        radius: event.radius,
        received_at: time.elapsed_secs(),
    });
    if state.noise_pings.len() > MAX_NOISE_TICKS {
        state.noise_pings.remove(0);
    }
}

fn on_eclipse_changed(
    event: On<EclipseChanged>,
    mut state: ResMut<PressureHudState>,
    time: Res<Time>,
) {
    state.announcement = (event.phase != EclipsePhase::Clear).then_some((
        PressureAlert::Eclipse(event.phase),
        time.elapsed_secs() + 8.0,
    ));
}

fn on_endgame_started(_: On<EndgameStarted>, mut state: ResMut<PressureHudState>, time: Res<Time>) {
    state.announcement = Some((PressureAlert::Endgame, time.elapsed_secs() + 8.0));
}

fn spawn_pressure_ui(mut commands: Commands) {
    commands
        .spawn(layer("HUD pressure", 12))
        .with_children(|root| {
            root.spawn((
                ScentWarningRoot,
                Node {
                    position_type: PositionType::Absolute,
                    top: px(168),
                    width: percent(100),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                Visibility::Hidden,
            ))
            .with_children(|row| {
                row.spawn(panel(Node {
                    padding: UiRect::axes(px(16), px(8)),
                    ..default()
                }))
                .insert(BorderColor::all(RED.with_alpha(0.7)))
                .with_children(|box_| {
                    box_.spawn(label("SCENT BUILDING — the arena is closing in", 15.0, RED));
                });
            });
            root.spawn((
                ExposureStatus,
                Node {
                    position_type: PositionType::Absolute,
                    top: px(146),
                    width: percent(100),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                label("EXPOSED — enemies can sense you", 13.0, AMBER),
                Visibility::Hidden,
            ));
            root.spawn((
                EclipseBannerRoot,
                Node {
                    position_type: PositionType::Absolute,
                    top: px(76),
                    width: percent(100),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                Visibility::Hidden,
            ))
            .with_children(|row| {
                row.spawn(panel(Node {
                    padding: UiRect::axes(px(18), px(9)),
                    ..default()
                }))
                .insert(BorderColor::all(AMBER.with_alpha(0.7)))
                .with_children(|box_| {
                    box_.spawn((EclipseBannerText, label("ECLIPSE WARNING", 18.0, AMBER)));
                });
            });
            root.spawn((
                EclipseStatus,
                Node {
                    position_type: PositionType::Absolute,
                    top: px(122),
                    width: percent(100),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                label("", 13.0, WHITE),
                Visibility::Hidden,
            ));
        });
}

fn spawn_minimap_markers(mut commands: Commands) {
    commands
        .spawn(layer("HUD pressure minimap", 11))
        .with_children(|root| {
            root.spawn(Node {
                position_type: PositionType::Absolute,
                left: px(17),
                top: px(17),
                width: px(MAP_SIZE),
                height: px(MAP_SIZE),
                overflow: Overflow::clip(),
                ..default()
            })
            .with_children(|map| {
                for i in 0..16 {
                    map.spawn((
                        ExposureCircle(i),
                        Node {
                            position_type: PositionType::Absolute,
                            border: UiRect::all(px(1.5)),
                            border_radius: BorderRadius::MAX,
                            ..default()
                        },
                        BackgroundColor(Color::srgba(1.0, 0.25, 0.2, 0.12)),
                        BorderColor::all(RED.with_alpha(0.9)),
                        Visibility::Hidden,
                    ));
                }
                for i in 0..MAX_NOISE_TICKS {
                    map.spawn((
                        NoiseTick(i),
                        Node {
                            position_type: PositionType::Absolute,
                            width: px(9),
                            height: px(2),
                            border_radius: BorderRadius::all(px(1)),
                            ..default()
                        },
                        UiTransform::default(),
                        BackgroundColor(AMBER),
                        Visibility::Hidden,
                    ));
                }
            });
        });
}

fn update_pressure_ui(
    ctx: Res<HudCtx>,
    state: Res<PressureHudState>,
    time: Res<Time>,
    local_squad: Query<&Squad, With<LocalPlayer>>,
    info: Query<&EsportsInfo>,
    mut warning: Query<
        &mut Visibility,
        (
            With<ScentWarningRoot>,
            Without<ExposureStatus>,
            Without<EclipseBannerRoot>,
            Without<EclipseStatus>,
            Without<EclipseBannerText>,
        ),
    >,
    mut exposure: Query<
        (&mut Text, &mut Visibility),
        (
            With<ExposureStatus>,
            Without<ScentWarningRoot>,
            Without<EclipseBannerRoot>,
            Without<EclipseStatus>,
            Without<EclipseBannerText>,
        ),
    >,
    mut banner: Query<
        &mut Visibility,
        (
            With<EclipseBannerRoot>,
            Without<ScentWarningRoot>,
            Without<ExposureStatus>,
            Without<EclipseStatus>,
            Without<EclipseBannerText>,
        ),
    >,
    mut banner_text: Query<
        &mut Text,
        (
            With<EclipseBannerText>,
            Without<ScentWarningRoot>,
            Without<ExposureStatus>,
            Without<EclipseBannerRoot>,
            Without<EclipseStatus>,
        ),
    >,
    mut status: Query<
        (&mut Text, &mut Visibility),
        (
            With<EclipseStatus>,
            Without<ScentWarningRoot>,
            Without<ExposureStatus>,
            Without<EclipseBannerRoot>,
            Without<EclipseBannerText>,
        ),
    >,
) {
    let now = time.elapsed_secs();
    for mut vis in &mut warning {
        set_visible(
            &mut vis,
            ctx.esports && ctx.in_progress() && state.warning_until > now,
        );
    }
    let local_exposure = local_squad
        .iter()
        .next()
        .and_then(|squad| {
            info.iter()
                .next()
                .and_then(|info| info.squad_exposure.get(squad.0 as usize))
        })
        .copied()
        .unwrap_or(ExposureLevel::Hidden);
    for (mut text, mut vis) in &mut exposure {
        let active = ctx.esports && ctx.in_progress() && local_exposure != ExposureLevel::Hidden;
        set_visible(&mut vis, active);
        if active {
            set_text(&mut text, "EXPOSED — enemies can sense you");
        }
    }

    let phase = info
        .iter()
        .next()
        .map(|info| info.eclipse_phase)
        .unwrap_or(EclipsePhase::Clear);
    let status_text = match phase {
        EclipsePhase::Clear => "",
        EclipsePhase::Warning => "ECLIPSE WARNING",
        EclipsePhase::Night => "ECLIPSE NIGHT",
    };
    for (mut text, mut vis) in &mut status {
        set_visible(
            &mut vis,
            ctx.esports && ctx.in_progress() && phase != EclipsePhase::Clear,
        );
        if phase != EclipsePhase::Clear {
            set_text(&mut text, status_text);
        }
    }
    let announcement = state
        .announcement
        .filter(|(_, until)| *until > now && ctx.esports && ctx.in_progress());
    for mut vis in &mut banner {
        set_visible(&mut vis, announcement.is_some());
    }
    if let Some((alert, _)) = announcement {
        let message = match alert {
            PressureAlert::Endgame => "FINAL ZONE — THE CROWN IS IN PLAY",
            PressureAlert::Eclipse(EclipsePhase::Clear) => "",
            PressureAlert::Eclipse(EclipsePhase::Warning) => "ECLIPSE WARNING — THE ARENA DARKENS",
            PressureAlert::Eclipse(EclipsePhase::Night) => "ECLIPSE NIGHT — EXPOSURE TIMERS HALVED",
        };
        for mut text in &mut banner_text {
            set_text(&mut text, message);
        }
    }
}

fn update_minimap_markers(
    ctx: Res<HudCtx>,
    state: Res<PressureHudState>,
    time: Res<Time>,
    local_squad: Query<&Squad, With<LocalPlayer>>,
    mut circles: Query<
        (
            &ExposureCircle,
            &mut Node,
            &mut BackgroundColor,
            &mut BorderColor,
            &mut Visibility,
        ),
        Without<NoiseTick>,
    >,
    mut ticks: Query<
        (
            &NoiseTick,
            &mut Node,
            &mut UiTransform,
            &mut BackgroundColor,
            &mut Visibility,
        ),
        Without<ExposureCircle>,
    >,
) {
    let show = ctx.esports && ctx.in_progress();
    let now = time.elapsed_secs();
    let local_squad = local_squad.iter().next().map(|squad| squad.0);
    let scale = MAP_SIZE / (2.0 * MAP_HALF);
    let mut pings = state
        .exposure_pings
        .iter()
        .filter(|ping| now - ping.received_at <= PING_LIFETIME && local_squad != Some(ping.squad))
        .copied()
        .collect::<Vec<_>>();
    pings.sort_by_key(|ping| ping.squad);
    for (marker, mut node, mut bg, mut border, mut vis) in &mut circles {
        let ping = show.then(|| pings.get(marker.0)).flatten().copied();
        set_visible(&mut vis, ping.is_some());
        let Some(ping) = ping else { continue };
        let center = world_to_map(ping.pos);
        let radius = (ping.radius * scale).max(1.0);
        node.left = px(center.x - radius);
        node.top = px(center.y - radius);
        node.width = px(radius * 2.0);
        node.height = px(radius * 2.0);
        bg.0 = if ping.level == ExposureLevel::Global {
            Color::srgba(1.0, 0.3, 0.15, 0.18)
        } else {
            Color::srgba(1.0, 0.2, 0.2, 0.10)
        };
        *border = BorderColor::all(if ping.level == ExposureLevel::Global {
            RED
        } else {
            RED.with_alpha(0.82)
        });
    }

    let origin = ctx.view_pos.map(|(pos, _)| Vec2::new(pos.x, pos.z));
    let noise = state
        .noise_pings
        .iter()
        .filter(|ping| now - ping.received_at < NOISE_DURATION)
        .filter_map(|ping| origin.map(|origin| (ping, ping.pos - origin)))
        .filter(|(ping, delta)| delta.length() > ping.radius)
        .collect::<Vec<_>>();
    for (tick, mut node, mut transform, mut bg, mut vis) in &mut ticks {
        let value = show.then(|| noise.get(tick.0)).flatten();
        set_visible(&mut vis, value.is_some());
        let Some((ping, delta)) = value else { continue };
        let angle = delta.x.atan2(-delta.y);
        let radius = MAP_SIZE * 0.44;
        node.left = px(MAP_SIZE * 0.5 + angle.sin() * radius - 4.5);
        node.top = px(MAP_SIZE * 0.5 - angle.cos() * radius - 1.0);
        transform.rotation = Rot2::radians(angle);
        bg.0 = AMBER.with_alpha((1.0 - (now - ping.received_at) / NOISE_DURATION).clamp(0.15, 1.0));
    }
}

fn world_to_map(pos: Vec2) -> Vec2 {
    (pos + Vec2::splat(MAP_HALF)) / (2.0 * MAP_HALF) * MAP_SIZE
}
