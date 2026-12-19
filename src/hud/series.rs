//! Crownfall series standings. The replicated series entity exists only for esports series,
//! so standard matches never spawn or show this panel. Intermission and match-end states open
//! it automatically; broadcasters can override that visibility with T.

use bevy::prelude::*;
use sotd_shared::esports::SQUAD_COUNT;
use sotd_shared::protocol::{MatchPhase, SeriesStanding, SeriesStandings, Squad};

use super::{
    ACCENT, AMBER, DIM, HudCtx, HudSet, WHITE, ZONE, label, layer, panel, set_color, set_text,
    set_visible,
};
use crate::common::ClientConfig;

const HISTORY_ROWS: usize = 3;

pub(super) fn build(app: &mut App) {
    app.init_resource::<SeriesPanelState>()
        .add_systems(Startup, spawn)
        .add_systems(Update, update.in_set(HudSet::Update));
}

#[derive(Resource, Default)]
struct SeriesPanelState {
    forced: Option<bool>,
    last_auto: Option<bool>,
}

#[derive(Component)]
struct SeriesRoot;
#[derive(Component)]
struct StatusText;
#[derive(Component)]
struct ToggleHint;
#[derive(Component)]
struct SeriesRow(usize);
#[derive(Component)]
struct SeriesRowText(usize);
#[derive(Component)]
struct HistoryText(usize);

fn squad_name(squad: u8) -> String {
    format!("S{:02}", squad + 1)
}

fn spawn(mut commands: Commands) {
    commands
        .spawn(layer("HUD series standings", 26))
        .with_children(|l| {
            l.spawn((
                SeriesRoot,
                panel(Node {
                    position_type: PositionType::Absolute,
                    right: px(16),
                    top: px(72),
                    width: px(348),
                    max_height: percent(84),
                    padding: UiRect::axes(px(12), px(9)),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(5),
                    overflow: Overflow::clip(),
                    ..default()
                }),
                Visibility::Hidden,
            ))
            .with_children(|p| {
                p.spawn(Node {
                    width: percent(100),
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Baseline,
                    ..default()
                })
                .with_children(|h| {
                    h.spawn(label("SERIES STANDINGS", 13.0, ZONE));
                    h.spawn((ToggleHint, label("", 10.0, DIM)));
                });
                p.spawn((StatusText, label("", 12.0, WHITE), TextLayout::no_wrap()));
                p.spawn((
                    label("RK  SQUAD   PTS    W   BEST   ELIM   OBJ", 10.0, DIM),
                    TextLayout::no_wrap(),
                ));
                for i in 0..SQUAD_COUNT {
                    p.spawn((
                        SeriesRow(i),
                        Node {
                            height: px(17),
                            align_items: AlignItems::Center,
                            padding: UiRect::horizontal(px(3)),
                            border_radius: BorderRadius::all(px(3)),
                            ..default()
                        },
                        BackgroundColor::default(),
                        Visibility::Hidden,
                    ))
                    .with_children(|row| {
                        row.spawn((
                            SeriesRowText(i),
                            label("", 11.5, WHITE),
                            TextLayout::no_wrap(),
                        ));
                    });
                }
                p.spawn((
                    Node {
                        width: percent(100),
                        height: px(1),
                        margin: UiRect::vertical(px(2)),
                        ..default()
                    },
                    BackgroundColor(WHITE.with_alpha(0.08)),
                ));
                p.spawn(label("RECENT MATCHES", 10.0, DIM));
                for i in 0..HISTORY_ROWS {
                    p.spawn((HistoryText(i), label("", 11.0, DIM), TextLayout::no_wrap()));
                }
            });
        });
}

fn match_line(series: &SeriesStandings) -> String {
    let mut parts = Vec::new();
    if series.match_length > 0 {
        parts.push(format!(
            "MATCH {} / {}",
            series.current_match, series.match_length
        ));
    } else {
        parts.push(format!("MATCH {}", series.current_match));
    }
    if series.intermission {
        parts.push("INTERMISSION".to_string());
    }
    if series.completed {
        parts.push("SERIES COMPLETE".to_string());
    }
    if let Some(champion) = series.champion {
        parts.push(format!("CHAMPION {}", squad_name(champion)));
    }
    parts.join("  ·  ")
}

fn row_line(rank: usize, standing: &SeriesStanding) -> String {
    format!(
        "{:>2}  {}  {:>5.1}  {:>2}  {:>5.1}  {:>5.1}  {:>5.1}",
        rank,
        squad_name(standing.squad),
        standing.total_points,
        standing.match_wins,
        standing.best_match_score,
        standing.elimination_credit,
        standing.objective_points,
    )
}

