//! Large centered phase overlays: connection, lobby (+ controls), dropping, death, victory,
//! match end, mid-match spectating, and the "CLICK TO PLAY" hint.

use std::borrow::Cow;
use std::fmt::Write as _;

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

const CONTROLS: [(&str, &str); 14] = [
    ("WASD", "Move"),
    ("Shift", "Sprint"),
    ("Space", "Jump"),
    ("C / Ctrl", "Slide"),
    ("Mouse", "Look"),
    ("RMB", "Aim"),
    ("LMB", "Fire"),
    ("R", "Reload"),
    ("E", "Pick up / inspect"),
    ("F", "Inspect weapon"),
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
    title: Cow<'static, str>,
    title_color: Color,
    title_size: f32,
    sub: Cow<'static, str>,
    sub_color: Color,
    detail: Cow<'static, str>,
    controls: bool,
    /// Tint for the panel border (accent of the state).
    edge: Color,
}

impl View {
    fn new(title: impl Into<Cow<'static, str>>, color: Color) -> Self {
        Self {
            title: title.into(),
            title_color: color,
            title_size: 44.0,
            sub: Cow::Borrowed(""),
            sub_color: WHITE,
            detail: Cow::Borrowed(""),
            controls: false,
            edge: color.with_alpha(0.5),
        }
    }
    fn sub(mut self, s: impl Into<Cow<'static, str>>) -> Self {
        self.sub = s.into();
        self
    }
    fn detail(mut self, s: impl Into<Cow<'static, str>>) -> Self {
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

    fn overlay_test_app(config: ClientConfig) -> App {
        let mut app = App::new();
        app.insert_resource(config)
            .insert_resource(ConnStatus::Connected)
            .insert_resource(Time::<()>::default())
            .insert_resource(LocalView {
                yaw: 0.0,
                pitch: 0.0,
                aiming: false,
                cursor_locked: true,
                shoulder: 1.0,
                first_person: false,
            })
            .init_resource::<HudCtx>()
            .init_resource::<Outcome>()
            .init_resource::<Lobby>()
            .add_systems(Startup, spawn)
            .add_systems(Update, (track_outcome, update_overlay, update_click_hint).chain());
        app
    }

    fn assert_unchanged<T: Component>(world: &World, entity: Entity, before: bevy::ecs::change_detection::Tick) {
        let ticks = world.entity(entity).get_change_ticks::<T>().expect("component missing");
        assert!(
            !ticks.is_changed(before, world.read_change_tick()),
            "component {} unexpectedly marked changed",
            std::any::type_name::<T>(),
        );
    }

    fn assert_changed<T: Component>(world: &World, entity: Entity, before: bevy::ecs::change_detection::Tick) {
        let ticks = world.entity(entity).get_change_ticks::<T>().expect("component missing");
        assert!(
            ticks.is_changed(before, world.read_change_tick()),
            "component {} expected to be marked changed",
            std::any::type_name::<T>(),
        );
    }

    #[test]
    fn overlay_cache_and_hidden_click_hint_avoid_steady_state_mutations() {
        let config = ClientConfig {
            server_url: String::new(),
            menu: false,
            private_match: false,
            room_claim: None,
            name: String::new(),
            client_id: 1,
            offline: false,
            spectate: false,
            broadcast: false,
        };
        let mut app = overlay_test_app(config);
        app.world_mut().insert_resource(HudCtx {
            phase: Some(MatchPhase::Lobby { countdown: Some(4.8), min_players: 2 }),
            ..default()
        });
        app.update();

        let root_e = app.world_mut().query_filtered::<Entity, With<OverlayRoot>>().single(app.world()).unwrap();
        let panel_e = app.world_mut().query_filtered::<Entity, With<OverlayPanel>>().single(app.world()).unwrap();
        let title_e = app.world_mut().query_filtered::<Entity, With<OverlayTitle>>().single(app.world()).unwrap();
        let sub_e = app.world_mut().query_filtered::<Entity, With<OverlaySub>>().single(app.world()).unwrap();
        let detail_e = app.world_mut().query_filtered::<Entity, With<OverlayDetail>>().single(app.world()).unwrap();
        let hint_e = app.world_mut().query_filtered::<Entity, (With<ClickHint>, Without<Text>)>().single(app.world()).unwrap();

        assert_eq!(app.world().entity(title_e).get::<Text>().unwrap().as_str(), "MATCH STARTS IN 5");

        // Sub-second countdown tick (4.8 -> 4.2, both ceil to 5): zero mutations anywhere!
        let before = app.world().read_change_tick();
        app.world_mut().resource_mut::<HudCtx>().phase = Some(MatchPhase::Lobby { countdown: Some(4.2), min_players: 2 });
        app.update();

        assert_unchanged::<Visibility>(app.world(), root_e, before);
        assert_unchanged::<BorderColor>(app.world(), panel_e, before);
        assert_unchanged::<Text>(app.world(), title_e, before);
        assert_unchanged::<TextColor>(app.world(), title_e, before);
        assert_unchanged::<TextFont>(app.world(), title_e, before);
        assert_unchanged::<Text>(app.world(), sub_e, before);
        assert_unchanged::<Node>(app.world(), sub_e, before);
        assert_unchanged::<Text>(app.world(), detail_e, before);
        assert_unchanged::<Node>(app.world(), detail_e, before);
        assert_unchanged::<Visibility>(app.world(), hint_e, before);
        assert_unchanged::<Node>(app.world(), hint_e, before);

        // Next integer second (4.2 -> 3.9, ceils to 4): only title text updates!
        let before_tick = app.world().read_change_tick();
        app.world_mut().resource_mut::<HudCtx>().phase = Some(MatchPhase::Lobby { countdown: Some(3.9), min_players: 2 });
        app.update();
        assert_eq!(app.world().entity(title_e).get::<Text>().unwrap().as_str(), "MATCH STARTS IN 4");
        assert_changed::<Text>(app.world(), title_e, before_tick);
        assert_unchanged::<Visibility>(app.world(), root_e, before_tick);
        assert_unchanged::<BorderColor>(app.world(), panel_e, before_tick);
        assert_unchanged::<Node>(app.world(), sub_e, before_tick);
        assert_unchanged::<Node>(app.world(), detail_e, before_tick);

        // Transition to active gameplay (overlay hides while cursor is locked): hidden ClickHint Node must NOT mutate!
        let before_hide = app.world().read_change_tick();
        app.world_mut().insert_resource(HudCtx {
            phase: Some(MatchPhase::InProgress),
            has_local: true,
            state: PlayerState::Alive,
            ..default()
        });
        app.update();
        assert_eq!(*app.world().entity(root_e).get::<Visibility>().unwrap(), Visibility::Hidden);
        assert_unchanged::<Node>(app.world(), hint_e, before_hide);
        assert_unchanged::<Visibility>(app.world(), hint_e, before_hide);
    }

    #[test]
    fn spectate_click_hint_does_not_mutate_unchanged_text_or_color() {
        let config = ClientConfig {
            server_url: String::new(),
            menu: false,
            private_match: false,
            room_claim: None,
            name: String::new(),
            client_id: 1,
            offline: false,
            spectate: true,
            broadcast: false,
        };
        let mut app = overlay_test_app(config);
        app.world_mut().insert_resource(HudCtx {
            phase: Some(MatchPhase::InProgress),
            spectating_name: Some("Nova".into()),
            ..default()
        });
        app.update();

        let hint_e = app.world_mut().query_filtered::<Entity, (With<ClickHint>, Without<Text>)>().single(app.world()).unwrap();
        let text_e = app.world_mut().query_filtered::<Entity, (With<ClickHint>, With<Text>)>().single(app.world()).unwrap();
        assert_eq!(app.world().entity(text_e).get::<Text>().unwrap().as_str(), "WATCHING Nova  |  Click to cycle");

        // Steady frame: no Text, TextColor, Node, or Visibility mutations!
        let before = app.world().read_change_tick();
        app.update();
        assert_unchanged::<Node>(app.world(), hint_e, before);
        assert_unchanged::<Visibility>(app.world(), hint_e, before);
        assert_unchanged::<Text>(app.world(), text_e, before);
        assert_unchanged::<TextColor>(app.world(), text_e, before);

        // Changing spectating target updates text immediately without touching TextColor.
        let before_switch = app.world().read_change_tick();
        app.world_mut().resource_mut::<HudCtx>().spectating_name = Some("Vex".into());
        app.update();
        assert_eq!(app.world().entity(text_e).get::<Text>().unwrap().as_str(), "WATCHING Vex  |  Click to cycle");
        assert_changed::<Text>(app.world(), text_e, before_switch);
        assert_unchanged::<TextColor>(app.world(), text_e, before_switch);
    }
}

/// Sub-1/255 alpha epsilon to skip imperceptible `TextColor` change-detection churn.
const ALPHA_EPS: f32 = 0.003;

fn color_changed(current: Color, target: Color) -> bool {
    let cur = current.to_srgba();
    let tgt = target.to_srgba();
    cur.red != tgt.red || cur.green != tgt.green || cur.blue != tgt.blue || (cur.alpha - tgt.alpha).abs() > ALPHA_EPS
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SquadFooter {
    None,
    Intermission(u32),
    PrivateEnded,
    Ended(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SoloKey {
    placement: u8,
    total: u8,
    kills: u16,
}

/// Zero-allocation snapshot of every input that can affect the centered phase overlay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OverlayKeyRef<'a> {
    Hidden,
    Connecting { dots: u8, server_label: &'a str },
    Disconnected { reason: &'a str },
    SquadResult {
        squad: u8,
        placement: u8,
        match_score_bits: u32,
        elim_bits: u32,
        obj_bits: u32,
        footer: SquadFooter,
    },
    Intermission { winner: Option<&'a str>, secs: u32 },
    EndedWon { kills: u16, next_secs: Option<u32> },
    EndedOther { winner: Option<&'a str>, solo: Option<SoloKey>, next_secs: Option<u32> },
    LobbyCountdown { secs: u32, compact: bool, controls: bool },
    LobbyWaiting { count: usize, min_players: u8, compact: bool, controls: bool },
    InProgressWon { kills: u16 },
    InProgressSpectating { esports: bool, spectating_name: Option<&'a str> },
    InProgressDied { solo: Option<SoloKey>, esports: bool, kills: u16, spectating_name: Option<&'a str> },
    InProgressDropping,
}

#[derive(Debug)]
enum OverlayKeyOwned {
    Hidden,
    Connecting { dots: u8, server_label: String },
    Disconnected { reason: String },
    SquadResult {
        squad: u8,
        placement: u8,
        match_score_bits: u32,
        elim_bits: u32,
        obj_bits: u32,
        footer: SquadFooter,
    },
    Intermission { winner: Option<String>, secs: u32 },
    EndedWon { kills: u16, next_secs: Option<u32> },
    EndedOther { winner: Option<String>, solo: Option<SoloKey>, next_secs: Option<u32> },
    LobbyCountdown { secs: u32, compact: bool, controls: bool },
    LobbyWaiting { count: usize, min_players: u8, compact: bool, controls: bool },
    InProgressWon { kills: u16 },
    InProgressSpectating { esports: bool, spectating_name: Option<String> },
    InProgressDied { solo: Option<SoloKey>, esports: bool, kills: u16, spectating_name: Option<String> },
    InProgressDropping,
}

impl OverlayKeyOwned {
    fn as_ref(&self) -> OverlayKeyRef<'_> {
        match self {
            Self::Hidden => OverlayKeyRef::Hidden,
            Self::Connecting { dots, server_label } => OverlayKeyRef::Connecting { dots: *dots, server_label },
            Self::Disconnected { reason } => OverlayKeyRef::Disconnected { reason },
            Self::SquadResult { squad, placement, match_score_bits, elim_bits, obj_bits, footer } => {
                OverlayKeyRef::SquadResult {
                    squad: *squad,
                    placement: *placement,
                    match_score_bits: *match_score_bits,
                    elim_bits: *elim_bits,
                    obj_bits: *obj_bits,
                    footer: *footer,
                }
            }
            Self::Intermission { winner, secs } => OverlayKeyRef::Intermission { winner: winner.as_deref(), secs: *secs },
            Self::EndedWon { kills, next_secs } => OverlayKeyRef::EndedWon { kills: *kills, next_secs: *next_secs },
            Self::EndedOther { winner, solo, next_secs } => {
                OverlayKeyRef::EndedOther { winner: winner.as_deref(), solo: *solo, next_secs: *next_secs }
            }
            Self::LobbyCountdown { secs, compact, controls } => {
                OverlayKeyRef::LobbyCountdown { secs: *secs, compact: *compact, controls: *controls }
            }
            Self::LobbyWaiting { count, min_players, compact, controls } => {
                OverlayKeyRef::LobbyWaiting { count: *count, min_players: *min_players, compact: *compact, controls: *controls }
            }
            Self::InProgressWon { kills } => OverlayKeyRef::InProgressWon { kills: *kills },
            Self::InProgressSpectating { esports, spectating_name } => {
                OverlayKeyRef::InProgressSpectating { esports: *esports, spectating_name: spectating_name.as_deref() }
            }
            Self::InProgressDied { solo, esports, kills, spectating_name } => OverlayKeyRef::InProgressDied {
                solo: *solo,
                esports: *esports,
                kills: *kills,
                spectating_name: spectating_name.as_deref(),
            },
            Self::InProgressDropping => OverlayKeyRef::InProgressDropping,
        }
    }

    fn from_ref(key: OverlayKeyRef<'_>) -> Self {
        match key {
            OverlayKeyRef::Hidden => Self::Hidden,
            OverlayKeyRef::Connecting { dots, server_label } => {
                Self::Connecting { dots, server_label: server_label.to_string() }
            }
            OverlayKeyRef::Disconnected { reason } => Self::Disconnected { reason: reason.to_string() },
            OverlayKeyRef::SquadResult { squad, placement, match_score_bits, elim_bits, obj_bits, footer } => {
                Self::SquadResult { squad, placement, match_score_bits, elim_bits, obj_bits, footer }
            }
            OverlayKeyRef::Intermission { winner, secs } => {
                Self::Intermission { winner: winner.map(str::to_string), secs }
            }
            OverlayKeyRef::EndedWon { kills, next_secs } => Self::EndedWon { kills, next_secs },
            OverlayKeyRef::EndedOther { winner, solo, next_secs } => {
                Self::EndedOther { winner: winner.map(str::to_string), solo, next_secs }
            }
            OverlayKeyRef::LobbyCountdown { secs, compact, controls } => Self::LobbyCountdown { secs, compact, controls },
            OverlayKeyRef::LobbyWaiting { count, min_players, compact, controls } => {
                Self::LobbyWaiting { count, min_players, compact, controls }
            }
            OverlayKeyRef::InProgressWon { kills } => Self::InProgressWon { kills },
            OverlayKeyRef::InProgressSpectating { esports, spectating_name } => {
                Self::InProgressSpectating { esports, spectating_name: spectating_name.map(str::to_string) }
            }
            OverlayKeyRef::InProgressDied { solo, esports, kills, spectating_name } => {
                Self::InProgressDied { solo, esports, kills, spectating_name: spectating_name.map(str::to_string) }
            }
            OverlayKeyRef::InProgressDropping => Self::InProgressDropping,
        }
    }
}

#[derive(Default)]
struct OverlayCache {
    key: Option<OverlayKeyOwned>,
}

impl OverlayCache {
    fn matches(&self, key: &OverlayKeyRef<'_>) -> bool {
        self.key.as_ref().is_some_and(|cached| cached.as_ref() == *key)
    }

    fn store(&mut self, key: OverlayKeyRef<'_>) {
        // Fast path for ticking counters that keep the same owned String buffer.
        match (&mut self.key, key) {
            (
                Some(OverlayKeyOwned::Connecting { dots: d, server_label: s }),
                OverlayKeyRef::Connecting { dots, server_label },
            ) if s.as_str() == server_label => {
                *d = dots;
            }
            (
                Some(OverlayKeyOwned::Intermission { winner: w, secs: s }),
                OverlayKeyRef::Intermission { winner, secs },
            ) if w.as_deref() == winner => {
                *s = secs;
            }
            (
                Some(OverlayKeyOwned::EndedOther { winner: w, solo: so, next_secs: ns }),
                OverlayKeyRef::EndedOther { winner, solo, next_secs },
            ) if w.as_deref() == winner => {
                *so = solo;
                *ns = next_secs;
            }
            _ => self.key = Some(OverlayKeyOwned::from_ref(key)),
        }
    }
}

fn overlay_key<'a>(
    ctx: &'a HudCtx,
    outcome: &Outcome,
    conn: &'a ConnStatus,
    config: &'a ClientConfig,
    lobby: &Lobby,
    t: f32,
) -> OverlayKeyRef<'a> {
    if config.menu {
        return OverlayKeyRef::Hidden;
    }
    match conn {
        ConnStatus::Connecting => {
            return OverlayKeyRef::Connecting { dots: ((t * 2.0) as usize % 3) as u8, server_label: config.server_label() };
        }
        ConnStatus::Disconnected(reason) => {
            return OverlayKeyRef::Disconnected { reason };
        }
        ConnStatus::Connected | ConnStatus::Offline => {}
    }
    // Keep the server's settlement through death, target changes, intermission and
    // private worker teardown. Lobby/draft resets it before the next spawn.
    if let Some(r) = outcome.squad_result
        && !config.broadcast && !config.spectate
    {
        let footer = match &ctx.phase {
            Some(MatchPhase::Intermission { restart_in, .. }) => SquadFooter::Intermission(restart_in.max(0.0).ceil() as u32),
            Some(MatchPhase::Ended { .. }) if config.private_match => SquadFooter::PrivateEnded,
            Some(MatchPhase::Ended { restart_in, .. }) => SquadFooter::Ended(restart_in.max(0.0).ceil() as u32),
            _ => SquadFooter::None,
        };
        return OverlayKeyRef::SquadResult {
            squad: r.squad,
            placement: r.placement,
            match_score_bits: r.match_score.to_bits(),
            elim_bits: r.elimination_credit.to_bits(),
            obj_bits: r.objective_points.to_bits(),
            footer,
        };
    }
    let Some(phase) = ctx.phase.as_ref() else {
        return OverlayKeyRef::Hidden;
    };
    // A solo MatchResult can arrive on individual death even in Crownfall. Never
    // present that placement as the squad's, regardless of event arrival order.
    let solo = outcome.result.as_ref().filter(|_| !ctx.esports).map(|r| SoloKey {
        placement: r.placement,
        total: r.total,
        kills: r.kills,
    });
    let won = solo.is_some_and(|r| r.placement == 1);
    match phase {
        MatchPhase::Drafting => OverlayKeyRef::Hidden,
        MatchPhase::Intermission { winner, restart_in } => {
            OverlayKeyRef::Intermission { winner: winner.as_deref(), secs: restart_in.max(0.0).ceil() as u32 }
        }
        MatchPhase::Ended { winner, restart_in } => {
            let next_secs = (!config.private_match).then(|| restart_in.max(0.0).ceil() as u32);
            if won {
                let kills = outcome.result.map_or(ctx.kills, |r| r.kills);
                OverlayKeyRef::EndedWon { kills, next_secs }
            } else {
                OverlayKeyRef::EndedOther { winner: winner.as_deref(), solo, next_secs }
            }
        }
        MatchPhase::Lobby { countdown, min_players } => {
            let controls = lobby.controls && !config.broadcast;
            match countdown {
                Some(c) => OverlayKeyRef::LobbyCountdown { secs: c.max(0.0).ceil() as u32, compact: lobby.compact, controls },
                None => OverlayKeyRef::LobbyWaiting { count: lobby.count, min_players: *min_players, compact: lobby.compact, controls },
            }
        }
        MatchPhase::InProgress => {
            if config.broadcast || config.spectate {
                // Watch-only viewers get an unobstructed view; the bottom line shows status.
                return OverlayKeyRef::Hidden;
            }
            if won {
                let kills = outcome.result.map_or(ctx.kills, |r| r.kills);
                return OverlayKeyRef::InProgressWon { kills };
            }
            if ctx.has_local && ctx.state == PlayerState::Spectating && !outcome.died {
                return OverlayKeyRef::InProgressSpectating {
                    esports: ctx.esports,
                    spectating_name: ctx.spectating_name.as_deref(),
                };
            }
            if outcome.died {
                let kills = if solo.is_none() && !ctx.esports { ctx.kills } else { 0 };
                return OverlayKeyRef::InProgressDied {
                    solo,
                    esports: ctx.esports,
                    kills,
                    spectating_name: ctx.spectating_name.as_deref(),
                };
            }
            if ctx.has_local && ctx.state == PlayerState::Dropping {
                return OverlayKeyRef::InProgressDropping;
            }
            OverlayKeyRef::Hidden
        }
    }
}

fn view_from_key(key: OverlayKeyRef<'_>) -> Option<View> {
    match key {
        OverlayKeyRef::Hidden => None,
        OverlayKeyRef::Connecting { dots, server_label } => {
            let dots = match dots {
                0 => ".  ",
                1 => ".. ",
                _ => "...",
            };
            Some(View::new(format!("CONNECTING TO {server_label}{dots}"), WHITE).size(26.0))
        }
        OverlayKeyRef::Disconnected { reason } => {
            Some(View::new(format!("DISCONNECTED: {reason}"), RED).size(26.0).detail("retrying..."))
        }
        OverlayKeyRef::SquadResult { squad, placement, match_score_bits, elim_bits, obj_bits, footer } => {
            let mut detail = String::with_capacity(96);
            let _ = write!(
                detail,
                "Your elimination credit: {:.2}   ·   Your objective points: {:.1}",
                f32::from_bits(elim_bits),
                f32::from_bits(obj_bits),
            );
            match footer {
                SquadFooter::Intermission(secs) => {
                    let _ = write!(detail, "\nNext Tribute Gate draft in {secs}s");
                }
                SquadFooter::PrivateEnded => detail.push_str("\nReturning to lobby menu"),
                SquadFooter::Ended(secs) => {
                    let _ = write!(detail, "\nNext match in {secs}s");
                }
                SquadFooter::None => {}
            }
            let color = if placement == 1 { ACCENT } else { ZONE };
            Some(
                View::new(format!("SQUAD {:02} PLACED #{placement}", squad + 1), color)
                    .sub(format!("Squad match score: {:.1}", f32::from_bits(match_score_bits)))
                    .detail(detail),
            )
        }
        OverlayKeyRef::Intermission { winner, secs } => Some(
            View::new("MATCH COMPLETE", super::AMBER)
                .sub(format!("{} WINS", winner.unwrap_or("NO ONE")))
                .detail(format!("Next Tribute Gate draft in {secs}s")),
        ),
        OverlayKeyRef::EndedWon { kills, next_secs } => {
            let next: Cow<'static, str> = match next_secs {
                None => Cow::Borrowed("returning to lobby menu"),
                Some(s) => Cow::Owned(format!("next match in {s}")),
            };
            Some(View::new("LAST OF THE DAMNED", ACCENT).size(60.0).sub(kills_str(kills)).detail(next))
        }
        OverlayKeyRef::EndedOther { winner, solo, next_secs } => {
            let next: Cow<'static, str> = match next_secs {
                None => Cow::Borrowed("returning to lobby menu"),
                Some(s) => Cow::Owned(format!("next match in {s}")),
            };
            let who = winner.unwrap_or("NO ONE");
            let mut v = View::new(format!("{who} SURVIVED THE SHATTERING"), ZONE).size(34.0).detail(next);
            if let Some(r) = solo {
                v = v.sub(format!(
                    "you placed #{} of {}  -  {} KILL{}",
                    r.placement,
                    r.total,
                    r.kills,
                    if r.kills == 1 { "" } else { "S" },
                ));
            }
            Some(v)
        }
        OverlayKeyRef::LobbyCountdown { secs, compact, controls } => {
            let title = if compact { "STARTS IN" } else { "MATCH STARTS IN" };
            let mut v = View::new(format!("{title} {secs}"), ACCENT);
            if compact {
                v.title_size = 20.0;
            } else {
                v = v.detail("Last one standing wins. Stay inside the zone.");
            }
            v.controls = controls;
            Some(v)
        }
        OverlayKeyRef::LobbyWaiting { count, min_players, compact, controls } => {
            let title = if compact { "WAITING" } else { "WAITING FOR SURVIVORS" };
            let mut v = View::new(format!("{title} ({count}/{min_players})"), WHITE).size(32.0);
            if compact {
                v.title_size = 20.0;
            } else {
                v = v.detail("Last one standing wins. Stay inside the zone.");
            }
            v.controls = controls;
            Some(v)
        }
        OverlayKeyRef::InProgressWon { kills } => {
            Some(View::new("LAST OF THE DAMNED", ACCENT).size(60.0).sub(kills_str(kills)))
        }
        OverlayKeyRef::InProgressSpectating { esports, spectating_name } => {
            let hint = if esports {
                "waiting for the next round · opponent views restricted"
            } else {
                "spectating until the next round"
            };
            let mut v = View::new("MATCH IN PROGRESS", WHITE).size(30.0).sub(hint);
            if let Some(n) = spectating_name {
                v = v.detail(format!("watching {n} - LMB to cycle"));
            }
            Some(v)
        }
        OverlayKeyRef::InProgressDied { solo, esports, kills, spectating_name } => {
            let mut v = View::new("YOU DIED", RED).size(56.0);
            v.sub = match solo {
                Some(r) => Cow::Owned(format!(
                    "#{} of {}  -  {} KILL{}",
                    r.placement,
                    r.total,
                    r.kills,
                    if r.kills == 1 { "" } else { "S" },
                )),
                None if esports => Cow::Borrowed("Awaiting squad placement"),
                None => Cow::Owned(kills_str(kills)),
            };
            if let Some(n) = spectating_name {
                v = v.detail(format!("spectating {n}  -  LMB to cycle"));
            }
            Some(v)
        }
        OverlayKeyRef::InProgressDropping => {
            Some(View::new("DROPPING", ACCENT).size(30.0).sub("steer with WASD"))
        }
    }
}

#[cfg(test)]
fn compute_view(ctx: &HudCtx, outcome: &Outcome, conn: &ConnStatus, config: &ClientConfig, lobby: &Lobby, t: f32) -> Option<View> {
    view_from_key(overlay_key(ctx, outcome, conn, config, lobby, t))
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn update_overlay(
    ctx: Res<HudCtx>,
    outcome: Res<Outcome>,
    lobby: Res<Lobby>,
    conn: Res<ConnStatus>,
    config: Res<ClientConfig>,
    time: Res<Time>,
    mut cache: Local<OverlayCache>,
    mut root: Query<&mut Visibility, (With<OverlayRoot>, Without<ControlsPanel>)>,
    mut controls: Query<&mut Visibility, (With<ControlsPanel>, Without<OverlayRoot>)>,
    mut panel_q: Query<&mut BorderColor, With<OverlayPanel>>,
    mut title: Query<(&mut Text, &mut TextColor, &mut TextFont), (With<OverlayTitle>, Without<OverlaySub>, Without<OverlayDetail>)>,
    mut sub: Query<(&mut Text, &mut TextColor, &mut Node), (With<OverlaySub>, Without<OverlayTitle>, Without<OverlayDetail>)>,
    mut detail: Query<(&mut Text, &mut Node), (With<OverlayDetail>, Without<OverlayTitle>, Without<OverlaySub>)>,
) {
    let key = overlay_key(&ctx, &outcome, &conn, &config, &lobby, time.elapsed_secs());
    if cache.matches(&key) {
        return;
    }
    if root.is_empty() {
        return;
    }
    cache.store(key);
    let view = view_from_key(key);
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
        set_text(&mut t, v.title.as_ref());
        set_color(&mut c, v.title_color);
        let size = FontSize::Px(v.title_size);
        if f.font_size != size {
            f.font_size = size;
        }
    }
    // Collapse empty lines so the panel hugs its content.
    let display = |s: &str| if s.is_empty() { Display::None } else { Display::Flex };
    for (mut t, mut c, mut n) in &mut sub {
        set_text(&mut t, v.sub.as_ref());
        set_color(&mut c, v.sub_color);
        let d = display(&v.sub);
        if n.display != d {
            n.display = d;
        }
    }
    for (mut t, mut n) in &mut detail {
        set_text(&mut t, v.detail.as_ref());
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
        if !show {
            for (mut vis, _) in &mut hint {
                set_visible(&mut vis, false);
            }
            return;
        }
        let top = percent(94);
        for (mut vis, mut node) in &mut hint {
            set_visible(&mut vis, true);
            if node.top != top {
                node.top = top;
            }
        }
        let spectating = ctx.spectating_name.as_deref();
        for (mut t, mut c) in &mut hint_text {
            let unchanged = match spectating {
                Some(n) => t
                    .as_str()
                    .strip_prefix("WATCHING ")
                    .and_then(|s| s.strip_suffix("  |  Click to cycle"))
                    == Some(n),
                None => t.as_str() == "SPECTATING  |  Click to cycle",
            };
            if !unchanged {
                t.0 = match spectating {
                    Some(n) => format!("WATCHING {n}  |  Click to cycle"),
                    None => "SPECTATING  |  Click to cycle".to_string(),
                };
            }
            set_color(&mut c, DIM);
        }
        return;
    }
    let show = !config.menu && !locked && matches!(*conn, ConnStatus::Connected | ConnStatus::Offline);
    if !show {
        for (mut vis, _) in &mut hint {
            set_visible(&mut vis, false);
        }
        return;
    }
    // Centered normally; pushed toward the bottom when a phase overlay occupies the center.
    let overlay_shown = overlay.iter().any(|v| *v != Visibility::Hidden);
    let (top, margin) = if lobby {
        (percent(100), px(-60))
    } else {
        (if overlay_shown { percent(82) } else { percent(50) }, px(-22))
    };
    for (mut vis, mut node) in &mut hint {
        set_visible(&mut vis, true);
        if node.top != top || node.margin.top != margin {
            if node.top != top {
                node.top = top;
            }
            if node.margin.top != margin {
                node.margin.top = margin;
            }
        }
    }
    let a = 0.75 + 0.25 * (time.elapsed_secs() * 3.0).sin();
    let pulse = ACCENT.with_alpha(a);
    for (mut t, mut c) in &mut hint_text {
        set_text(&mut t, "CLICK TO PLAY");
        if color_changed(c.0, pulse) {
            c.0 = pulse;
        }
    }
}
