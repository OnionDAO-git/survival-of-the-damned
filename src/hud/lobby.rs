//! Fixed roster slots inside the phase panel. Only lobby membership, window size
//! and page navigation affect the grid; countdown ticks don't invalidate it.

use bevy::{prelude::*, window::PrimaryWindow};
use sotd_shared::{
    consts::MAX_CLIENTS,
    protocol::{MatchPhase, Player, PlayerState},
};

use super::{ACCENT, AMBER, HudCtx, WHITE, label, set_color, set_text};
use crate::common::{ClientConfig, ConnStatus};

#[derive(Resource, Default)]
pub(super) struct Lobby {
    pub count: usize,
    pub compact: bool,
    pub controls: bool,
    size: Option<Vec2>,
    page: usize,
    members: Vec<(Entity, Player)>,
}

#[derive(Component)]
pub(super) enum Part {
    Root,
    Panel,
    Controls,
    Roster,
    Grid,
    Row(usize),
}

#[derive(Component)]
pub(super) enum Caption {
    Totals,
    Name(usize),
    Kind(usize),
}

const ROW: f32 = 24.0;

pub(super) fn spawn(parent: &mut ChildSpawnerCommands) {
    parent.spawn((
        Part::Roster,
        Node {
            display: Display::None,
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: px(6),
            ..default()
        },
    )).with_children(|roster| {
        roster.spawn((Caption::Totals, label("", 14.0, WHITE), TextLayout::justify(Justify::Center)));
        roster.spawn((
            Part::Grid,
            Node { display: Display::Grid, column_gap: px(8), row_gap: px(2), ..default() },
        )).with_children(|grid| {
            for i in 0..MAX_CLIENTS {
                grid.spawn((
                    Part::Row(i),
                    Node {
                        height: px(ROW - 2.0),
                        align_items: AlignItems::Center,
                        padding: UiRect::horizontal(px(6)),
                        column_gap: px(6),
                        ..default()
                    },
                    BackgroundColor::default(),
                )).with_children(|row| {
                    row.spawn((
                        Caption::Name(i),
                        label("", 13.0, WHITE),
                        TextLayout::no_wrap(),
                        Node { flex_grow: 1.0, min_width: px(0), overflow: Overflow::clip(), ..default() },
                    ));
                    row.spawn((
                        Caption::Kind(i),
                        label("", 12.0, ACCENT),
                        Node { flex_shrink: 0.0, ..default() },
                    ));
                });
            }
        });
    });
}

