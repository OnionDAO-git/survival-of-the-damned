//! Crownfall Circuit competitive HUD. Every element is driven by replicated esports entities;
//! in standard modes those entities do not exist and the whole module stays hidden.

use bevy::prelude::*;
use sotd_shared::consts::{ESPORTS_MAX_SHIELD, PICKUP_RANGE};
use sotd_shared::esports::{BEACON_CONTROL_TARGET, RELAY_DEPOSIT_CHANNEL, RELAY_EXTRACT_CHANNEL, RELAY_HANDOFF_CHANNEL, SQUAD_COUNT};
use sotd_shared::protocol::{
    EsportsEvent, EsportsEventKind, EsportsInfo, Health, NetTransform, Player, PlayerState, RelayCore, RelayCoreState, RelayPort, Shield,
    Squad,
};

use super::{ACCENT, AMBER, DIM, HudCtx, HudSet, PANEL_EDGE, RED, WHITE, ZONE, font, label, layer, mmss, panel, set_text, set_visible};
use crate::common::ClientConfig;

const SCORE_ROWS: usize = 5;
const SQUAD_ROWS: usize = 3;
const RELAY_ROWS: usize = 4;
const MAX_TOASTS: usize = 4;
const TOAST_LIFETIME: f32 = 6.0;

pub(super) fn build(app: &mut App) {
    app.add_systems(Startup, spawn)
        .add_systems(Update, (update_status, update_shield, update_squad, update_scores, update_relays, update_prompt, fade_toasts).in_set(HudSet::Update))
        .add_observer(on_esports_event);
}

#[derive(Component)]
struct EsportsStatusRoot;
#[derive(Component)]
struct ArenaText;
#[derive(Component)]
struct ClockText;
#[derive(Component)]
struct BeaconText;
#[derive(Component)]
struct EclipseShade;

#[derive(Component)]
struct ShieldRoot;
#[derive(Component)]
struct ShieldFill;
#[derive(Component)]
struct ShieldText;

#[derive(Component)]
struct SquadRoot;
#[derive(Component)]
struct SquadRow(usize);

#[derive(Component)]
struct ScoreRoot;
#[derive(Component)]
struct ScoreRow(usize);

#[derive(Component)]
struct RelayRoot;
#[derive(Component)]
struct RelayRow(usize);

#[derive(Component)]
struct ObjectivePrompt;

#[derive(Component)]
struct ToastList;
#[derive(Component)]
struct Toast {
    age: f32,
}
#[derive(Component, Clone, Copy)]
struct ToastPart(Color);

