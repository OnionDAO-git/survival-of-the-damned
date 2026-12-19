//! Large centered phase overlays: connection, lobby (+ controls), dropping, death, victory,
//! match end, mid-match spectating, and the "CLICK TO PLAY" hint.

use bevy::prelude::*;
use sotd_shared::protocol::{EsportsMatchResult, MatchPhase, MatchResult, PlayerState};

use super::lobby::{self, Lobby};
use super::{ACCENT, DIM, HudCtx, HudSet, RED, WHITE, ZONE, label, layer, panel, set_color, set_text, set_visible};
use crate::common::{ClientConfig, ConnStatus, LocalView};

pub(super) fn build(app: &mut App) {
    app.init_resource::<Outcome>()
        .init_resource::<Lobby>()
        .add_systems(Startup, spawn)
        .add_systems(Update, (track_outcome, lobby::update, update_overlay, update_click_hint).chain().in_set(HudSet::Update))
        .add_observer(on_match_result)
        .add_observer(on_esports_result);
}

/// This connection's result for the current game, not the cumulative series.
#[derive(Resource, Default, Debug)]
struct Outcome {
    result: Option<MatchResult>,
    // Addressed to this connection, not to the entity we happen to be spectating.
    squad_result: Option<EsportsMatchResult>,
    died: bool,
}

#[derive(Component)]
struct OverlayRoot;
#[derive(Component)]
struct OverlayPanel;
#[derive(Component)]
struct OverlayTitle;
#[derive(Component)]
struct OverlaySub;
#[derive(Component)]
struct OverlayDetail;
#[derive(Component)]
struct ControlsPanel;
#[derive(Component)]
struct ClickHint;

const CONTROLS: [(&str, &str); 12] = [
    ("WASD", "Move"),
    ("Shift", "Sprint"),
    ("Space", "Jump"),
    ("Mouse", "Look"),
    ("RMB", "Aim"),
    ("LMB", "Fire"),
    ("R", "Reload"),
    ("E", "Pick up"),
    ("1 / 2", "Switch weapon"),
    ("H", "Use medkit"),
    ("Q", "Swap shoulder"),
    ("Esc", "Release mouse"),
];

fn key_cap(parent: &mut ChildSpawnerCommands, key: &str) {
    parent
        .spawn((
            Node {
                min_width: px(64),
                padding: UiRect::axes(px(6), px(2)),
                justify_content: JustifyContent::Center,
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(4)),
                ..default()
            },
            BorderColor::all(ACCENT.with_alpha(0.7)),
            BackgroundColor(ACCENT.with_alpha(0.12)),
        ))
        .with_children(|k| {
            k.spawn(label(key, 14.0, ACCENT));
        });
}

fn spawn(mut commands: Commands) {
    commands.spawn(layer("HUD overlays", 30)).with_children(|l| {
        l.spawn((
            OverlayRoot,
            lobby::Part::Root,
            Node {
                position_type: PositionType::Absolute,
                top: percent(18),
                width: percent(100),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(14),
                ..default()
            },
            Visibility::Hidden,
        ))
        .with_children(|col| {
            col.spawn((
                OverlayPanel,
                lobby::Part::Panel,
                panel(Node {
                    padding: UiRect::axes(px(36), px(20)),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: px(8),
                    max_width: percent(90),
                    ..default()
                }),
            ))
            .with_children(|p| {
                p.spawn((OverlayTitle, label("", 44.0, WHITE), TextLayout::justify(Justify::Center)));
                p.spawn((OverlaySub, label("", 22.0, WHITE), TextLayout::justify(Justify::Center)));
                p.spawn((OverlayDetail, label("", 16.0, DIM), TextLayout::justify(Justify::Center)));
                lobby::spawn(p);
            });
            col.spawn((
                ControlsPanel,
                lobby::Part::Controls,
                panel(Node {
                    padding: UiRect::axes(px(22), px(14)),
                    display: Display::Grid,
                    grid_template_columns: RepeatedGridTrack::auto(4),
                    column_gap: px(12),
                    row_gap: px(8),
                    align_items: AlignItems::Center,
                    ..default()
                }),
                Visibility::Hidden,
            ))
            .with_children(|g| {
                for (key, action) in CONTROLS {
                    key_cap(g, key);
                    g.spawn((label(action, 14.0, WHITE), Node { margin: UiRect::right(px(16)), ..default() }));
                }
            });
        });
        l.spawn((
            ClickHint,
            Node {
                position_type: PositionType::Absolute,
                top: percent(50),
                width: percent(100),
                justify_content: JustifyContent::Center,
                margin: UiRect::top(px(-22)),
                ..default()
            },
            Visibility::Hidden,
        ))
        .with_children(|row| {
            row.spawn(panel(Node { padding: UiRect::axes(px(22), px(10)), ..default() }))
                .insert(BorderColor::all(ACCENT.with_alpha(0.8)))
                .with_children(|p| {
                    p.spawn((ClickHint, label("CLICK TO PLAY", 24.0, ACCENT)));
                });
        });
    });
}