fn ordered_standings(series: &SeriesStandings) -> Vec<&SeriesStanding> {
    let mut ordered: Vec<_> = series.standings.iter().collect();
    ordered.sort_by(|left, right| {
        right
            .total_points
            .total_cmp(&left.total_points)
            .then_with(|| right.match_wins.cmp(&left.match_wins))
            .then_with(|| right.best_match_score.total_cmp(&left.best_match_score))
            .then_with(|| right.elimination_credit.total_cmp(&left.elimination_credit))
            .then_with(|| right.objective_points.total_cmp(&left.objective_points))
            .then_with(|| left.squad.cmp(&right.squad))
    });
    ordered
}

fn history_line(index: usize, series: &SeriesStandings) -> String {
    let start = series.history.len().saturating_sub(HISTORY_ROWS);
    let Some(result) = series.history.get(start + index) else {
        return String::new();
    };
    let winner = result
        .winner
        .map(|squad| format!("{} WINS", squad_name(squad)))
        .unwrap_or_else(|| "NO WINNER".to_string());
    format!(
        "M{}  ·  {}  ·  {} SQUADS",
        result.match_number,
        winner,
        result.squads.len()
    )
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn update(
    ctx: Res<HudCtx>,
    config: Res<ClientConfig>,
    keys: Res<ButtonInput<KeyCode>>,
    mut state: ResMut<SeriesPanelState>,
    series_q: Query<&SeriesStandings>,
    squads: Query<&Squad>,
    mut root: Query<&mut Visibility, With<SeriesRoot>>,
    mut status: Query<&mut Text, (With<StatusText>, Without<ToggleHint>)>,
    mut hint: Query<
        &mut Text,
        (
            With<ToggleHint>,
            Without<StatusText>,
            Without<SeriesRowText>,
        ),
    >,
    mut rows: Query<
        (
            &SeriesRow,
            &mut Visibility,
            &mut Node,
            Option<&mut BackgroundColor>,
        ),
        (Without<SeriesRowText>, Without<SeriesRoot>),
    >,
    mut row_texts: Query<
        (&SeriesRowText, &mut Text, &mut TextColor),
        (
            Without<StatusText>,
            Without<ToggleHint>,
            Without<HistoryText>,
        ),
    >,
    mut history: Query<
        (&HistoryText, &mut Text),
        (
            Without<StatusText>,
            Without<ToggleHint>,
            Without<SeriesRowText>,
        ),
    >,
) {
    // The series entity is only replicated for esports series; requiring it rather than
    // EsportsInfo keeps the panel available after per-match esports entities despawn.
    let series = series_q.iter().next();
    let automatic = series.is_some_and(|s| {
        s.intermission || s.completed || matches!(ctx.phase, Some(MatchPhase::Ended { .. }))
    });

    if !config.broadcast {
        state.forced = None;
    } else {
        if state.last_auto != Some(automatic) {
            state.forced = None;
            state.last_auto = Some(automatic);
        }
        let current = state.forced.unwrap_or(automatic);
        if series.is_some() && keys.just_pressed(KeyCode::KeyT) {
            state.forced = Some(!current);
        }
    }
    let visible = series.is_some() && state.forced.unwrap_or(automatic);

    for mut vis in &mut root {
        set_visible(&mut vis, visible);
    }
    let Some(series) = series else { return };
    if !visible {
        return;
    }

    for mut text in &mut status {
        set_text(&mut text, match_line(series));
    }
    for mut text in &mut hint {
        set_text(&mut text, if config.broadcast { "T SHOW/HIDE" } else { "" });
    }

    let local_squad = if config.broadcast {
        None
    } else {
        ctx.local
            .and_then(|entity| squads.get(entity).ok())
            .map(|squad| squad.0)
    };
    let standings = ordered_standings(series);
    for (row, mut vis, mut node, background) in &mut rows {
        let entry = standings.get(row.0).copied();
        let shown = entry.is_some();
        set_visible(&mut vis, shown);
        let display = if shown { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
        if let (Some(standing), Some(mut bg)) = (entry, background) {
            let color = if Some(standing.squad) == local_squad {
                ACCENT.with_alpha(0.16)
            } else if row.0 % 2 == 0 {
                WHITE.with_alpha(0.035)
            } else {
                Color::NONE
            };
            if bg.0 != color {
                bg.0 = color;
            }
        }
    }
    for (row, mut text, mut color) in &mut row_texts {
        if let Some(standing) = standings.get(row.0).copied() {
            set_text(&mut text, row_line(row.0 + 1, standing));
            let c = if Some(standing.squad) == series.champion {
                ZONE
            } else if Some(standing.squad) == local_squad {
                ACCENT
            } else if standing.crown_eligible {
                AMBER
            } else {
                WHITE
            };
            set_color(&mut color, c);
        } else {
            set_text(&mut text, "");
        }
    }

    for (row, mut text) in &mut history {
        set_text(&mut text, history_line(row.0, series));
    }
}
