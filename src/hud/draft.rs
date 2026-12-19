//! Map-centric Tribute Gate draft HUD. It only appears while an esports draft is active.

use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::InteractionDisabled;
use bevy::ui_widgets::{Activate, Button};
use bevy_replicon::prelude::ClientTriggerExt;
use sotd_shared::esports::{ESPORTS_SQUADS, SQUAD_GATE_RADIUS, gate_position};
use sotd_shared::protocol::{DraftInfo, DraftPickRequest, EsportsInfo, MatchInfo, MatchPhase};

use super::{
    ACCENT, AMBER, DIM, HudSet, PANEL_EDGE, WHITE, label, layer, mmss, panel, set_color, set_text,
    set_visible,
};
use crate::common::{ClientConfig, ConnStatus, LocalPlayer};
use sotd_shared::protocol::Player;

const MAP_SIZE: f32 = 390.0;
const GATE_SIZE_PERCENT: f32 = 10.5;
const GATE_RADIUS_PERCENT: f32 = 37.0;
const BIOME_DIRECTION_LABELS: &str =
    "NORTH · SNOW    WEST · FOREST    EAST · WASTELAND    SOUTH · DESERT";

pub(super) fn build(app: &mut App) {
    app.add_systems(Startup, spawn)
        .add_systems(Update, update.in_set(HudSet::Update))
        .add_observer(on_gate_activated);
}

#[derive(Component)]
struct DraftRoot;

#[derive(Component, Clone, Copy)]
enum DraftText {
    CurrentSquad,
    Role,
    PickTimer,
    OverallTimer,
    Progress,
}

#[derive(Component, Clone, Copy)]
struct GateButton(u8);

#[derive(Component, Clone, Copy)]
struct GateOwner(u8);

#[derive(Component, Clone, Copy)]
struct PickSlot(usize);