fn on_match_result(ev: On<MatchResult>, mut outcome: ResMut<Outcome>) {
    outcome.result = Some(*ev);
    if ev.placement > 1 {
        outcome.died = true;
    }
}

fn on_esports_result(ev: On<EsportsMatchResult>, mut outcome: ResMut<Outcome>) {
    outcome.squad_result = Some(*ev);
}

fn track_outcome(ctx: Res<HudCtx>, mut outcome: ResMut<Outcome>) {
    if matches!(ctx.phase, Some(MatchPhase::Lobby { .. } | MatchPhase::Drafting)) {
        if outcome.result.is_some() || outcome.squad_result.is_some() || outcome.died {
            *outcome = Outcome::default();
        }
    } else if ctx.has_local && ctx.state == PlayerState::Dead && !outcome.died {
        outcome.died = true;
    }
}

struct View {
    title: String,
    title_color: Color,
    title_size: f32,
    sub: String,
    sub_color: Color,
    detail: String,
    controls: bool,
    /// Tint for the panel border (accent of the state).
    edge: Color,
}

impl View {
    fn new(title: impl Into<String>, color: Color) -> Self {
        Self {
            title: title.into(),
            title_color: color,
            title_size: 44.0,
            sub: String::new(),
            sub_color: WHITE,
            detail: String::new(),
            controls: false,
            edge: color.with_alpha(0.5),
        }
    }
    fn sub(mut self, s: impl Into<String>) -> Self {
        self.sub = s.into();
        self
    }
    fn detail(mut self, s: impl Into<String>) -> Self {
        self.detail = s.into();
        self
    }
    fn size(mut self, s: f32) -> Self {
        self.title_size = s;
        self
    }
}

fn kills_str(k: u16) -> String {
    format!("{k} KILL{}", if k == 1 { "" } else { "S" })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dead_players_keep_the_addressed_squad_result_until_the_next_draft() {
        let config = ClientConfig {
            server_url: String::new(), menu: false, private_match: true, room_claim: None, name: String::new(), client_id: 1,
            offline: false, spectate: false, broadcast: false,
        };
        let mut app = App::new();
        app.init_resource::<Outcome>()
            .insert_resource(HudCtx { phase: Some(MatchPhase::InProgress), esports: true, has_local: true, state: PlayerState::Dead, ..default() })
            .add_observer(on_match_result)
            .add_observer(on_esports_result)
            .add_systems(Update, track_outcome);
        app.update();
        let current = |app: &App| compute_view(app.world().resource(), app.world().resource(),
            &ConnStatus::Connected, &config, &Lobby::default(), 0.);
        let solo = MatchResult { placement: 47, kills: 2, total: 48 };
        app.world_mut().trigger(solo);
        app.update();
        assert_eq!(current(&app).unwrap().sub, "Awaiting squad placement");
        app.world_mut().resource_mut::<HudCtx>().esports = false;
        assert_eq!(current(&app).unwrap().sub, "#47 of 48  -  2 KILLS");
        app.world_mut().resource_mut::<HudCtx>().esports = true;
        app.world_mut().trigger(EsportsMatchResult { squad: 3, placement: 1, match_score: 16.5, elimination_credit: 0.5, objective_points: 1. });
        app.world_mut().trigger(solo);
        for phase in [MatchPhase::InProgress, MatchPhase::Intermission { winner: None, restart_in: 16. },
            MatchPhase::Ended { winner: None, restart_in: 5. }] {
            app.world_mut().insert_resource(HudCtx { phase: Some(phase), ..default() }); // no longer viewing our entity
            app.update();
            let v = current(&app).unwrap();
            assert_eq!(v.title, "SQUAD 04 PLACED #1");
            assert_eq!(v.sub, "Squad match score: 16.5");
            assert!(v.detail.contains("Your elimination credit: 0.50   ·   Your objective points: 1.0"));
        }
        app.world_mut().resource_mut::<HudCtx>().phase = Some(MatchPhase::Drafting);
        app.update();
        assert!(current(&app).is_none());
        assert!(app.world().resource::<Outcome>().squad_result.is_none());
    }
}