fn spawn(mut commands: Commands) {
    commands.spawn(layer("HUD esports", 9)).with_children(|l| {
        // Eclipse/Night pressure tint, click-through and below the interactive HUD layers.
        l.spawn((
            EclipseShade,
            Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() },
            BackgroundColor(Color::srgba(0.015, 0.02, 0.09, 0.0)),
            Visibility::Hidden,
        ));

        l.spawn((
            EsportsStatusRoot,
            Node {
                position_type: PositionType::Absolute,
                top: px(58),
                width: percent(100),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(4),
                ..default()
            },
            Visibility::Hidden,
        ))
        .with_children(|root| {
            root.spawn(panel(Node { padding: UiRect::axes(px(14), px(5)), column_gap: px(12), align_items: AlignItems::Center, ..default() }))
                .insert(BorderColor::all(ZONE.with_alpha(0.45)))
                .with_children(|p| {
                    p.spawn((ArenaText, label("", 15.0, ZONE)));
                    p.spawn((ClockText, label("", 15.0, WHITE)));
                });
            root.spawn((BeaconText, label("", 14.0, AMBER)));
        });

        l.spawn((
            ShieldRoot,
            panel(Node {
                position_type: PositionType::Absolute,
                left: px(24),
                bottom: px(102),
                padding: UiRect::axes(px(12), px(7)),
                flex_direction: FlexDirection::Column,
                row_gap: px(4),
                ..default()
            }),
            Visibility::Hidden,
        ))
        .with_children(|p| {
            p.spawn(Node { align_items: AlignItems::Baseline, column_gap: px(7), ..default() }).with_children(|row| {
                row.spawn((ShieldText, label("25", 20.0, ACCENT)));
                row.spawn(label("SHIELD", 11.0, DIM));
            });
            p.spawn((
                Node { width: px(210), height: px(7), border_radius: BorderRadius::all(px(3)), overflow: Overflow::clip(), ..default() },
                BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.10)),
            ))
            .with_children(|bar| {
                bar.spawn((ShieldFill, Node { width: percent(50), height: percent(100), ..default() }, BackgroundColor(ACCENT)));
            });
        });

        l.spawn((
            SquadRoot,
            panel(Node {
                position_type: PositionType::Absolute,
                left: px(16),
                top: px(76),
                width: px(188),
                padding: UiRect::axes(px(10), px(8)),
                flex_direction: FlexDirection::Column,
                row_gap: px(5),
                ..default()
            }),
            Visibility::Hidden,
        ))
        .with_children(|p| {
            p.spawn(label("SQUAD", 12.0, DIM));
            for i in 0..SQUAD_ROWS {
                p.spawn((SquadRow(i), label("", 14.0, WHITE)));
            }
        });

        l.spawn((
            ScoreRoot,
            panel(Node {
                position_type: PositionType::Absolute,
                right: px(16),
                top: px(184),
                width: px(178),
                padding: UiRect::axes(px(10), px(8)),
                flex_direction: FlexDirection::Column,
                row_gap: px(4),
                ..default()
            }),
            Visibility::Hidden,
        ))
        .with_children(|p| {
            p.spawn(label("CROWNFALL", 12.0, DIM));
            for i in 0..SCORE_ROWS {
                p.spawn((ScoreRow(i), label("", 13.0, WHITE)));
            }
        });

        l.spawn((
            RelayRoot,
            panel(Node {
                position_type: PositionType::Absolute,
                left: px(16),
                bottom: px(156),
                width: px(216),
                padding: UiRect::axes(px(10), px(8)),
                flex_direction: FlexDirection::Column,
                row_gap: px(4),
                ..default()
            }),
            Visibility::Hidden,
        ))
        .with_children(|p| {
            p.spawn(label("RELAY CORES", 12.0, DIM));
            for i in 0..RELAY_ROWS {
                p.spawn((RelayRow(i), label("", 13.0, WHITE)));
            }
        });

        l.spawn((
            ObjectivePrompt,
            Node {
                position_type: PositionType::Absolute,
                bottom: px(142),
                width: percent(100),
                justify_content: JustifyContent::Center,
                ..default()
            },
            Visibility::Hidden,
        ))
        .with_children(|row| {
            row.spawn(panel(Node { padding: UiRect::axes(px(14), px(6)), ..default() }))
                .insert(BorderColor::all(AMBER.with_alpha(0.55)))
                .with_children(|p| {
                    p.spawn((ObjectivePromptText, label("", 15.0, AMBER)));
                });
        });

        l.spawn((
            ToastList,
            Node {
                position_type: PositionType::Absolute,
                top: px(110),
                right: px(16),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::End,
                row_gap: px(4),
                ..default()
            },
        ));
    });
}

#[derive(Component)]
struct ObjectivePromptText;

fn squad_name(squad: u8) -> String {
    format!("S{:02}", squad + 1)
}

fn power_name(id: Option<u8>) -> &'static str {
    match id {
        Some(0) => "Heavy Shotgun",
        Some(1) => "Rail Sniper",
        Some(2) => "Rocket Launcher",
        _ => "Power Weapon",
    }
}

fn update_status(
    info: Query<&EsportsInfo>,
    eclipse: Query<&sotd_shared::pressure::Eclipse>,
    mut root: Query<&mut Visibility, With<EsportsStatusRoot>>,
    mut arena: Query<&mut Text, With<ArenaText>>,
    mut clock: Query<&mut Text, (With<ClockText>, Without<ArenaText>)>,
    mut beacon: Query<&mut Text, (With<BeaconText>, Without<ArenaText>, Without<ClockText>)>,
    mut shade: Query<(&mut BackgroundColor, &mut Visibility), (With<EclipseShade>, Without<EsportsStatusRoot>)>,
) {
    let Some(info) = info.iter().next() else {
        for mut vis in &mut root {
            set_visible(&mut vis, false);
        }
        for (_, mut vis) in &mut shade {
            set_visible(&mut vis, false);
        }
        return;
    };
    for mut vis in &mut root {
        set_visible(&mut vis, true);
    }
    for mut text in &mut arena {
        set_text(&mut text, format!("FINAL ARENA · {}", info.final_arena_name.to_uppercase()));
    }
    for mut text in &mut clock {
        set_text(&mut text, format!("MATCH {}", mmss(info.match_time)));
    }
    let beacon_line = if let Some(squad) = info.beacon_claimed_by {
        format!("FINAL BEACON CLAIMED · {}", squad_name(squad))
    } else if info.beacon_active {
        if let Some(squad) = info.beacon_progress_squad {
            format!("BEACON {} · {:.0}s / {:.0}s", squad_name(squad), info.beacon_progress, BEACON_CONTROL_TARGET)
        } else {
            "FINAL BEACON ACTIVE".to_string()
        }
    } else {
        String::new()
    };
    for mut text in &mut beacon {
        set_text(&mut text, &beacon_line);
    }

    // Eclipse warning at 8:00, full night pressure from 9:00. This is a readability cue only;
    // the authoritative anti-camping pressure lives server-side.
    let alpha = match eclipse.single().ok() {
        Some(sotd_shared::pressure::Eclipse::Warning) => 0.04,
        Some(sotd_shared::pressure::Eclipse::Night) => 0.12,
        _ => 0.0,
    };
    for (mut bg, mut vis) in &mut shade {
        set_visible(&mut vis, alpha > 0.001);
        if alpha > 0.001 {
            bg.0 = Color::srgba(0.015, 0.02, 0.09, alpha);
        }
    }
}