fn spawn(mut commands: Commands) {
    commands
        .spawn(layer("HUD Tribute Gate draft", 36))
        .with_children(|layer| {
            layer
                .spawn((
                    DraftRoot,
                    Node {
                        width: percent(100),
                        height: percent(100),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.012, 0.018, 0.03, 0.86)),
                    Visibility::Hidden,
                ))
                .with_children(|root| {
                    root.spawn(panel(Node {
                        width: px(760),
                        max_width: percent(96),
                        padding: UiRect::all(px(16)),
                        flex_direction: FlexDirection::Row,
                        flex_wrap: FlexWrap::Wrap,
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        column_gap: px(16),
                        row_gap: px(12),
                        ..default()
                    }))
                    .with_children(|content| {
                        content
                            .spawn(Node {
                                width: px(MAP_SIZE),
                                flex_direction: FlexDirection::Column,
                                align_items: AlignItems::Center,
                                row_gap: px(6),
                                ..default()
                            })
                            .with_children(|map_column| {
                                map_column.spawn((
                                    label("TRIBUTE GATE DRAFT", 21.0, WHITE),
                                    TextLayout::justify(Justify::Center),
                                ));
                                map_column.spawn((
                                    label(BIOME_DIRECTION_LABELS, 10.0, DIM),
                                    TextLayout::justify(Justify::Center),
                                ));

                                map_column
                                    .spawn((
                                        Node {
                                            position_type: PositionType::Relative,
                                            width: px(MAP_SIZE),
                                            height: px(MAP_SIZE),
                                            ..default()
                                        },
                                        BackgroundColor(Color::srgba(0.025, 0.04, 0.06, 0.72)),
                                        BorderColor::all(PANEL_EDGE),
                                    ))
                                    .with_children(|map| {
                                        map.spawn((
                                            Node {
                                                position_type: PositionType::Absolute,
                                                left: percent(11),
                                                top: percent(11),
                                                width: percent(78),
                                                height: percent(78),
                                                border: UiRect::all(px(1)),
                                                border_radius: BorderRadius::MAX,
                                                ..default()
                                            },
                                            BorderColor::all(ACCENT.with_alpha(0.28)),
                                        ));
                                        map.spawn((
                                            Node {
                                                position_type: PositionType::Absolute,
                                                left: percent(37),
                                                top: percent(37),
                                                width: percent(26),
                                                height: percent(26),
                                                border: UiRect::all(px(1)),
                                                border_radius: BorderRadius::MAX,
                                                justify_content: JustifyContent::Center,
                                                align_items: AlignItems::Center,
                                                flex_direction: FlexDirection::Column,
                                                ..default()
                                            },
                                            BackgroundColor(Color::srgba(0.05, 0.09, 0.13, 0.9)),
                                            BorderColor::all(ACCENT.with_alpha(0.38)),
                                        ))
                                        .with_children(
                                            |core| {
                                                core.spawn((
                                                    label("CROWN", 12.0, ACCENT),
                                                    TextLayout::justify(Justify::Center),
                                                ));
                                                core.spawn((
                                                    label("TRIBUTE", 9.0, DIM),
                                                    TextLayout::justify(Justify::Center),
                                                ));
                                            },
                                        );

                                        for gate in 0..ESPORTS_SQUADS {
                                            let direction =
                                                gate_position(gate, 1) / SQUAD_GATE_RADIUS;
                                            let offset = GATE_SIZE_PERCENT * 0.5;
                                            let left =
                                                50.0 + GATE_RADIUS_PERCENT * direction.x - offset;
                                            let top =
                                                50.0 - GATE_RADIUS_PERCENT * direction.y - offset;
                                            map.spawn((
                                                Button,
                                                GateButton(gate as u8),
                                                InteractionDisabled,
                                                Node {
                                                    position_type: PositionType::Absolute,
                                                    left: percent(left),
                                                    top: percent(top),
                                                    width: percent(GATE_SIZE_PERCENT),
                                                    height: percent(GATE_SIZE_PERCENT),
                                                    justify_content: JustifyContent::Center,
                                                    align_items: AlignItems::Center,
                                                    border: UiRect::all(px(2)),
                                                    border_radius: BorderRadius::all(px(8)),
                                                    ..default()
                                                },
                                                BackgroundColor(Color::srgba(
                                                    0.08, 0.11, 0.14, 0.88,
                                                )),
                                                BorderColor::all(AMBER.with_alpha(0.7)),
                                                label(format!("{:02}", gate + 1), 14.0, WHITE),
                                                TextLayout::justify(Justify::Center),
                                            ))
                                            .with_children(|button| {
                                                button.spawn((
                                                    GateOwner(gate as u8),
                                                    label("", 8.0, WHITE),
                                                    TextLayout::justify(Justify::Center),
                                                    Node {
                                                        position_type: PositionType::Absolute,
                                                        left: percent(0),
                                                        right: percent(0),
                                                        bottom: px(0),
                                                        ..default()
                                                    },
                                                ));
                                            });
                                        }
                                    });

                                map_column.spawn((
                                    label(
                                        "OPEN GATES ARE AVAILABLE · FILLED GATES ARE TAKEN",
                                        10.0,
                                        DIM,
                                    ),
                                    TextLayout::justify(Justify::Center),
                                ));
                            });

                        content
                            .spawn(panel(Node {
                                width: px(300),
                                padding: UiRect::all(px(12)),
                                flex_direction: FlexDirection::Column,
                                row_gap: px(9),
                                ..default()
                            }))
                            .with_children(|details| {
                                details.spawn((
                                    DraftText::CurrentSquad,
                                    label("WAITING FOR CAPTAINS", 18.0, WHITE),
                                ));
                                details
                                    .spawn((DraftText::Role, label("SPECTATOR VIEW", 13.0, DIM)));
                                details
                                    .spawn(Node {
                                        height: px(1),
                                        width: percent(100),
                                        ..default()
                                    })
                                    .insert(BackgroundColor(PANEL_EDGE));
                                details.spawn((
                                    DraftText::PickTimer,
                                    label("PICK TIMER  —", 15.0, AMBER),
                                ));
                                details.spawn((
                                    DraftText::OverallTimer,
                                    label("OVERALL TIMER  —", 13.0, DIM),
                                ));
                                details
                                    .spawn((DraftText::Progress, label("PICK ORDER", 12.0, DIM)));
                                details
                                    .spawn(Node {
                                        display: Display::Grid,
                                        grid_template_columns: RepeatedGridTrack::auto(4),
                                        column_gap: px(5),
                                        row_gap: px(5),
                                        ..default()
                                    })
                                    .with_children(|grid| {
                                        for i in 0..ESPORTS_SQUADS {
                                            grid.spawn((
                                                PickSlot(i),
                                                label("", 11.0, DIM),
                                                TextLayout::justify(Justify::Center),
                                                Node {
                                                    width: px(62),
                                                    height: px(38),
                                                    justify_content: JustifyContent::Center,
                                                    align_items: AlignItems::Center,
                                                    border: UiRect::all(px(1)),
                                                    border_radius: BorderRadius::all(px(4)),
                                                    ..default()
                                                },
                                                BackgroundColor(Color::NONE),
                                                BorderColor::all(PANEL_EDGE),
                                            ));
                                        }
                                    });
                                details.spawn((
                                    label("CAPTAINS PICK · SQUADS WATCH", 10.0, DIM),
                                    TextLayout::justify(Justify::Center),
                                ));
                            });
                    });
                });
        });
}