fn compute_view(ctx: &HudCtx, outcome: &Outcome, conn: &ConnStatus, config: &ClientConfig, lobby: &Lobby, t: f32) -> Option<View> {
    if config.menu {
        return None;
    }
    match conn {
        ConnStatus::Connecting => {
            let dots = ".".repeat(1 + (t * 2.0) as usize % 3);
            return Some(View::new(format!("CONNECTING TO {}{dots:<3}", config.server_label()), WHITE).size(26.0));
        }
        ConnStatus::Disconnected(reason) => {
            return Some(View::new(format!("DISCONNECTED: {reason}"), RED).size(26.0).detail("retrying..."));
        }
        ConnStatus::Connected | ConnStatus::Offline => {}
    }
    // Keep the server's settlement through death, target changes, intermission and
    // private worker teardown. Lobby/draft resets it before the next spawn.
    if let Some(r) = outcome.squad_result
        && !config.broadcast && !config.spectate
    {
        let mut detail = format!("Your elimination credit: {:.2}   ·   Your objective points: {:.1}", r.elimination_credit, r.objective_points);
        match &ctx.phase {
            Some(MatchPhase::Intermission { restart_in, .. }) =>
                detail.push_str(&format!("\nNext Tribute Gate draft in {}s", restart_in.max(0.).ceil() as u32)),
            Some(MatchPhase::Ended { .. }) if config.private_match => detail.push_str("\nReturning to lobby menu"),
            Some(MatchPhase::Ended { restart_in, .. }) =>
                detail.push_str(&format!("\nNext match in {}s", restart_in.max(0.).ceil() as u32)),
            _ => {}
        }
        let color = if r.placement == 1 { ACCENT } else { ZONE };
        return Some(View::new(format!("SQUAD {:02} PLACED #{}", r.squad + 1, r.placement), color)
            .sub(format!("Squad match score: {:.1}", r.match_score)).detail(detail));
    }
    let phase = ctx.phase.as_ref()?;
    // A solo MatchResult can arrive on individual death even in Crownfall. Never
    // present that placement as the squad's, regardless of event arrival order.
    let solo = outcome.result.as_ref().filter(|_| !ctx.esports);
    let won = solo.is_some_and(|r| r.placement == 1);
    let result_line = |r: &MatchResult| format!("#{} of {}  -  {}", r.placement, r.total, kills_str(r.kills));
    match phase {
        MatchPhase::Drafting => None,
        MatchPhase::Intermission { winner, restart_in } => Some(View::new("MATCH COMPLETE", super::AMBER)
            .sub(format!("{} WINS", winner.as_deref().unwrap_or("NO ONE")))
            .detail(format!("Next Tribute Gate draft in {}s", restart_in.ceil() as u32))),
        MatchPhase::Ended { winner, restart_in } => {
            let next = if config.private_match {
                "returning to lobby menu".to_string()
            } else {
                format!("next match in {}", restart_in.max(0.0).ceil() as u32)
            };
            if won {
                let k = outcome.result.map_or(ctx.kills, |r| r.kills);
                return Some(View::new("LAST OF THE DAMNED", ACCENT).size(60.0).sub(kills_str(k)).detail(next));
            }
            let who = winner.clone().unwrap_or_else(|| "NO ONE".into());
            let mut v = View::new(format!("{who} SURVIVED THE SHATTERING"), ZONE).size(34.0).detail(next);
            if let Some(r) = solo {
                v = v.sub(format!("you placed {}", result_line(r)));
            }
            Some(v)
        }
        MatchPhase::Lobby { countdown, min_players } => {
            let mut v = match countdown {
                Some(c) => {
                    let title = if lobby.compact { "STARTS IN" } else { "MATCH STARTS IN" };
                    View::new(format!("{title} {}", c.max(0.0).ceil() as u32), ACCENT)
                }
                None => {
                    let title = if lobby.compact { "WAITING" } else { "WAITING FOR SURVIVORS" };
                    View::new(format!("{title} ({}/{min_players})", lobby.count), WHITE).size(32.0)
                }
            };
            if lobby.compact {
                v.title_size = 20.0;
            } else {
                v = v.detail("Last one standing wins. Stay inside the zone.");
            }
            v.controls = lobby.controls && !config.broadcast;
            Some(v)
        }
        MatchPhase::InProgress => {
            if config.broadcast || config.spectate {
                // Watch-only viewers get an unobstructed view; the bottom line shows status.
                return None;
            }
            if won {
                let k = outcome.result.map_or(ctx.kills, |r| r.kills);
                return Some(View::new("LAST OF THE DAMNED", ACCENT).size(60.0).sub(kills_str(k)));
            }
            if ctx.has_local && ctx.state == PlayerState::Spectating && !outcome.died {
                let hint = if ctx.esports { "waiting for the next round · opponent views restricted" } else { "spectating until the next round" };
                let mut v = View::new("MATCH IN PROGRESS", WHITE).size(30.0).sub(hint);
                if let Some(n) = &ctx.spectating_name {
                    v = v.detail(format!("watching {n} - LMB to cycle"));
                }
                return Some(v);
            }
            if outcome.died {
                let mut v = View::new("YOU DIED", RED).size(56.0);
                v.sub = match solo {
                    Some(r) => result_line(r),
                    None if ctx.esports => "Awaiting squad placement".into(),
                    None => kills_str(ctx.kills),
                };
                if let Some(n) = &ctx.spectating_name {
                    v = v.detail(format!("spectating {n}  -  LMB to cycle"));
                }
                return Some(v);
            }
            if ctx.has_local && ctx.state == PlayerState::Dropping {
                return Some(View::new("DROPPING", ACCENT).size(30.0).sub("steer with WASD"));
            }
            None
        }
    }
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn update_overlay(
    ctx: Res<HudCtx>,
    outcome: Res<Outcome>,
    lobby: Res<Lobby>,
    conn: Res<ConnStatus>,
    config: Res<ClientConfig>,
    time: Res<Time>,
    mut root: Query<&mut Visibility, (With<OverlayRoot>, Without<ControlsPanel>)>,
    mut controls: Query<&mut Visibility, (With<ControlsPanel>, Without<OverlayRoot>)>,
    mut panel_q: Query<&mut BorderColor, With<OverlayPanel>>,
    mut title: Query<(&mut Text, &mut TextColor, &mut TextFont), (With<OverlayTitle>, Without<OverlaySub>, Without<OverlayDetail>)>,
    mut sub: Query<(&mut Text, &mut TextColor, &mut Node), (With<OverlaySub>, Without<OverlayTitle>, Without<OverlayDetail>)>,
    mut detail: Query<(&mut Text, &mut Node), (With<OverlayDetail>, Without<OverlayTitle>, Without<OverlaySub>)>,
) {
    let view = compute_view(&ctx, &outcome, &conn, &config, &lobby, time.elapsed_secs());
    for mut vis in &mut root {
        set_visible(&mut vis, view.is_some());
    }
    let Some(v) = view else { return };
    for mut vis in &mut controls {
        set_visible(&mut vis, v.controls);
    }
    for mut b in &mut panel_q {
        let c = BorderColor::all(v.edge);
        if *b != c {
            *b = c;
        }
    }
    for (mut t, mut c, mut f) in &mut title {
        set_text(&mut t, &v.title);
        set_color(&mut c, v.title_color);
        let size = FontSize::Px(v.title_size);
        if f.font_size != size {
            f.font_size = size;
        }
    }
    // Collapse empty lines so the panel hugs its content.
    let display = |s: &str| if s.is_empty() { Display::None } else { Display::Flex };
    for (mut t, mut c, mut n) in &mut sub {
        set_text(&mut t, &v.sub);
        set_color(&mut c, v.sub_color);
        let d = display(&v.sub);
        if n.display != d {
            n.display = d;
        }
    }
    for (mut t, mut n) in &mut detail {
        set_text(&mut t, &v.detail);
        let d = display(&v.detail);
        if n.display != d {
            n.display = d;
        }
    }
}

#[allow(clippy::type_complexity)]
fn update_click_hint(
    view: Res<LocalView>,
    demo_cursor: Option<Res<super::demo::DemoCursorLocked>>,
    conn: Res<ConnStatus>,
    config: Res<ClientConfig>,
    ctx: Res<HudCtx>,
    time: Res<Time>,
    overlay: Query<&Visibility, (With<OverlayRoot>, Without<ClickHint>)>,
    mut hint: Query<(&mut Visibility, &mut Node), (With<ClickHint>, Without<Text>)>,
    mut hint_text: Query<(&mut Text, &mut TextColor), (With<ClickHint>, With<Text>)>,
) {
    let locked = demo_cursor.map_or(view.cursor_locked, |d| d.0);
    let lobby = matches!(ctx.phase, Some(MatchPhase::Lobby { .. }));
    // Broadcast has its own caster key help; never show a click-to-lock prompt there.
    if config.broadcast {
        for (mut vis, _) in &mut hint {
            set_visible(&mut vis, false);
        }
        return;
    }
    // Watch-only: permanent small bottom line instead of the centered click-to-play prompt.
    if config.spectate {
        let show = !lobby && matches!(*conn, ConnStatus::Connected | ConnStatus::Offline);
        for (mut vis, mut node) in &mut hint {
            set_visible(&mut vis, show);
            let top = percent(94);
            if node.top != top {
                node.top = top;
            }
        }
        if show {
            let line = match &ctx.spectating_name {
                Some(n) => format!("WATCHING {n}  |  Click to cycle"),
                None => "SPECTATING  |  Click to cycle".to_string(),
            };
            for (mut t, mut c) in &mut hint_text {
                set_text(&mut t, &line);
                let size = FontSize::Px(14.0);
                let _ = size;
                c.0 = DIM;
            }
        }
        return;
    }
    let show = !config.menu && !locked && matches!(*conn, ConnStatus::Connected | ConnStatus::Offline);
    // Centered normally; pushed toward the bottom when a phase overlay occupies the center.
    let overlay_shown = overlay.iter().any(|v| *v != Visibility::Hidden);
    let (top, margin) = if lobby && show {
        (percent(100), px(-60))
    } else {
        (if overlay_shown { percent(82) } else { percent(50) }, px(-22))
    };
    for (mut vis, mut node) in &mut hint {
        set_visible(&mut vis, show);
        if node.top != top {
            node.top = top;
        }
        if node.margin.top != margin {
            node.margin.top = margin;
        }
    }
    if show {
        for (mut t, mut c) in &mut hint_text {
            set_text(&mut t, "CLICK TO PLAY");
            let a = 0.75 + 0.25 * (time.elapsed_secs() * 3.0).sin();
            c.0 = ACCENT.with_alpha(a);
        }
    }
}
