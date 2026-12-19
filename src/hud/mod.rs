//! In-game HUD built with bevy_ui.
//!
//! The UI tree is spawned once at startup; systems only mutate text, colors, sizes and
//! visibility (kill-feed rows are the only short-lived entities). Every frame `gather_ctx`
//! snapshots the replicated state the HUD cares about into [`HudCtx`], and the element
//! systems read from that.
//!
//! Dev tooling: `SOTD_HUD_DEMO=1 [SOTD_HUD_DEMO_STATE=lobby|waiting|match|dead|win|ended]`
//! spawns fake match state so every element can be inspected without a server (see `demo.rs`).

mod crosshair;
mod demo;
mod feed;
mod minimap;
mod overlays;
mod status;

use bevy::prelude::*;
use sotd_shared::consts::MAX_HP;
use sotd_shared::protocol::{Health, Kills, Loadout, MatchInfo, MatchPhase, Player, PlayerState, ZoneInfo};

use crate::common::{ClientConfig, LocalPlayer, SpectateTarget};

// ---------- Palette ----------

pub(crate) const ACCENT: Color = Color::srgb(0.220, 0.741, 0.973); // #38bdf8
pub(crate) const ZONE: Color = Color::srgb(0.753, 0.518, 0.988); // #c084fc
pub(crate) const WHITE: Color = Color::srgb(0.96, 0.97, 0.98);
pub(crate) const DIM: Color = Color::srgba(0.80, 0.84, 0.90, 0.70);
pub(crate) const AMBER: Color = Color::srgb(0.984, 0.749, 0.141); // #fbbf24
pub(crate) const RED: Color = Color::srgb(0.973, 0.443, 0.443); // #f87171
pub(crate) const PANEL: Color = Color::srgba(0.035, 0.050, 0.075, 0.72);
pub(crate) const PANEL_EDGE: Color = Color::srgba(1.0, 1.0, 1.0, 0.08);

/// Ordering inside `Update`: gather the snapshot, then update elements.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum HudSet {
    Gather,
    Update,
}

/// Per-frame snapshot of everything the HUD reads.
#[derive(Resource, Default, Clone, Debug)]
pub(crate) struct HudCtx {
    /// Our own replicated Player entity exists.
    pub has_local: bool,
    pub local: Option<Entity>,
    pub name: String,
    pub state: PlayerState,
    pub hp: f32,
    pub loadout: Loadout,
    pub kills: u16,
    pub pos: Vec3,
    pub yaw: f32,
    /// Position/heading shown on the minimap (spectate target if any, else own player).
    pub view_pos: Option<(Vec3, f32)>,
    pub spectating_name: Option<String>,
    pub phase: Option<MatchPhase>,
    pub alive: u8,
    pub total: u8,
    /// Connected players (replicated `Player` entities).
    pub player_count: usize,
    pub zone: Option<ZoneInfo>,
}

impl HudCtx {
    /// Actively controlling a living character (crosshair, weapons, prompt visible).
    pub fn playing(&self) -> bool {
        self.has_local && self.state == PlayerState::Alive
    }

    pub fn in_progress(&self) -> bool {
        matches!(self.phase, Some(MatchPhase::InProgress))
    }

    pub fn outside_zone(&self) -> bool {
        let Some(zone) = self.zone else { return false };
        self.has_local
            && matches!(self.state, PlayerState::Alive)
            && self.in_progress()
            && Vec2::new(self.pos.x, self.pos.z).distance(zone.center) > zone.radius
    }
}

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<HudCtx>()
            .configure_sets(Update, (HudSet::Gather, HudSet::Update).chain())
            .add_systems(Update, gather_ctx.in_set(HudSet::Gather));
        crosshair::build(app);
        status::build(app);
        feed::build(app);
        minimap::build(app);
        overlays::build(app);
        demo::build(app);
    }
}

