//! In-game HUD built with bevy_ui.
//!
//! The UI tree is spawned once at startup; systems only mutate text, colors, sizes and
//! visibility (kill-feed rows are the only short-lived entities). Every frame `gather_ctx`
//! snapshots the replicated state the HUD cares about into [`HudCtx`], and the element
//! systems read from that.
//!
//! Dev tooling: `SOTD_HUD_DEMO=1 [SOTD_HUD_DEMO_STATE=lobby|waiting|match|dead|win|ended]`
//! spawns fake match state so every element can be inspected without a server (see `demo.rs`).

mod broadcast;
mod crosshair;
mod demo;
mod draft;
mod series;
mod esports;
mod feed;
mod lobby;
mod minimap;
mod pressure;
mod power;
mod utility;
mod overlays;
mod status;
mod throwables_hud;

use bevy::prelude::*;
use sotd_shared::consts::{MAX_HP, PICKUP_RANGE};
use sotd_shared::protocol::{Downed, EsportsInfo, Health, Kills, Loadout, MatchInfo, MatchPhase, NetTransform, Player, PlayerChannel, PlayerChannelKind, PlayerState, Squad, ZoneInfo};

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
    pub downed_hp: Option<f32>,
    pub channel: Option<(bool, f32, f32)>,
    pub can_revive: bool,
    pub squad: Option<u8>,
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
    pub zone: Option<ZoneInfo>,
    /// Crownfall entities exist, so competitive weapon tuning/shield rules apply.
    pub esports: bool,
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

/// One replicated player in the broadcast roster snapshot. Gathered once per frame so the
/// standings, focus card and minimap don't each run their own roster query.
#[derive(Clone, Debug)]
pub(crate) struct BroadcastPlayer {
    pub entity: Entity,
    pub client_id: u64,
    pub name: String,
    pub state: PlayerState,
    pub hp: f32,
    pub loadout: Loadout,
    pub kills: u16,
    pub pos: Option<Vec3>,
    seen: u64,
}

/// Broadcast-only roster in stable client_id/name order.
#[derive(Resource, Default, Clone, Debug)]
pub(crate) struct BroadcastRoster {
    pub players: Vec<BroadcastPlayer>,
    frame: u64,
}

pub(crate) fn broadcast_alive(state: PlayerState) -> bool {
    matches!(state, PlayerState::Alive | PlayerState::Dropping | PlayerState::Downed)
}

