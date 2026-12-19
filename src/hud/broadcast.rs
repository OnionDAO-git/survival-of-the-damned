//! Broadcast/caster overlay: standings, focused-player card, match/zone line and compact
//! caster key help. The whole tree is spawned once and only exists in broadcast mode.

use bevy::prelude::*;
use sotd_shared::consts::{MAX_CLIENTS, MAX_HP};
use sotd_shared::protocol::{MatchPhase, PlayerState};
use sotd_shared::zone::ZONE_PHASES;

use super::{
    ACCENT, BroadcastRoster, DIM, HudCtx, HudSet, PANEL_EDGE, RED, WHITE, ZONE, broadcast_alive, label, layer, mmss, panel,
    player_color, set_color, set_text, set_visible,
};
use crate::common::{BroadcastCamera, BroadcastCameraMode, ClientConfig, ConnStatus, SpectateTarget};

const STANDINGS_COLUMNS: usize = 2;
const ROWS_PER_COLUMN: usize = MAX_CLIENTS.div_ceil(STANDINGS_COLUMNS);
const HELP: [(&str, &str); 8] = [
    ("F", "FREE"),
    ("O", "ZONE"),
    ("1-9", "FOCUS"),
    ("[ ]", "CYCLE"),
    ("WASD", "FLY"),
    ("Space/Ctrl", "UP/DOWN"),
    ("Shift", "FAST"),
    ("RMB", "LOOK"),
];

pub(super) fn build(app: &mut App) {
    app.add_systems(Startup, spawn).add_systems(Update, update.in_set(HudSet::Update));
}

#[derive(Component, Clone, Copy)]
enum VisibilityPart {
    Root,
    Standing(usize),
}

#[derive(Component, Clone, Copy)]
enum Chip {
    Standing(usize),
    Focus,
}

#[derive(Component, Clone, Copy)]
enum TextPart {
    Mode,
    StandingRank(usize),
    StandingName(usize),
    StandingMeta(usize),
    FocusName,
    FocusHp,
    FocusStats,
    Match,
}

#[derive(Component)]
struct FocusPanel;

#[derive(Component)]
struct FocusHpFill;

fn standings_row(parent: &mut ChildSpawnerCommands, index: usize) {
    parent
        .spawn((
            VisibilityPart::Standing(index),
            Node {
                height: px(17),
                align_items: AlignItems::Center,
                column_gap: px(4),
                padding: UiRect::horizontal(px(4)),
                border_radius: BorderRadius::all(px(3)),
                ..default()
            },
            BackgroundColor::default(),
            Visibility::Hidden,
        ))
        .with_children(|row| {
            row.spawn((
                Node { width: px(7), height: px(7), border_radius: BorderRadius::MAX, flex_shrink: 0.0, ..default() },
                Chip::Standing(index),
                BackgroundColor(WHITE),
            ));
            row.spawn((
                TextPart::StandingRank(index),
                label("", 11.0, DIM),
                Node { width: px(20), flex_shrink: 0.0, ..default() },
            ));
            row.spawn((
                TextPart::StandingName(index),
                label("", 11.0, WHITE),
                TextLayout::no_wrap(),
                Node { flex_grow: 1.0, min_width: px(0), overflow: Overflow::clip(), ..default() },
            ));
            row.spawn((
                TextPart::StandingMeta(index),
                label("", 11.0, DIM),
                TextLayout::no_wrap().with_justify(Justify::Right),
                Node { width: px(34), flex_shrink: 0.0, ..default() },
            ));
        });
}

