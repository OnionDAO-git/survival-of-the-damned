//! Tribute Gate broadcast board. Keyboard selection also works with pointer lock.
use super::{ACCENT, AMBER, DIM, HudSet, WHITE, ZONE, label, set_color, set_text, set_visible};
use crate::common::LocalPlayer;
use bevy::prelude::*;
use bevy::ui_widgets::{Activate, Button};
use bevy_replicon::prelude::*;
use sotd_shared::{
    draft_series::{DraftBoard, GatePicked, PickGate},
    esports,
    protocol::Player,
};

#[derive(Component)]
struct Board;
#[derive(Component)]
enum Field {
    Arena,
    Turn,
    Order,
    Gate(u8),
}

#[derive(Component)]
struct Receipt;
#[derive(Resource, Default)]
struct LatestPicks {
    text: String,
    expires: f64,
}

pub(super) fn build(app: &mut App) {
    app.init_resource::<LatestPicks>()
        .add_observer(announce)
        .add_observer(on_gate_activated)
        .add_systems(Startup, spawn)
        .add_systems(Update, (update, receipt).in_set(HudSet::Update));
}

fn on_gate_activated(
    activate: On<Activate>,
    fields: Query<&Field>,
    board: Query<&DraftBoard>,
    local: Query<&Player, With<LocalPlayer>>,
    mut commands: Commands,
) {
    let Ok(Field::Gate(gate)) = fields.get(activate.entity) else { return };
    let (Ok(b), Ok(player)) = (board.single(), local.single()) else { return };
    let pick = PickGate { round: b.round, gate: *gate };
    if b.accepts(player.client_id, pick) {
        commands.client_trigger(pick);
    }
}

fn announce(p: On<GatePicked>, mut latest: ResMut<LatestPicks>, time: Res<Time<Real>>) {
    latest.text = format!(
        "{}   /   SQUAD {:02} LOCKS GATE {:02}",
        if p.timeout { "AUTO PICK" } else { "GATE LOCK" },
        p.squad + 1,
        p.gate + 1
    );
    latest.expires = time.elapsed_secs_f64() + 3.;
}
fn receipt(time: Res<Time<Real>>, latest: Res<LatestPicks>, mut q: Query<(&mut Text, &mut Visibility), With<Receipt>>) {
    if let Ok((mut text, mut vis)) = q.single_mut() {
        set_visible(&mut vis, time.elapsed_secs_f64() < latest.expires);
        set_text(&mut text, &latest.text);
    }
}

fn spawn(mut commands: Commands) {
    commands.spawn((
        Receipt,
        label("", 15., AMBER),
        GlobalZIndex(151),
        Visibility::Hidden,
        BackgroundColor(Color::srgb(0.03, 0.05, 0.07)),
        Node {
            position_type: PositionType::Absolute,
            left: px(12),
            bottom: px(12),
            padding: UiRect::all(px(6)),
            ..default()
        },
    ));
    commands
        .spawn((
            Board,
            GlobalZIndex(150),
            Visibility::Hidden,
            BackgroundColor(Color::srgba(0.02, 0.03, 0.05, 0.96)),
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: px(5),
                ..default()
            },
        ))
        .with_children(|p| {
            p.spawn(label("CROWNFALL CIRCUIT     /     LAUNCH CONTROL", 13., ACCENT));
            p.spawn(label("TRIBUTE GATE DRAFT", 32., WHITE));
            p.spawn((Field::Arena, label("", 19., WHITE)));
            p.spawn((Field::Turn, label("", 19., AMBER)));
            p.spawn((Node {
                width: vmin(62),
                height: vmin(62),
                flex_shrink: 0.,
                ..default()
            },))
                .with_children(|map| {
                    // River-ring diagram uses the same world X/Z orientation and radius as server spawns.
                    map.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: percent(8),
                            top: percent(8),
                            width: percent(84),
                            height: percent(84),
                            border: UiRect::all(px(4)),
                            border_radius: BorderRadius::MAX,
                            ..default()
                        },
                        BorderColor::all(Color::srgb(0.10, 0.36, 0.48)),
                        BackgroundColor(Color::srgb(0.04, 0.09, 0.13)),
                    ));
                    for (s, x, y) in [
                        ("N / SNOW", 42, 23),
                        ("FOREST", 19, 48),
                        ("WASTE", 68, 48),
                        ("S / DESERT", 40, 75),
                        ("CROWN", 42, 48),
                    ] {
                        map.spawn((
                            label(s, 12., DIM),
                            Node {
                                position_type: PositionType::Absolute,
                                left: percent(x),
                                top: percent(y),
                                ..default()
                            },
                        ));
                    }
                    for g in 0..16 {
                        let pos = esports::gate_position(g as usize, 1) / esports::SQUAD_GATE_RADIUS * 42.;
                        map.spawn((
                            Field::Gate(g),
                            Button,
                            label("", 15., WHITE),
                            TextLayout::justify(Justify::Center),
                            Node {
                                position_type: PositionType::Absolute,
                                left: percent(44. + pos.x),
                                top: percent(46. + pos.y),
                                width: percent(12),
                                ..default()
                            },
                            BackgroundColor(Color::srgb(0.07, 0.12, 0.17)),
                        ));
                    }
                });
            p.spawn(label("PICK ORDER   /   SQUADS", 12., ACCENT));
            p.spawn((Field::Order, label("", 16., WHITE)));
        });
}