/// A full-screen, click-through layer for one HUD element group. Each element module spawns its
/// own layer(s) so they don't depend on spawn ordering.
pub(crate) fn layer(name: &'static str, z: i32) -> impl Bundle {
    (
        Name::new(name),
        Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() },
        GlobalZIndex(z),
        Pickable::IGNORE,
    )
}

fn yaw_of(t: &Transform) -> f32 {
    t.rotation.to_euler(EulerRot::YXZ).0
}

#[allow(clippy::type_complexity)]
fn gather_ctx(
    mut ctx: ResMut<HudCtx>,
    config: Res<ClientConfig>,
    spectate: Res<SpectateTarget>,
    local: Query<
        (Entity, &Player, Option<&Health>, Option<&PlayerState>, Option<&Loadout>, Option<&Kills>, Option<&Transform>),
        With<LocalPlayer>,
    >,
    players: Query<(&Player, Option<&Transform>)>,
    match_info: Query<&MatchInfo>,
    zone: Query<&ZoneInfo>,
) {
    let mut c = HudCtx::default();
    if let Some((entity, player, health, state, loadout, kills, transform)) = local.iter().next() {
        c.has_local = true;
        c.local = Some(entity);
        c.name = player.name.clone();
        c.state = state.copied().unwrap_or_default();
        c.hp = health.map_or(MAX_HP, |h| h.0);
        c.loadout = loadout.copied().unwrap_or_default();
        c.kills = kills.map_or(0, |k| k.0);
        if let Some(t) = transform {
            c.pos = t.translation;
            c.yaw = yaw_of(t);
            c.view_pos = Some((c.pos, c.yaw));
        }
    } else {
        c.name = config.name.clone();
    }
    if let Some(target) = spectate.0.filter(|e| Some(*e) != c.local)
        && let Ok((player, transform)) = players.get(target)
    {
        c.spectating_name = Some(player.name.clone());
        if let Some(t) = transform {
            c.view_pos = Some((t.translation, yaw_of(t)));
        }
    }
    if let Some(info) = match_info.iter().next() {
        c.phase = Some(info.phase.clone());
        c.alive = info.alive;
        c.total = info.total;
    }
    c.zone = zone.iter().next().copied();
    c.player_count = players.iter().count();
    *ctx = c;
}

// ---------- Small UI helpers shared by the element modules ----------

pub(crate) fn font(size: f32) -> TextFont {
    TextFont { font_size: FontSize::Px(size), ..default() }
}

/// White-ish text with a soft drop shadow for legibility over bright scenes.
pub(crate) fn label(s: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (
        Text::new(s),
        font(size),
        TextColor(color),
        TextShadow { offset: Vec2::new(1.0, 1.5), color: Color::srgba(0.0, 0.0, 0.0, 0.75) },
    )
}

/// Dark translucent rounded panel.
pub(crate) fn panel(node: Node) -> impl Bundle {
    (
        Node { border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(6)), ..node },
        BackgroundColor(PANEL),
        BorderColor::all(PANEL_EDGE),
    )
}

/// Sets text only when it differs, so change detection (and re-layout) only fires on change.
pub(crate) fn set_text(text: &mut Mut<Text>, s: impl AsRef<str>) {
    let s = s.as_ref();
    if text.as_str() != s {
        text.0 = s.to_string();
    }
}

pub(crate) fn set_color(color: &mut Mut<TextColor>, c: Color) {
    if color.0 != c {
        color.0 = c;
    }
}

pub(crate) fn set_visible(vis: &mut Mut<Visibility>, visible: bool) {
    let v = if visible { Visibility::Inherited } else { Visibility::Hidden };
    if **vis != v {
        **vis = v;
    }
}

/// `m:ss` from seconds (rounded up, so "0:01" shows until the timer actually hits zero).
pub(crate) fn mmss(secs: f32) -> String {
    let s = secs.max(0.0).ceil() as u32;
    format!("{}:{:02}", s / 60, s % 60)
}