fn squad_color(squad: u8) -> Color {
    Color::hsl(squad as f32 * (360.0 / ESPORTS_SQUADS as f32), 0.72, 0.56)
}

fn update(
    mut commands: Commands,
    config: Res<ClientConfig>,
    conn: Res<ConnStatus>,
    match_info: Query<&MatchInfo>,
    esports: Query<&EsportsInfo>,
    drafts: Query<&DraftInfo>,
    local: Query<&Player, With<LocalPlayer>>,
    mut root: Query<&mut Visibility, With<DraftRoot>>,
    mut texts: Query<
        (&DraftText, &mut Text, &mut TextColor),
        (
            With<DraftText>,
            Without<GateButton>,
            Without<GateOwner>,
            Without<PickSlot>,
        ),
    >,
    mut gates: Query<
        (
            Entity,
            &GateButton,
            Option<&Hovered>,
            Option<&InteractionDisabled>,
            &mut TextColor,
            &mut BackgroundColor,
            &mut BorderColor,
        ),
        (
            With<GateButton>,
            Without<DraftText>,
            Without<GateOwner>,
            Without<PickSlot>,
        ),
    >,
    mut gate_owners: Query<
        (&GateOwner, &mut Text, &mut TextColor),
        (
            With<GateOwner>,
            Without<DraftText>,
            Without<GateButton>,
            Without<PickSlot>,
        ),
    >,
    mut pick_slots: Query<
        (
            &PickSlot,
            &mut Node,
            &mut Text,
            &mut TextColor,
            &mut BackgroundColor,
            &mut BorderColor,
        ),
        (
            With<PickSlot>,
            Without<DraftText>,
            Without<GateButton>,
            Without<GateOwner>,
        ),
    >,
) {
    let phase_is_drafting = match_info
        .iter()
        .any(|info| matches!(&info.phase, MatchPhase::Drafting { .. }));
    let draft = drafts.iter().next();
    let is_esports = esports.iter().next().is_some();
    let active = is_esports && phase_is_drafting && draft.is_some() && !config.menu;
    for mut visibility in &mut root {
        set_visible(&mut visibility, active);
    }
    let Some(draft) = draft.filter(|_| active) else {
        return;
    };

    let current_squad = draft.current_squad;
    let current_turn = current_squad.and_then(|squad| {
        draft
            .pick_order
            .iter()
            .position(|candidate| *candidate == squad)
    });
    let local_id = if config.broadcast {
        None
    } else {
        local.iter().next().map(|player| player.client_id)
    };
    let is_captain_turn = current_squad
        .and_then(|squad| draft.captains.get(squad as usize).copied().flatten())
        .is_some_and(|captain| Some(captain) == local_id);
    let turn_is_open =
        current_turn.is_some_and(|turn| draft.picks.get(turn).is_some_and(Option::is_none));
    let can_pick = is_captain_turn && turn_is_open && matches!(*conn, ConnStatus::Connected);
    let mut taken_by = [None; ESPORTS_SQUADS];
    for (turn, squad) in draft.pick_order.iter().copied().enumerate() {
        if let Some(gate) = draft.picks.get(turn).copied().flatten()
            && let Some(owner) = taken_by.get_mut(gate as usize)
        {
            *owner = Some(squad);
        }
    }
    let picks_made = draft.picks.iter().filter(|pick| pick.is_some()).count();

    for (part, mut text, mut color) in &mut texts {
        let (value, tint) = match part {
            DraftText::CurrentSquad => current_squad.map_or_else(
                || ("WAITING FOR CAPTAINS".to_string(), DIM),
                |squad| {
                    let order =
                        current_turn.map_or("—".to_string(), |turn| format!("{:02}", turn + 1));
                    (
                        format!("SQUAD {:02} · PICK {order}/16", squad + 1),
                        if can_pick { AMBER } else { WHITE },
                    )
                },
            ),
            DraftText::Role => {
                if can_pick {
                    ("YOUR PICK · CLICK AN OPEN GATE".to_string(), AMBER)
                } else if config.broadcast {
                    ("BROADCAST · SPECTATOR VIEW".to_string(), DIM)
                } else {
                    ("SPECTATOR VIEW · CAPTAIN PICKS".to_string(), DIM)
                }
            }
            DraftText::PickTimer => (format!("PICK TIMER  {}", mmss(draft.pick_remaining)), AMBER),
            DraftText::OverallTimer => (
                format!("OVERALL TIMER  {}", mmss(draft.overall_remaining)),
                DIM,
            ),
            DraftText::Progress => (
                format!(
                    "PICK ORDER  ·  {picks_made}/{} PICKS MADE",
                    draft.pick_order.len()
                ),
                DIM,
            ),
        };
        set_text(&mut text, value);
        set_color(&mut color, tint);
    }

    for (entity, gate, hovered, disabled, mut text_color, mut background, mut border) in &mut gates
    {
        let owner = taken_by.get(gate.0 as usize).copied().flatten();
        let enabled = can_pick && owner.is_none();
        if enabled && disabled.is_some() {
            commands.entity(entity).remove::<InteractionDisabled>();
        } else if !enabled && disabled.is_none() {
            commands.entity(entity).insert(InteractionDisabled);
        }
        let color = owner.map_or_else(
            || {
                if can_pick {
                    AMBER.with_alpha(0.2)
                } else {
                    WHITE.with_alpha(0.05)
                }
            },
            |squad| squad_color(squad).with_alpha(0.68),
        );
        let edge = owner.map_or_else(
            || {
                if can_pick {
                    AMBER
                } else {
                    WHITE.with_alpha(0.30)
                }
            },
            |squad| squad_color(squad),
        );
        let hover = enabled && hovered.is_some_and(|hovered| hovered.0);
        background.0 = if hover { AMBER.with_alpha(0.42) } else { color };
        *border = BorderColor::all(if hover { WHITE } else { edge });
        set_color(
            &mut text_color,
            if owner.is_some() || can_pick {
                WHITE
            } else {
                DIM
            },
        );
    }

    for (owner, mut text, mut color) in &mut gate_owners {
        if let Some(squad) = taken_by.get(owner.0 as usize).copied().flatten() {
            set_text(&mut text, format!("S{:02}", squad + 1));
            set_color(&mut color, WHITE);
        } else {
            set_text(&mut text, "");
        }
    }

    for (slot, mut node, mut text, mut color, mut background, mut border) in &mut pick_slots {
        if let Some(&squad) = draft.pick_order.get(slot.0) {
            node.display = Display::Grid;
            let gate = draft.picks.get(slot.0).copied().flatten();
            let line = gate.map_or_else(
                || format!("{:02}  S{:02}\nOPEN", slot.0 + 1, squad + 1),
                |gate| format!("{:02}  S{:02}\nGATE {:02}", slot.0 + 1, squad + 1, gate + 1),
            );
            set_text(&mut text, line);
            let current = Some(slot.0) == current_turn;
            let tint = if current {
                AMBER
            } else if gate.is_some() {
                squad_color(squad)
            } else {
                DIM
            };
            set_color(&mut color, tint);
            background.0 = if current {
                AMBER.with_alpha(0.15)
            } else {
                Color::NONE
            };
            *border = BorderColor::all(if current {
                AMBER.with_alpha(0.72)
            } else {
                PANEL_EDGE
            });
        } else {
            node.display = Display::None;
        }
    }
}