fn update_shield(
    ctx: Res<HudCtx>,
    shields: Query<&Shield>,
    mut root: Query<&mut Visibility, With<ShieldRoot>>,
    mut fill: Query<&mut Node, With<ShieldFill>>,
    mut text: Query<&mut Text, With<ShieldText>>,
) {
    let shield = ctx.local.and_then(|e| shields.get(e).ok()).map(|s| s.0);
    for mut vis in &mut root {
        set_visible(&mut vis, shield.is_some() && ctx.playing());
    }
    let Some(value) = shield else { return };
    if !ctx.playing() {
        return;
    }
    let frac = (value / ESPORTS_MAX_SHIELD).clamp(0.0, 1.0);
    for mut node in &mut fill {
        let width = percent(frac * 100.0);
        if node.width != width {
            node.width = width;
        }
    }
    for mut text in &mut text {
        set_text(&mut text, format!("{value:.0}"));
    }
}

#[allow(clippy::type_complexity)]
fn update_squad(
    ctx: Res<HudCtx>,
    config: Res<ClientConfig>,
    players: Query<(Entity, &Player, Option<&Squad>, Option<&Health>, Option<&PlayerState>)>,
    mut root: Query<&mut Visibility, With<SquadRoot>>,
    mut rows: Query<(&SquadRow, &mut Text, &mut TextColor)>,
) {
    let local_squad = ctx.local.and_then(|e| players.get(e).ok()).and_then(|(_, _, squad, _, _)| squad.map(|s| s.0));
    let visible = !config.broadcast && local_squad.is_some() && ctx.in_progress();
    for mut vis in &mut root {
        set_visible(&mut vis, visible);
    }
    let Some(my_squad) = local_squad else { return };
    if !visible {
        return;
    }
    let mut members: Vec<(u64, String, f32, PlayerState, bool)> = players
        .iter()
        .filter_map(|(entity, p, squad, hp, state)| {
            let squad = squad?;
            if squad.0 != my_squad {
                return None;
            }
            Some((p.client_id, p.name.clone(), hp.map_or(0.0, |h| h.0), state.copied().unwrap_or_default(), Some(entity) == ctx.local))
        })
        .collect();
    members.sort_by_key(|(id, _, _, _, _)| *id);
    for (row, mut text, mut color) in &mut rows {
        let line = members.get(row.0).map(|(_, name, hp, state, me)| {
            let marker = match state {
                PlayerState::Alive | PlayerState::Dropping => format!("{hp:.0}"),
                PlayerState::Downed => "DOWN".into(),
                _ => "×".into(),
            };
            format!("{}{}  {}", if *me { "› " } else { "" }, name, marker)
        });
        set_text(&mut text, line.unwrap_or_default());
        color.0 = if members.get(row.0).is_some_and(|(_, _, _, state, _)| *state == PlayerState::Downed) {
            AMBER
        } else if members.get(row.0).is_some_and(|(_, _, hp, state, _)| *hp <= 0.0 || *state == PlayerState::Dead) {
            RED
        } else {
            WHITE
        };
    }
}