fn update(
    board: Query<&DraftBoard>,
    local: Query<&Player, With<LocalPlayer>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut cursor: Local<u8>,
    mut commands: Commands,
    mut root: Query<&mut Visibility, With<Board>>,
    mut fields: Query<(&Field, &mut Text, &mut TextColor)>,
) {
    let Ok(mut vis) = root.single_mut() else { return };
    let Ok(b) = board.single() else {
        set_visible(&mut vis, false);
        return;
    };
    set_visible(&mut vis, true);
    let active = b.current();
    let mine = active
        .and_then(|s| b.captains[s as usize])
        .is_some_and(|c| local.single().is_ok_and(|p| p.client_id == c));
    if mine {
        if !b.free(*cursor) {
            *cursor = b.lowest_free().unwrap_or(0);
        }
        let step = if keys.just_pressed(KeyCode::ArrowLeft) {
            15
        } else if keys.just_pressed(KeyCode::ArrowRight) {
            1
        } else {
            0
        };
        if step != 0 {
            for _ in 0..16 {
                *cursor = (*cursor + step) % 16;
                if b.free(*cursor) {
                    break;
                }
            }
        }
        if keys.just_pressed(KeyCode::Enter) {
            commands.client_trigger(PickGate { round: b.round, gate: *cursor });
        }
    }
    for (field, mut text, mut color) in &mut fields {
        match *field {
            Field::Arena => set_text(&mut text, format!("FINAL ARENA   /   {}", b.final_arena)),
            Field::Turn => {
                let line = if mine {
                    format!("YOUR PICK   /   CLICK GATE OR ← → SELECT   ·   ENTER LOCKS GATE {:02}", *cursor + 1)
                } else if let Some(s) = active {
                    format!("ON THE CLOCK   /   SQUAD {:02}", s + 1)
                } else {
                    "ALL GATES LOCKED".into()
                };
                set_text(
                    &mut text,
                    format!(
                        "{line}     ·     {}s PICK   /   {}s TOTAL",
                        b.turn_seconds, b.total_seconds
                    ),
                );
            }
            Field::Order => set_text(
                &mut text,
                b.order
                    .iter()
                    .map(|s| {
                        if Some(*s) == active {
                            format!("[{:02}]", s + 1)
                        } else {
                            format!("{:02}", s + 1)
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("   "),
            ),
            Field::Gate(g) => {
                let owner = b.gates.iter().position(|&a| a == Some(g));
                let (line, c) = if let Some(s) = owner {
                    (format!("{:02}\nS{:02}", g + 1, s + 1), ZONE)
                } else if mine && g == *cursor {
                    (format!("▶{:02}", g + 1), AMBER)
                } else {
                    (format!("{:02}", g + 1), ACCENT)
                };
                set_text(&mut text, line);
                set_color(&mut color, c);
            }
        }
    }
}