fn on_gate_activated(
    activate: On<Activate>,
    mut commands: Commands,
    gate_buttons: Query<&GateButton>,
    config: Res<ClientConfig>,
    conn: Res<ConnStatus>,
    match_info: Query<&MatchInfo>,
    esports: Query<&EsportsInfo>,
    drafts: Query<&DraftInfo>,
    local: Query<&Player, With<LocalPlayer>>,
) {
    if config.broadcast
        || config.menu
        || !matches!(*conn, ConnStatus::Connected)
        || esports.iter().next().is_none()
        || !match_info
            .iter()
            .any(|info| matches!(&info.phase, MatchPhase::Drafting { .. }))
    {
        return;
    }
    let Ok(gate) = gate_buttons.get(activate.entity) else {
        return;
    };
    let Some(draft) = drafts.iter().next() else {
        return;
    };
    let Some(squad) = draft.current_squad else {
        return;
    };
    let Some(captain) = draft.captains.get(squad as usize).copied().flatten() else {
        return;
    };
    if local
        .iter()
        .next()
        .is_none_or(|player| player.client_id != captain)
    {
        return;
    }
    let Some(turn) = draft
        .pick_order
        .iter()
        .position(|candidate| *candidate == squad)
    else {
        return;
    };
    if !draft.picks.get(turn).is_some_and(Option::is_none)
        || draft
            .pick_order
            .iter()
            .enumerate()
            .any(|(index, _)| draft.picks.get(index).copied().flatten() == Some(gate.0))
    {
        return;
    }
    commands.client_trigger(DraftPickRequest { gate: gate.0 });
}