fn update_scores(
    ctx: Res<HudCtx>,
    info: Query<&EsportsInfo>,
    players: Query<&Squad>,
    mut root: Query<&mut Visibility, With<ScoreRoot>>,
    mut rows: Query<(&ScoreRow, &mut Text, &mut TextColor)>,
) {
    let visible = info.iter().next().is_some() && ctx.in_progress();
    for mut vis in &mut root {
        set_visible(&mut vis, visible);
    }
    let Some(info) = info.iter().next() else { return };
    if !visible {
        return;
    }
    let my_squad = ctx.local.and_then(|e| players.get(e).ok()).map(|s| s.0);
    let mut standings: Vec<(u8, f32, u8, u8)> = (0..SQUAD_COUNT as u8)
        .map(|s| {
            let i = s as usize;
            (s, info.squad_scores.get(i).copied().unwrap_or(0.0), info.squad_alive.get(i).copied().unwrap_or(0), info.squad_placements.get(i).copied().unwrap_or(0))
        })
        .filter(|(_, score, alive, place)| *score != 0.0 || *alive > 0 || *place > 0)
        .collect();
    standings.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    if let Some(me) = my_squad
        && !standings.iter().take(SCORE_ROWS).any(|(s, _, _, _)| *s == me)
        && let Some(row) = standings.iter().position(|(s, _, _, _)| *s == me)
    {
        let entry = standings[row];
        if standings.len() >= SCORE_ROWS {
            standings[SCORE_ROWS - 1] = entry;
        }
    }
    for (row, mut text, mut color) in &mut rows {
        if let Some((squad, score, alive, place)) = standings.get(row.0) {
            let status = if *alive > 0 { format!("{alive}↑") } else if *place > 0 { format!("#{place}") } else { "—".into() };
            set_text(&mut text, format!("{}  {:.1}  {}", squad_name(*squad), score, status));
            color.0 = if Some(*squad) == my_squad { ACCENT } else { WHITE };
        } else {
            set_text(&mut text, "");
        }
    }
}

fn update_relays(
    ctx: Res<HudCtx>,
    info: Query<&EsportsInfo>,
    cores: Query<&RelayCore>,
    mut root: Query<&mut Visibility, With<RelayRoot>>,
    mut rows: Query<(&RelayRow, &mut Text, &mut TextColor)>,
) {
    let visible = ctx.in_progress() && info.iter().next().is_some();
    for mut vis in &mut root {
        set_visible(&mut vis, visible);
    }
    if !visible {
        return;
    }
    let unlocked = info.iter().next().is_some_and(|i| i.relays_unlocked);
    let mut cores: Vec<RelayCore> = cores.iter().copied().collect();
    cores.sort_by_key(|c| c.id);
    for (row, mut text, mut color) in &mut rows {
        if let Some(core) = cores.get(row.0) {
            let (state, c) = match core.state {
                RelayCoreState::Vault if !unlocked => ("locked".into(), DIM),
                RelayCoreState::Vault => ("vault".into(), ACCENT),
                RelayCoreState::Carried => (format!("carried · {}", core.carrier_client_id.map(|id| format!("{:04x}", id as u16)).unwrap_or_default()), AMBER),
                RelayCoreState::Dropped => ("dropped".into(), RED),
                RelayCoreState::Deposited => ("deposited".into(), ZONE),
            };
            let progress = if core.channel_total > 0.0 && core.channel > 0.0 {
                format!(" {:.0}%", (core.channel / core.channel_total * 100.0).min(100.0))
            } else {
                String::new()
            };
            set_text(&mut text, format!("Core {} · {state}{progress}", core.id + 1));
            color.0 = c;
        } else {
            set_text(&mut text, "");
        }
    }
}

