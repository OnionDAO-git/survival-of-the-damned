use super::{ACCENT, AMBER, HudCtx, HudSet, WHITE, label, set_color, set_text, set_visible};
use crate::common::ClientConfig;
use bevy::prelude::*;
use sotd_shared::{draft_series::SeriesTable, protocol::MatchPhase};

#[derive(Component)]
struct Table;
#[derive(Component)]
enum Field {
    Header,
    Row(usize),
}

pub(super) fn build(app: &mut App) {
    app.add_systems(Startup, spawn)
        .add_systems(Update, update.in_set(HudSet::Update));
}
fn spawn(mut commands: Commands) {
    commands
        .spawn((
            Table,
            Visibility::Hidden,
            GlobalZIndex(160),
            BackgroundColor(Color::srgba(0.025, 0.04, 0.06, 0.96)),
            Node {
                position_type: PositionType::Absolute,
                top: px(12),
                right: px(12),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(px(10)),
                ..default()
            },
        ))
        .with_children(|p| {
            p.spawn((Field::Header, label("", 14., ACCENT)));
            for i in 0..16 {
                p.spawn((Field::Row(i), label("", 15., WHITE)));
            }
        });
}
fn update(
    table: Query<&SeriesTable>,
    ctx: Res<HudCtx>,
    config: Res<ClientConfig>,
    keys: Res<ButtonInput<KeyCode>>,
    mut folded: Local<bool>,
    mut root: Query<&mut Visibility, With<Table>>,
    mut fields: Query<(&Field, &mut Text, &mut TextColor, &mut Node)>,
) {
    let Ok(mut vis) = root.single_mut() else { return };
    let ended = matches!(
        ctx.phase,
        Some(MatchPhase::Intermission { .. } | MatchPhase::Ended { .. })
    );
    let Ok(t) = table.single() else {
        set_visible(&mut vis, false);
        return;
    };
    set_visible(&mut vis, ended || config.broadcast);
    if !ended && !config.broadcast {
        return;
    }
    if config.broadcast && (keys.just_pressed(KeyCode::KeyJ) || keys.just_pressed(KeyCode::KeyT)) {
        *folded = !*folded;
    }
    let expanded = ended || !*folded;
    for (field, mut text, mut color, mut node) in &mut fields {
        match field {
            Field::Header => {
                let title = if let Some(champ) = t.champion {
                    format!("SERIES CHAMPION  /  S{:02}", champ + 1)
                } else {
                    format!(
                        "{}  /  {} OF {} PLAYED",
                        if t.finals { "FINALS" } else { "SERIES" },
                        t.played,
                        t.length
                    )
                };
                let toggle = if config.broadcast && !ended { "   [J/T]" } else { "" };
                set_text(&mut text, format!("{title}{toggle}"));
            }
            Field::Row(i) => {
                let row = t.standings.get(*i).filter(|_| expanded);
                let display = if row.is_some() { Display::Flex } else { Display::None };
                if node.display != display {
                    node.display = display;
                }
                if let Some(r) = row {
                    let crown = t.finals && r.eligible();
                    let details = if ended {
                        format!("   BEST {:.1}   ELIM {:.1}   OBJ {:.1}", r.best, r.elimination_credit, r.objectives)
                    } else {
                        String::new()
                    };
                    set_text(
                        &mut text,
                        format!(
                            "{:02}    S{:02}    {:5.1} pts    {} W{}{details}",
                            i + 1,
                            r.squad + 1,
                            r.total,
                            r.wins,
                            if crown { "   CROWN" } else { "" }
                        ),
                    );
                    set_color(
                        &mut color,
                        if crown || Some(r.squad) == t.champion {
                            AMBER
                        } else if ctx.squad == Some(r.squad) {
                            ACCENT
                        } else {
                            WHITE
                        },
                    );
                }
            }
        }
    }
}