fn spawn(mut commands: Commands) {
    commands.spawn(layer("HUD broadcast", 24)).with_children(|l| {
        l.spawn((
            VisibilityPart::Root,
            Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() },
            Visibility::Hidden,
        ))
        .with_children(|root| {
            root.spawn(panel(Node {
                position_type: PositionType::Absolute,
                right: px(16),
                // Below the transient kill feed, which owns the top-right corner.
                top: px(172),
                width: px(430),
                max_height: percent(68),
                padding: UiRect::axes(px(10), px(8)),
                flex_direction: FlexDirection::Column,
                row_gap: px(6),
                overflow: Overflow::clip(),
                ..default()
            }))
            .with_children(|panel| {
                panel
                    .spawn(Node { width: percent(100), justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Baseline, ..default() })
                    .with_children(|h| {
                        h.spawn(label("STANDINGS", 12.0, ACCENT));
                        h.spawn((TextPart::Mode, label("FOLLOW", 10.0, DIM)));
                    });
                panel.spawn(Node { width: percent(100), column_gap: px(8), ..default() }).with_children(|columns| {
                    for column in 0..STANDINGS_COLUMNS {
                        columns
                            .spawn(Node {
                                flex_direction: FlexDirection::Column,
                                row_gap: px(1),
                                flex_grow: 1.0,
                                min_width: px(0),
                                ..default()
                            })
                            .with_children(|c| {
                                for row in 0..ROWS_PER_COLUMN {
                                    // Row-major ranks keep small matches compact across both columns.
                                    standings_row(c, row * STANDINGS_COLUMNS + column);
                                }
                            });
                    }
                });
            });

            root.spawn((
                FocusPanel,
                panel(Node {
                    position_type: PositionType::Absolute,
                    left: px(24),
                    bottom: px(24),
                    width: px(330),
                    padding: UiRect::axes(px(14), px(10)),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(7),
                    ..default()
                }),
            ))
            .with_children(|card| {
                card.spawn(label("PLAYER FOCUS", 11.0, ACCENT));
                card.spawn(Node { align_items: AlignItems::Center, column_gap: px(8), ..default() }).with_children(|row| {
                    row.spawn((
                        Node { width: px(10), height: px(10), border_radius: BorderRadius::MAX, flex_shrink: 0.0, ..default() },
                        Chip::Focus,
                        BackgroundColor(WHITE),
                    ));
                    row.spawn((
                        TextPart::FocusName,
                        label("NO TARGET", 20.0, WHITE),
                        TextLayout::no_wrap(),
                        Node { flex_grow: 1.0, min_width: px(0), overflow: Overflow::clip(), ..default() },
                    ));
                });
                card.spawn(Node { align_items: AlignItems::Center, column_gap: px(8), ..default() }).with_children(|row| {
                    row.spawn((TextPart::FocusHp, label("", 13.0, WHITE), Node { width: px(48), flex_shrink: 0.0, ..default() }));
                    row.spawn((
                        Node {
                            flex_grow: 1.0,
                            height: px(7),
                            border_radius: BorderRadius::all(px(3)),
                            overflow: Overflow::clip(),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.10)),
                    ))
                    .with_children(|bar| {
                        bar.spawn((FocusHpFill, Node { width: percent(0), height: percent(100), ..default() }, BackgroundColor(RED)));
                    });
                });
                card.spawn((TextPart::FocusStats, label("", 13.0, DIM), TextLayout::no_wrap()));
                card.spawn((TextPart::Match, label("", 12.0, DIM), TextLayout::no_wrap()));
            });

            root.spawn(panel(Node {
                position_type: PositionType::Absolute,
                right: px(16),
                bottom: px(16),
                padding: UiRect::axes(px(10), px(7)),
                display: Display::Grid,
                grid_template_columns: RepeatedGridTrack::auto(8),
                column_gap: px(8),
                row_gap: px(4),
                align_items: AlignItems::Center,
                ..default()
            }))
            .with_children(|help| {
                for (key, action) in HELP {
                    help.spawn(label(key, 10.0, ACCENT));
                    help.spawn(label(action, 10.0, DIM));
                }
            });
        });
    });
}

fn hp_color(frac: f32) -> Color {
    Color::hsl(130.0 * frac.clamp(0.0, 1.0), 0.75, 0.52)
}