fn update_prompt(
    ctx: Res<HudCtx>,
    info: Query<&EsportsInfo>,
    cores: Query<&RelayCore>,
    ports: Query<&RelayPort>,
    players: Query<(&Player, &Squad, &PlayerState, &NetTransform)>,
    mut root: Query<&mut Visibility, With<ObjectivePrompt>>,
    mut text: Query<&mut Text, With<ObjectivePromptText>>,
) {
    let mut prompt = String::new();
    if ctx.playing() && info.iter().next().is_some() {
        let pos = ctx.pos;
        let local = ctx.local.and_then(|e| players.get(e).ok());
        let my_client_id = local.map(|(p, ..)| p.client_id);
        let carrying = my_client_id.is_some_and(|id| {
            cores.iter().any(|c| c.state == RelayCoreState::Carried && c.carrier_client_id == Some(id))
        });
        if carrying {
            if ports.iter().any(|p| p.pos.distance(pos) <= PICKUP_RANGE + 0.4) {
                prompt = format!("E — START RELAY DEPOSIT ({RELAY_DEPOSIT_CHANNEL:.0}s)");
            } else {
                prompt = "CARRYING RELAY CORE — reach a Crown deposit port".into();
            }
        } else if local.is_some_and(|(_, squad, ..)| players.iter().any(|(p, sq, state, net)| {
            squad == sq && *state == PlayerState::Alive && net.pos.distance(pos) <= PICKUP_RANGE + 0.5
                && cores.iter().any(|c| c.state == RelayCoreState::Carried && c.carrier_client_id == Some(p.client_id))
        })) {
            prompt = format!("E — RECEIVE TEAMMATE'S CORE ({RELAY_HANDOFF_CHANNEL:.0}s)");
        } else if let Some(core) = cores.iter().filter(|c| matches!(c.state, RelayCoreState::Vault | RelayCoreState::Dropped)).min_by(|a, b| {
            let ap = if a.state == RelayCoreState::Vault { a.home_pos } else { a.pos };
            let bp = if b.state == RelayCoreState::Vault { b.home_pos } else { b.pos };
            ap.distance(pos).partial_cmp(&bp.distance(pos)).unwrap_or(std::cmp::Ordering::Equal)
        }) {
            let core_pos = if core.state == RelayCoreState::Vault { core.home_pos } else { core.pos };
            if core_pos.distance(pos) <= PICKUP_RANGE + 0.4 {
                prompt = if core.state == RelayCoreState::Vault {
                    format!("E — START CORE EXTRACTION ({RELAY_EXTRACT_CHANNEL:.0}s)")
                } else {
                    "E — RECOVER DROPPED CORE".into()
                };
            }
        }
    }
    for mut vis in &mut root {
        set_visible(&mut vis, !prompt.is_empty());
    }
    for mut text in &mut text {
        set_text(&mut text, &prompt);
    }
}

fn on_esports_event(ev: On<EsportsEvent>, mut commands: Commands, list: Query<(Entity, Option<&Children>), With<ToastList>>) {
    let Some((list, children)) = list.iter().next() else { return };
    if let Some(children) = children {
        let excess = (children.len() + 1).saturating_sub(MAX_TOASTS);
        for child in children.iter().take(excess) {
            commands.entity(child).despawn();
        }
    }
    let squad = ev.squad.map(squad_name).unwrap_or_else(|| "Arena".into());
    let (body, color) = match ev.kind {
        EsportsEventKind::FinalArena => ("Final arena revealed".into(), ZONE),
        EsportsEventKind::RelaysUnlocked => ("Relay cores unlocked".into(), ACCENT),
        EsportsEventKind::RelayExtracted => (format!("{squad} picked up a core"), ACCENT),
        EsportsEventKind::RelayDropped => (format!("{squad} dropped a core"), RED),
        EsportsEventKind::RelayDeposited => (format!("{squad} deposited a core"), AMBER),
        EsportsEventKind::RelayStolen => (format!("{squad} stole a relay deposit"), AMBER),
        EsportsEventKind::BeaconActive => ("Final beacon active".into(), AMBER),
        EsportsEventKind::BeaconClaimed => (format!("{squad} claimed the beacon"), AMBER),
        EsportsEventKind::ChampionCrown => (format!("{squad} takes the Crown"), ZONE),
        EsportsEventKind::PowerWeaponAnnounced => (format!("{} spawning in 15s", power_name(ev.relay)), AMBER),
        EsportsEventKind::PowerWeaponAvailable => (format!("{} available", power_name(ev.relay)), ACCENT),
    };
    let row = commands
        .spawn((
            Toast { age: 0.0 },
            ToastPart(PANEL_EDGE),
            Node { padding: UiRect::axes(px(10), px(4)), border_radius: BorderRadius::all(px(4)), ..default() },
            BackgroundColor(Color::srgba(0.035, 0.050, 0.075, 0.76)),
        ))
        .with_children(|r| {
            r.spawn((Text::new(body), font(14.0), TextColor(color), ToastPart(color)));
        })
        .id();
    commands.entity(list).add_child(row);
}

fn fade_toasts(
    mut commands: Commands,
    time: Res<Time>,
    mut toasts: Query<(Entity, &mut Toast, &mut BackgroundColor, &Children)>,
    mut texts: Query<(&ToastPart, &mut TextColor), Without<Toast>>,
) {
    for (entity, mut toast, mut bg, children) in &mut toasts {
        toast.age += time.delta_secs();
        if toast.age >= TOAST_LIFETIME {
            commands.entity(entity).despawn();
            continue;
        }
        let alpha = if toast.age > TOAST_LIFETIME - 1.0 { TOAST_LIFETIME - toast.age } else { 1.0 };
        bg.0 = bg.0.with_alpha(0.76 * alpha);
        for &child in children {
            if let Ok((part, mut color)) = texts.get_mut(child) {
                color.0 = part.0.with_alpha(part.0.alpha() * alpha);
            }
        }
    }
}