/// Deterministic, high-contrast player color used for broadcast chips and minimap dots.
pub(crate) fn player_color(client_id: u64) -> Color {
    // SplitMix64 finalizer: nearby client ids still land on distant hues.
    let mut x = client_id.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^= x >> 31;
    Color::hsl((x % 360) as f32, 0.72, 0.58)
}

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<HudCtx>()
            .configure_sets(Update, (HudSet::Gather, HudSet::Update).chain())
            .add_systems(Update, gather_ctx.in_set(HudSet::Gather));
        crosshair::build(app);
        status::build(app);
        esports::build(app);
        draft::build(app);
        series::build(app);
        feed::build(app);
        minimap::build(app);
        pressure::build(app);
        power::build(app);
        utility::build(app);
        throwables_hud::build(app);
        overlays::build(app);
        if app.world().get_resource::<ClientConfig>().is_some_and(|config| config.broadcast) {
            app.init_resource::<BroadcastRoster>().add_systems(
                Update,
                (gather_broadcast, sync_broadcast_ctx).chain().in_set(HudSet::Gather).after(gather_ctx),
            );
            broadcast::build(app);
        }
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
        (
            Entity,
            &Player,
            Option<&Health>,
            Option<&PlayerState>,
            Option<&Downed>,
            Option<&PlayerChannel>,
            Option<&Squad>,
            Option<&Loadout>,
            Option<&Kills>,
            Option<&Transform>,
        ),
        With<LocalPlayer>,
    >,
    players: Query<(&Player, Option<&Transform>, Option<&Squad>, Option<&PlayerState>, Option<&Downed>)>,
    match_info: Query<&MatchInfo>,
    zone: Query<&ZoneInfo>,
    esports: Query<&EsportsInfo>,
) {
    let mut c = HudCtx::default();
    let mut local_client_id = None;
    if let Some((entity, player, health, state, downed, channel, squad, loadout, kills, transform)) = local.iter().next() {
        c.has_local = true;
        c.local = Some(entity);
        local_client_id = Some(player.client_id);
        c.name = player.name.clone();
        c.state = state.copied().unwrap_or_default();
        c.hp = health.map_or(MAX_HP, |h| h.0);
        c.downed_hp = downed.map(|d| d.hp);
        c.channel = channel.map(|channel| (matches!(&channel.kind, PlayerChannelKind::Revive), channel.progress, channel.total));
        c.squad = squad.map(|s| s.0);
        c.loadout = loadout.copied().unwrap_or_default();
        c.kills = kills.map_or(0, |k| k.0);
        if let Some(t) = transform {
            c.pos = t.translation;
            c.yaw = yaw_of(t);
            if !config.broadcast {
                c.view_pos = Some((c.pos, c.yaw));
            }
        }
    } else {
        c.name = config.name.clone();
    }
    let target = if config.broadcast { spectate.0 } else { spectate.0.filter(|e| Some(*e) != c.local) };
    if let Some(target) = target
        && let Ok((player, transform, _, _, _)) = players.get(target)
    {
        c.spectating_name = Some(player.name.clone());
        if let Some(t) = transform {
            c.view_pos = Some((t.translation, yaw_of(t)));
        }
    }
    if c.state == PlayerState::Alive && c.channel.is_none() {
        c.can_revive = players.iter().any(|(player, transform, squad, state, downed)| {
            Some(player.client_id) != local_client_id
                && squad.is_some_and(|squad| Some(squad.0) == c.squad)
                && state.is_some_and(|state| *state == PlayerState::Downed)
                && downed.is_some()
                && transform.is_some_and(|t| t.translation.distance(c.pos) <= PICKUP_RANGE + 0.5)
        });
    }
    if let Some(info) = match_info.iter().next() {
        c.phase = Some(info.phase.clone());
        // A culled enemy despawns locally without dying. Never derive this from the player query.
        c.alive = info.alive;
        c.total = info.total;
    }
    c.zone = zone.iter().next().copied();
    c.esports = esports.iter().next().is_some();
    *ctx = c;
}

#[allow(clippy::type_complexity)]
fn gather_broadcast(
    mut roster: ResMut<BroadcastRoster>,
    players: Query<(
        Entity,
        &Player,
        Option<&PlayerState>,
        Option<&Health>,
        Option<&Loadout>,
        Option<&Kills>,
        Option<&Transform>,
        Option<&NetTransform>,
    )>,
) {
    roster.frame = roster.frame.wrapping_add(1).max(1);
    let frame = roster.frame;
    for (entity, player, state, health, loadout, kills, transform, net) in &players {
        let state = state.copied().unwrap_or_default();
        let hp = health.map_or(MAX_HP, |h| h.0);
        let loadout = loadout.copied().unwrap_or_default();
        let kills = kills.map_or(0, |k| k.0);
        let pos = transform.map(|t| t.translation).or_else(|| net.map(|n| n.pos));
        let index = match roster.players.iter().position(|p| p.entity == entity) {
            Some(index) => index,
            None => {
                roster.players.push(BroadcastPlayer {
                    entity,
                    client_id: player.client_id,
                    name: String::new(),
                    state,
                    hp,
                    loadout,
                    kills,
                    pos,
                    seen: frame,
                });
                roster.players.len() - 1
            }
        };
        let entry = &mut roster.players[index];
        entry.client_id = player.client_id;
        if entry.name != player.name {
            entry.name.clone_from(&player.name);
        }
        entry.state = state;
        entry.hp = hp;
        entry.loadout = loadout;
        entry.kills = kills;
        entry.pos = pos;
        entry.seen = frame;
    }
    roster.players.retain(|p| p.seen == frame);
    roster.players.sort_by(|a, b| (a.client_id, a.name.as_str()).cmp(&(b.client_id, b.name.as_str())));
}

/// In broadcast the local replicated entity is a watch-only seat even in the offline sandbox
/// (where the sandbox spawns it Alive). Force player-only HUD elements off and make the shared
/// top-bar kill counter describe the focused player rather than the caster seat.
fn sync_broadcast_ctx(mut ctx: ResMut<HudCtx>, roster: Res<BroadcastRoster>, spectate: Res<SpectateTarget>) {
    ctx.state = PlayerState::Spectating;
    if let Some(target) = spectate.0.and_then(|entity| roster.players.iter().find(|p| p.entity == entity)) {
        ctx.kills = target.kills;
    }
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