#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    ctx: Res<HudCtx>,
    config: Res<ClientConfig>,
    conn: Res<ConnStatus>,
    window: Single<&Window, With<PrimaryWindow>>,
    keys: Res<ButtonInput<KeyCode>>,
    players: Query<(Entity, &Player, &PlayerState)>,
    mut lobby: ResMut<Lobby>,
    mut nodes: Query<(&Part, &mut Node, Option<&mut BackgroundColor>)>,
    mut captions: Query<(&Caption, &mut Text, &mut TextColor)>,
) {
    let active = matches!(ctx.phase, Some(MatchPhase::Lobby { .. }))
        && matches!(*conn, ConnStatus::Connected | ConnStatus::Offline);
    if !active {
        if lobby.size.is_some() {
            *lobby = Lobby::default();
            for (part, mut node, _) in &mut nodes {
                match part {
                    Part::Root => {
                        node.top = percent(18);
                        node.left = Val::Auto;
                        node.width = percent(100);
                        node.height = Val::Auto;
                        node.justify_content = JustifyContent::Default;
                    }
                    Part::Panel => {
                        node.padding = UiRect::axes(px(36), px(20));
                        node.max_width = percent(90);
                    }
                    Part::Roster => node.display = Display::None,
                    Part::Controls => node.display = Display::Grid,
                    _ => {}
                }
            }
        }
        return;
    }

    // Compare by replicated id even before LocalPlayer / JoinLobby are processed.
    let mine = |p: &Player| p.client_id == config.client_id;
    let participants = players.iter().filter(|(_, p, state)| {
        **state == PlayerState::Lobby && !(config.spectate && mine(p))
    });
    let size = window.size();
    let next = keys.just_pressed(KeyCode::ArrowRight);
    let prev = keys.just_pressed(KeyCode::ArrowLeft);
    let changed = lobby.size != Some(size) || config.is_changed()
        || participants.clone().count() != lobby.count
        || lobby.members.iter().any(|(entity, old)| {
            !players.get(*entity).is_ok_and(|(_, p, state)| {
                *state == PlayerState::Lobby && p.client_id == old.client_id
                    && p.name == old.name && p.is_bot == old.is_bot
            })
        });
    if !changed && !next && !prev {
        return;
    }
    if changed {
        lobby.size = Some(size);
        lobby.members.clear();
        lobby.members.extend(participants.map(|(entity, p, _)| (entity, p.clone())));
        lobby.members.sort_unstable_by(|(_, a), (_, b)| {
            (!mine(a), a.is_bot, &a.name, a.client_id).cmp(&(!mine(b), b.is_bot, &b.name, b.client_id))
        });
        lobby.count = lobby.members.len();
    }

    // Stay right of the minimap (and the field guide tab), or below the
    // minimap on portrait phones. Reserve the bottom strip for CLICK TO PLAY.
    let portrait = size.x < 500.0 && size.y >= 500.0;
    let top = if portrait { 250.0 } else { 8.0 };
    let left = if size.x >= 500.0 { 228.0 } else { 60.0 };
    let available = size.y - top - if config.spectate { 8.0 } else { 68.0 };
    let max_width = if lobby.count <= 12 { 740.0 } else { 980.0 };
    let width = (size.x - left - 10.0).clamp(218.0, max_width);
    let x = ((size.x - width) * 0.5).max(left);
    lobby.compact = width < 650.0 || available < 410.0;
    let grid_width = width - 26.0;
    let columns = ((grid_width / 200.0) as usize).clamp(1, 4);
    // Include padding, title, optional detail, totals and a possible page hint.
    let header = if lobby.compact { 104.0 } else { 174.0 };
    let rows = ((available - header) / ROW).floor().max(1.0) as usize;
    let capacity = (rows * columns).min(MAX_CLIENTS);
    let pages = lobby.count.div_ceil(capacity).max(1);
    let page = (lobby.page.min(pages - 1) + pages + usize::from(next) - usize::from(prev)) % pages;
    if !changed && page == lobby.page {
        return;
    }
    lobby.page = page;
    let used = lobby.count.min(capacity).div_ceil(columns);
    lobby.controls = !config.spectate && width >= 500.0 && available >= header + used as f32 * ROW + 256.0;

    let bots = lobby.members.iter().filter(|(_, p)| p.is_bot).count();
    let mut totals = format!("HUMANS {}    |    BOTS {bots}", lobby.count - bots);
    if pages > 1 {
        totals.push_str(&format!("\nLeft / Right arrows   {}/{pages}", page + 1));
    }
    let member = |i: usize| lobby.members.get(page * capacity + i).filter(|_| i < capacity);
    for (part, mut node, background) in &mut nodes {
        match *part {
            Part::Root => {
                node.left = px(x);
                node.top = px(top);
                node.width = px(width);
                node.height = px(available);
                node.justify_content = JustifyContent::Center;
            }
            Part::Panel => {
                node.max_width = percent(100);
                node.padding = UiRect::axes(px(12), px(8));
            }
            Part::Controls => node.display = if lobby.controls { Display::Grid } else { Display::None },
            Part::Roster => node.display = Display::Flex,
            Part::Grid => {
                node.width = px(grid_width);
                node.grid_template_columns = RepeatedGridTrack::flex(columns as u16, 1.0);
            }
            Part::Row(i) => {
                let Some((_, p)) = member(i) else {
                    node.display = Display::None;
                    continue;
                };
                node.display = Display::Flex;
                if let Some(mut bg) = background {
                    bg.0 = if mine(p) { ACCENT.with_alpha(0.24) } else { WHITE.with_alpha(0.06) };
                }
            }
        }
    }
    for (caption, mut text, mut color) in &mut captions {
        match *caption {
            Caption::Totals => set_text(&mut text, &totals),
            Caption::Name(i) => {
                if let Some((_, p)) = member(i) {
                    let name = p.name.trim();
                    let name = if name.is_empty() { "Unnamed" } else { name };
                    if mine(p) {
                        set_text(&mut text, format!("YOU  {name}"));
                    } else {
                        set_text(&mut text, name);
                    }
                }
            }
            Caption::Kind(i) => {
                if let Some((_, p)) = member(i) {
                    set_text(&mut text, if p.is_bot { "BOT" } else { "HUMAN" });
                    set_color(&mut color, if p.is_bot { AMBER } else { ACCENT });
                }
            }
        }
    }
}