fn match_line(ctx: &HudCtx, private_match: bool) -> String {
    match &ctx.phase {
        None => "WAITING FOR MATCH DATA".to_string(),
        Some(MatchPhase::Drafting) => "TRIBUTE GATE DRAFT".to_string(),
        Some(MatchPhase::Intermission { winner, restart_in }) => format!("{} WINS  ·  NEXT DRAFT IN {}s",
            winner.as_deref().unwrap_or("NO ONE"), restart_in.ceil() as u32),
        Some(MatchPhase::Lobby { countdown, .. }) => match countdown {
            Some(c) => format!("LOBBY  ·  STARTS IN {}", c.max(0.0).ceil() as u32),
            None => "LOBBY  ·  WAITING FOR SURVIVORS".to_string(),
        },
        Some(MatchPhase::InProgress) => {
            let zone = match ctx.zone {
                Some(z) if z.phase as usize >= ZONE_PHASES.len() => "FINAL ZONE".to_string(),
                Some(z) if z.shrinking => format!("ZONE {} CLOSING {}", z.phase + 1, mmss(z.timer)),
                Some(z) => format!("ZONE {} CLOSES IN {}", z.phase + 1, mmss(z.timer)),
                None => "ZONE DATA PENDING".to_string(),
            };
            format!("LIVE  ·  {} ALIVE  ·  {zone}", ctx.alive)
        }
        Some(MatchPhase::Ended { winner, restart_in }) => {
            let who = winner.as_deref().unwrap_or("NO ONE");
            if private_match {
                format!("ENDED  ·  {who} WINS  ·  RETURNING TO LOBBY")
            } else {
                format!("ENDED  ·  {who} WINS  ·  NEXT IN {}", restart_in.max(0.0).ceil() as u32)
            }
        }
    }
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn update(
    ctx: Res<HudCtx>,
    roster: Res<BroadcastRoster>,
    spectate: Res<SpectateTarget>,
    caster: Res<BroadcastCamera>,
    conn: Res<ConnStatus>,
    config: Res<ClientConfig>,
    mut order: Local<Vec<usize>>,
    mut visibility: Query<
        (&VisibilityPart, &mut Visibility, &mut Node, Option<&mut BackgroundColor>),
        (Without<Chip>, Without<FocusHpFill>),
    >,
    mut chips: Query<(&Chip, &mut BackgroundColor), (Without<VisibilityPart>, Without<FocusHpFill>)>,
    mut texts: Query<(&TextPart, &mut Text, &mut TextColor)>,
    mut hp_fill: Query<(&mut Node, &mut BackgroundColor), (With<FocusHpFill>, Without<Chip>, Without<VisibilityPart>)>,
    mut focus_panel: Query<&mut BorderColor, With<FocusPanel>>,
) {
    let active = config.broadcast && matches!(*conn, ConnStatus::Connected | ConnStatus::Offline);
    order.clear();
    order.extend(0..roster.players.len());
    // Watch-only seats (including this caster) are not match standings.
    order.retain(|&i| roster.players[i].state != PlayerState::Spectating);
    order.sort_by(|&a, &b| {
        let pa = &roster.players[a];
        let pb = &roster.players[b];
        broadcast_alive(pb.state)
            .cmp(&broadcast_alive(pa.state))
            .then(pb.kills.cmp(&pa.kills))
            .then((pa.client_id, pa.name.as_str()).cmp(&(pb.client_id, pb.name.as_str())))
    });
    let standing = |index: usize| order.get(index).and_then(|&p| roster.players.get(p));
    let focus = spectate.0.and_then(|entity| roster.players.iter().find(|p| p.entity == entity));
    let focus_entity = focus.map(|p| p.entity);
    let match_text = match_line(&ctx, config.private_match);

    for (part, mut vis, mut node, background) in &mut visibility {
        match *part {
            VisibilityPart::Root => set_visible(&mut vis, active),
            VisibilityPart::Standing(index) => {
                let entry = standing(index);
                let shown = active && entry.is_some();
                set_visible(&mut vis, shown);
                let display = if shown { Display::Flex } else { Display::None };
                if node.display != display {
                    node.display = display;
                }
                if let (Some(entry), Some(mut bg)) = (entry, background) {
                    let color = if Some(entry.entity) == focus_entity {
                        ACCENT.with_alpha(0.22)
                    } else if (index / STANDINGS_COLUMNS) % 2 == 0 {
                        WHITE.with_alpha(0.035)
                    } else {
                        Color::NONE
                    };
                    if bg.0 != color {
                        bg.0 = color;
                    }
                }
            }
        }
    }

    for (chip, mut bg) in &mut chips {
        let player = match *chip {
            Chip::Standing(index) => standing(index),
            Chip::Focus => focus,
        };
        let color = player.map_or(Color::NONE, |p| match p.state {
            PlayerState::Downed => RED.with_alpha(0.9),
            state => player_color(p.client_id).with_alpha(if broadcast_alive(state) { 1.0 } else { 0.35 }),
        });
        if bg.0 != color {
            bg.0 = color;
        }
    }

    for (part, mut text, mut color) in &mut texts {
        match *part {
            TextPart::Mode => {
                let (s, c) = match caster.mode {
                    BroadcastCameraMode::Follow => ("FOLLOW", DIM),
                    BroadcastCameraMode::Free => ("FREE FLY", ACCENT),
                    BroadcastCameraMode::Overview if ctx.zone.is_some() => ("ZONE OVERVIEW", ZONE),
                    BroadcastCameraMode::Overview => ("ZONE PENDING", DIM),
                };
                set_text(&mut text, s);
                set_color(&mut color, c);
            }
            TextPart::StandingRank(index) => {
                let entry = standing(index);
                set_text(&mut text, entry.map_or(String::new(), |_| format!("#{}", index + 1)));
                let c = if entry.is_some_and(|p| Some(p.entity) == focus_entity) { ACCENT } else { DIM };
                set_color(&mut color, c);
            }
            TextPart::StandingName(index) => {
                if let Some(p) = standing(index) {
                    let name = p.name.trim();
                    set_text(&mut text, if name.is_empty() { "Unnamed" } else { name });
                    let c = if Some(p.entity) == focus_entity {
                        ACCENT
                    } else if p.state == PlayerState::Downed {
                        RED
                    } else if broadcast_alive(p.state) {
                        WHITE
                    } else {
                        DIM.with_alpha(0.48)
                    };
                    set_color(&mut color, c);
                } else {
                    set_text(&mut text, "");
                }
            }
            TextPart::StandingMeta(index) => {
                if let Some(p) = standing(index) {
                    let meta = match p.state {
                        PlayerState::Alive | PlayerState::Dropping => format!("{}K", p.kills),
                        PlayerState::Downed => "DOWN".to_string(),
                        PlayerState::Dead => "OUT".to_string(),
                        PlayerState::Spectating => "SPEC".to_string(),
                        PlayerState::Lobby => "—".to_string(),
                    };
                    set_text(&mut text, meta);
                    let c = if Some(p.entity) == focus_entity {
                        ACCENT
                    } else if p.state == PlayerState::Downed {
                        RED
                    } else {
                        DIM
                    };
                    set_color(&mut color, c);
                } else {
                    set_text(&mut text, "");
                }
            }
            TextPart::FocusName => {
                if let Some(p) = focus {
                    let name = p.name.trim();
                    set_text(&mut text, if name.is_empty() { "Unnamed" } else { name });
                    set_color(&mut color, WHITE);
                } else {
                    set_text(&mut text, "NO TARGET");
                    set_color(&mut color, DIM);
                }
            }
            TextPart::FocusHp => {
                let hp = focus.map_or(0.0, |p| p.hp);
                let frac = (hp / MAX_HP).clamp(0.0, 1.0);
                let s = match focus.map(|p| p.state) {
                    Some(PlayerState::Alive | PlayerState::Dropping) => format!("{:.0} HP", hp.max(0.0).ceil()),
                    Some(PlayerState::Downed) => "DOWNED".to_string(),
                    Some(PlayerState::Dead) => "OUT".to_string(),
                    Some(_) => "—".to_string(),
                    None => String::new(),
                };
                set_text(&mut text, s);
                set_color(&mut color, if frac < 0.25 || focus.is_some_and(|p| p.state == PlayerState::Downed) { RED } else { WHITE });
            }
            TextPart::FocusStats => {
                let s = focus.map_or(String::new(), |p| {
                    let weapon = p.loadout.active_weapon().map_or("UNARMED", |w| w.name());
                    let ammo = if let Some(w) = p.loadout.active_weapon() {
                        let slot = p.loadout.active as usize & 1;
                        if w.limited() { format!("  ·  {} LEFT", p.loadout.mags[slot]) }
                        else { format!("  ·  {}/{}", p.loadout.mags[slot], p.loadout.reserve) }
                    } else {
                        String::new()
                    };
                    format!("{weapon}{ammo}  ·  {} KILL{}", p.kills, if p.kills == 1 { "" } else { "S" })
                });
                set_text(&mut text, s);
                set_color(&mut color, DIM);
            }
            TextPart::Match => {
                set_text(&mut text, &match_text);
                set_color(&mut color, DIM);
            }
        }
    }

    let hp_frac = focus.map_or(0.0, |p| (p.hp / MAX_HP).clamp(0.0, 1.0));
    for (mut node, mut bg) in &mut hp_fill {
        let width = percent(hp_frac * 100.0);
        if node.width != width {
            node.width = width;
        }
        let color = hp_color(hp_frac);
        if bg.0 != color {
            bg.0 = color;
        }
    }
    for mut border in &mut focus_panel {
        let color = focus.map_or(BorderColor::all(PANEL_EDGE), |p| BorderColor::all(player_color(p.client_id).with_alpha(0.55)));
        if *border != color {
            *border = color;
        }
    }
}
