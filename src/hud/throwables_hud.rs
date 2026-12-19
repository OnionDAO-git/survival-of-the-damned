//! Throwable stock pill (bottom-right) and Flashbang concussive white-out blind overlay.

use bevy::prelude::*;
use sotd_shared::protocol::PlayerState;
use sotd_shared::throwables::{GrenadeDetonated, GrenadeStock, ThrowableKind, aoe_falloff};

use super::{
    ACCENT, AMBER, DIM, HudCtx, HudSet, RED, WHITE, label, layer, panel, set_color, set_text, set_visible,
};
use crate::common::{ClientConfig, LocalPlayer};

/// Warm flame orange for Molotov selection, distinct from gold `AMBER` (Frag) and `RED` (empty).
const MOLOTOV_ORANGE: Color = Color::srgb(0.988, 0.510, 0.220);

/// Minimum concussive white-out fade duration (seconds) for an outer-rim Flashbang graze.
const MIN_FLASH_DURATION: f32 = 1.0;

/// Outer-rim floor of `sotd_shared::throwables::aoe_falloff` for interior hits (`dist < radius`),
/// used to spread interior hits smoothly across the full `1.0..=3.2s` fade duration range.
const FALLOFF_RIM_FLOOR: f32 = 0.15;

pub(super) fn build(app: &mut App) {
    app.init_resource::<FlashBlindState>()
        .add_systems(Startup, (spawn_throwables_pill, spawn_flash_overlay))
        .add_systems(Update, (update_throwables_pill, update_flash_overlay).in_set(HudSet::Update))
        .add_observer(on_grenade_detonated);
}

// ---------- Throwable stock & active selection pill ----------

#[derive(Component)]
struct ThrowablesRoot;

#[derive(Component)]
struct ThrowKeyText;

#[derive(Component, Clone, Copy)]
struct ThrowableSlotChip(ThrowableKind);

#[derive(Component, Clone, Copy)]
struct ThrowableSlotText(ThrowableKind);

fn short_label(kind: ThrowableKind) -> &'static str {
    match kind {
        ThrowableKind::Frag => "FRAG",
        ThrowableKind::Flashbang => "FLASH",
        ThrowableKind::Molotov => "MOLOTOV",
    }
}

fn kind_color(kind: ThrowableKind) -> Color {
    match kind {
        ThrowableKind::Frag => AMBER,
        ThrowableKind::Flashbang => ACCENT,
        ThrowableKind::Molotov => MOLOTOV_ORANGE,
    }
}

fn format_slot_text(kind: ThrowableKind, count: u8) -> String {
    format!("{} x{count}", short_label(kind))
}

fn spawn_throwables_pill(mut commands: Commands) {
    commands.spawn(layer("HUD throwables", 10)).with_children(|l| {
        l.spawn((
            ThrowablesRoot,
            panel(Node {
                position_type: PositionType::Absolute,
                right: px(24),
                bottom: px(192),
                padding: UiRect::axes(px(10), px(5)),
                column_gap: px(5),
                align_items: AlignItems::Center,
                ..default()
            }),
            Visibility::Hidden,
        ))
        .with_children(|pill| {
            pill.spawn((ThrowKeyText, label("[G]", 13.0, ACCENT)));
            for (idx, kind) in ThrowableKind::ALL.into_iter().enumerate() {
                if idx > 0 {
                    pill.spawn(label("·", 13.0, DIM));
                }
                pill.spawn((
                    ThrowableSlotChip(kind),
                    Node {
                        padding: UiRect::axes(px(5), px(1)),
                        border: UiRect::all(px(1)),
                        border_radius: BorderRadius::all(px(4)),
                        ..default()
                    },
                    BackgroundColor(Color::NONE),
                    BorderColor::all(Color::NONE),
                ))
                .with_children(|chip| {
                    chip.spawn((
                        ThrowableSlotText(kind),
                        label(format_slot_text(kind, 0), 13.0, DIM),
                    ));
                });
            }
            pill.spawn(label("·", 13.0, DIM));
            pill.spawn(label("[X]", 13.0, ACCENT));
            pill.spawn(label("CYCLE", 12.0, DIM));
        });
    });
}

#[allow(clippy::type_complexity)]
fn update_throwables_pill(
    ctx: Res<HudCtx>,
    stocks: Query<&GrenadeStock>,
    mut root: Query<(&mut Visibility, &mut BorderColor), With<ThrowablesRoot>>,
    mut key_text: Query<&mut TextColor, (With<ThrowKeyText>, Without<ThrowableSlotText>)>,
    mut chips: Query<(&ThrowableSlotChip, &mut BackgroundColor, &mut BorderColor), Without<ThrowablesRoot>>,
    mut slots: Query<(&ThrowableSlotText, &mut Text, &mut TextColor), Without<ThrowKeyText>>,
) {
    if !ctx.playing() {
        for (mut vis, _) in &mut root {
            set_visible(&mut vis, false);
        }
        return;
    }

    let stock = ctx.local.and_then(|e| stocks.get(e).ok()).copied().unwrap_or_default();
    let active_kind = stock.selected;
    let active_count = stock.count(active_kind);
    let active_accent = if active_count > 0 { kind_color(active_kind) } else { RED };
    let pill_border = BorderColor::all(active_accent.with_alpha(0.45));

    for (mut vis, mut border) in &mut root {
        set_visible(&mut vis, true);
        if *border != pill_border {
            *border = pill_border;
        }
    }

    for mut color in &mut key_text {
        set_color(&mut color, active_accent);
    }

    for (chip, mut bg, mut border) in &mut chips {
        let is_selected = chip.0 == active_kind;
        let count = stock.count(chip.0);
        let (target_bg, target_border) = if is_selected {
            let accent = if count > 0 { kind_color(chip.0) } else { RED };
            (accent.with_alpha(0.18), BorderColor::all(accent.with_alpha(0.75)))
        } else {
            (Color::NONE, BorderColor::all(Color::NONE))
        };
        if bg.0 != target_bg {
            bg.0 = target_bg;
        }
        if *border != target_border {
            *border = target_border;
        }
    }

    for (slot, mut text, mut color) in &mut slots {
        let is_selected = slot.0 == active_kind;
        let count = stock.count(slot.0);
        set_text(&mut text, format_slot_text(slot.0, count));
        let target_color = if is_selected {
            if count > 0 { WHITE } else { RED }
        } else if count > 0 {
            DIM
        } else {
            DIM.with_alpha(0.40)
        };
        set_color(&mut color, target_color);
    }
}

// ---------- Flashbang concussive white-out blind overlay ----------

#[derive(Component)]
struct FlashBlindOverlay;

#[derive(Resource, Default, Debug, Clone, Copy)]
struct FlashBlindState {
    /// Initial peak opacity `[0.0, 1.0]` for the active blind impulse.
    peak: f32,
    /// Total fade duration in seconds (`1.0..=3.2`).
    duration: f32,
    /// Remaining blind time in seconds.
    remaining: f32,
}

impl FlashBlindState {
    fn trigger(&mut self, dist: f32, radius: f32) {
        let Some((new_peak, new_duration)) = flash_impulse(dist, radius) else {
            return;
        };
        let current = self.current_alpha();
        if new_peak >= current || new_duration > self.remaining {
            self.peak = current.max(new_peak);
            self.duration = self.remaining.max(new_duration);
            self.remaining = self.duration;
        }
    }

    fn tick(&mut self, dt: f32) {
        if self.remaining > 0.0 {
            self.remaining = (self.remaining - dt.max(0.0)).max(0.0);
            if self.remaining <= 0.0 {
                self.peak = 0.0;
                self.duration = 0.0;
            }
        }
    }

    fn clear(&mut self) {
        *self = Self::default();
    }

    fn current_alpha(&self) -> f32 {
        if self.remaining <= 0.0 || self.duration <= 0.0 || self.peak <= 0.0 {
            return 0.0;
        }
        let progress = 1.0 - (self.remaining / self.duration).clamp(0.0, 1.0);
        // Brief concussive glare hold proportional to hit strength, then smoothstep fade-out.
        let hold = 0.22 * self.peak;
        let factor = if progress <= hold {
            1.0
        } else {
            let u = ((progress - hold) / (1.0 - hold).max(0.001)).clamp(0.0, 1.0);
            1.0 - u * u * (3.0 - 2.0 * u)
        };
        (self.peak * factor).clamp(0.0, 1.0)
    }
}

/// Computes `(peak_alpha, fade_duration_secs)` for a Flashbang detonation at `dist` within `radius`.
/// Returns `None` outside the blast radius (`aoe_falloff == 0.0`).
fn flash_impulse(dist: f32, radius: f32) -> Option<(f32, f32)> {
    let falloff = aoe_falloff(dist, radius);
    if falloff <= 0.0 {
        return None;
    }
    let max_duration = ThrowableKind::Flashbang.stats().flash_duration.max(MIN_FLASH_DURATION);
    let norm = ((falloff - FALLOFF_RIM_FLOOR) / (1.0 - FALLOFF_RIM_FLOOR)).clamp(0.0, 1.0);
    let duration = MIN_FLASH_DURATION + (max_duration - MIN_FLASH_DURATION) * norm;
    let peak = (0.28 + 0.72 * falloff).clamp(0.0, 1.0);
    Some((peak, duration))
}

fn spawn_flash_overlay(mut commands: Commands) {
    // Sits above gameplay HUD & crosshair (z=10..20) to genuinely blind vision,
    // but below modal match/lobby/death overlays (z=30+).
    commands.spawn(layer("HUD flashbang", 25)).with_children(|l| {
        l.spawn((
            FlashBlindOverlay,
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                ..default()
            },
            BackgroundColor(Color::NONE),
            Visibility::Hidden,
        ));
    });
}

fn on_grenade_detonated(
    ev: On<GrenadeDetonated>,
    ctx: Res<HudCtx>,
    config: Option<Res<ClientConfig>>,
    local_q: Query<(Option<&Transform>, Option<&PlayerState>), With<LocalPlayer>>,
    mut blind: ResMut<FlashBlindState>,
) {
    if ev.kind != ThrowableKind::Flashbang || config.is_some_and(|c| c.broadcast) {
        return;
    }
    let (pos, active_body) = if let Some((transform, state)) = local_q.iter().next() {
        let pos = transform.map_or(ctx.pos, |t| t.translation);
        let state = state.copied().unwrap_or(ctx.state);
        (pos, matches!(state, PlayerState::Alive | PlayerState::Downed | PlayerState::Dropping))
    } else {
        (
            ctx.pos,
            ctx.has_local && matches!(ctx.state, PlayerState::Alive | PlayerState::Downed | PlayerState::Dropping),
        )
    };
    if !active_body {
        return;
    }
    let dist = pos.distance(ev.pos);
    blind.trigger(dist, ev.radius);
}

fn update_flash_overlay(
    ctx: Res<HudCtx>,
    time: Res<Time>,
    mut blind: ResMut<FlashBlindState>,
    mut overlay: Query<(&mut BackgroundColor, &mut Visibility), With<FlashBlindOverlay>>,
) {
    if !ctx.has_local || matches!(ctx.state, PlayerState::Lobby | PlayerState::Dead | PlayerState::Spectating) {
        blind.clear();
    }

    let alpha = blind.current_alpha();
    blind.tick(time.delta_secs());

    let visible = alpha > 0.001;
    let color = if visible {
        // Pure blazing white at peak glare, softening to crisp ice-white as vision returns.
        Color::srgba(0.95 + 0.05 * alpha, 0.97 + 0.03 * alpha, 1.0, alpha)
    } else {
        Color::NONE
    };

    for (mut bg, mut vis) in &mut overlay {
        set_visible(&mut vis, visible);
        if bg.0 != color {
            bg.0 = color;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn test_app() -> App {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default())
            .init_resource::<HudCtx>()
            .configure_sets(Update, (HudSet::Gather, HudSet::Update).chain());
        build(&mut app);
        app
    }

    #[test]
    fn flash_impulse_scales_with_distance_and_bounds() {
        let r = ThrowableKind::Flashbang.stats().radius;

        let (direct_peak, direct_dur) = flash_impulse(0.0, r).expect("direct hit flashes");
        assert!((direct_peak - 1.0).abs() < 1e-5);
        assert!((direct_dur - 3.2).abs() < 1e-5);

        let (mid_peak, mid_dur) = flash_impulse(r * 0.5, r).expect("mid hit flashes");
        assert!(mid_peak > 0.4 && mid_peak < direct_peak);
        assert!(mid_dur > MIN_FLASH_DURATION && mid_dur < direct_dur);

        let (rim_peak, rim_dur) = flash_impulse(r * 0.999, r).expect("rim graze flashes");
        assert!(rim_peak > 0.25 && rim_peak < mid_peak);
        assert!((rim_dur - MIN_FLASH_DURATION).abs() < 0.02);

        assert!(flash_impulse(r, r).is_none());
        assert!(flash_impulse(r + 5.0, r).is_none());
        assert!(flash_impulse(1.0, 0.0).is_none());
    }

    #[test]
    fn flash_blind_state_fades_smoothly_and_handles_overlap() {
        let r = ThrowableKind::Flashbang.stats().radius;
        let mut blind = FlashBlindState::default();
        assert_eq!(blind.current_alpha(), 0.0);

        blind.trigger(0.0, r);
        assert!((blind.current_alpha() - 1.0).abs() < 1e-5);

        // Weaker graze immediately after a direct hit must not shorten or weaken the blind.
        blind.trigger(r * 0.9, r);
        assert!((blind.duration - 3.2).abs() < 1e-5);
        assert!((blind.peak - 1.0).abs() < 1e-5);

        // Monotonic smooth decay to zero over duration.
        let mut prev = blind.current_alpha();
        for _ in 0..32 {
            blind.tick(0.1);
            let cur = blind.current_alpha();
            assert!(cur <= prev + 1e-6);
            prev = cur;
        }
        assert_eq!(blind.current_alpha(), 0.0);

        // Stronger flash mid-fade refreshes peak and duration cleanly.
        blind.trigger(r * 0.8, r);
        let graze_peak = blind.peak;
        blind.tick(0.5);
        blind.trigger(0.0, r);
        assert!(blind.peak > graze_peak);
        assert!((blind.duration - 3.2).abs() < 1e-5);

        blind.clear();
        assert_eq!(blind.current_alpha(), 0.0);
    }

    #[test]
    fn slot_labels_match_hud_format() {
        let stock = GrenadeStock::default();
        assert_eq!(format_slot_text(ThrowableKind::Frag, stock.count(ThrowableKind::Frag)), "FRAG x3");
        assert_eq!(
            format_slot_text(ThrowableKind::Flashbang, stock.count(ThrowableKind::Flashbang)),
            "FLASH x2"
        );
        assert_eq!(
            format_slot_text(ThrowableKind::Molotov, stock.count(ThrowableKind::Molotov)),
            "MOLOTOV x2"
        );
    }

    #[test]
    fn pill_tracks_local_grenade_stock_and_visibility() {
        let mut app = test_app();
        app.update();

        let root_vis = *app.world_mut().query_filtered::<&Visibility, With<ThrowablesRoot>>().single(app.world()).unwrap();
        assert_eq!(root_vis, Visibility::Hidden);

        let local = app
            .world_mut()
            .spawn((
                LocalPlayer,
                GrenadeStock { frag: 2, flashbang: 1, molotov: 3, selected: ThrowableKind::Molotov },
            ))
            .id();
        {
            let mut ctx = app.world_mut().resource_mut::<HudCtx>();
            ctx.has_local = true;
            ctx.local = Some(local);
            ctx.state = PlayerState::Alive;
        }
        app.update();

        let root_vis = *app.world_mut().query_filtered::<&Visibility, With<ThrowablesRoot>>().single(app.world()).unwrap();
        assert_eq!(root_vis, Visibility::Inherited);

        let mut slot_q = app.world_mut().query::<(&ThrowableSlotText, &Text, &TextColor)>();
        let slots: Vec<(ThrowableKind, String, Color)> = slot_q
            .iter(app.world())
            .map(|(s, t, c)| (s.0, t.0.clone(), c.0))
            .collect();
        assert_eq!(slots.len(), 3);
        assert!(slots.contains(&(ThrowableKind::Frag, "FRAG x2".into(), DIM)));
        assert!(slots.contains(&(ThrowableKind::Flashbang, "FLASH x1".into(), DIM)));
        assert!(slots.contains(&(ThrowableKind::Molotov, "MOLOTOV x3".into(), WHITE)));

        let key_color = app.world_mut().query_filtered::<&TextColor, With<ThrowKeyText>>().single(app.world()).unwrap().0;
        assert_eq!(key_color, MOLOTOV_ORANGE);

        app.world_mut().resource_mut::<HudCtx>().state = PlayerState::Dead;
        app.update();
        let root_vis = *app.world_mut().query_filtered::<&Visibility, With<ThrowablesRoot>>().single(app.world()).unwrap();
        assert_eq!(root_vis, Visibility::Hidden);
    }

    #[test]
    fn flashbang_observer_blinds_local_player_and_fades_out() {
        let mut app = test_app();
        let pos = Vec3::new(10.0, 0.0, 0.0);
        let local = app
            .world_mut()
            .spawn((LocalPlayer, Transform::from_translation(pos), PlayerState::Alive))
            .id();
        {
            let mut ctx = app.world_mut().resource_mut::<HudCtx>();
            ctx.has_local = true;
            ctx.local = Some(local);
            ctx.state = PlayerState::Alive;
            ctx.pos = pos;
        }
        app.update();

        // Non-flashbang detonations never blind.
        app.world_mut().trigger(GrenadeDetonated {
            kind: ThrowableKind::Frag,
            pos,
            radius: 8.5,
            throw_dir: Vec2::X,
        });
        app.update();
        let vis = *app.world_mut().query_filtered::<&Visibility, With<FlashBlindOverlay>>().single(app.world()).unwrap();
        assert_eq!(vis, Visibility::Hidden);

        // Out-of-radius Flashbang detonation does not blind.
        app.world_mut().trigger(GrenadeDetonated {
            kind: ThrowableKind::Flashbang,
            pos: pos + Vec3::new(30.0, 0.0, 0.0),
            radius: 11.0,
            throw_dir: Vec2::X,
        });
        app.update();
        let vis = *app.world_mut().query_filtered::<&Visibility, With<FlashBlindOverlay>>().single(app.world()).unwrap();
        assert_eq!(vis, Visibility::Hidden);

        // Direct Flashbang hit blinds full white and smoothly fades back to hidden over 3.2s.
        app.world_mut().trigger(GrenadeDetonated {
            kind: ThrowableKind::Flashbang,
            pos,
            radius: 11.0,
            throw_dir: Vec2::X,
        });
        app.update();
        let (bg, vis) = app
            .world_mut()
            .query_filtered::<(&BackgroundColor, &Visibility), With<FlashBlindOverlay>>()
            .single(app.world())
            .unwrap();
        assert_eq!(*vis, Visibility::Inherited);
        assert!((bg.0.alpha() - 1.0).abs() < 1e-4);

        for _ in 0..8 {
            app.world_mut().resource_mut::<Time>().advance_by(Duration::from_secs_f32(0.5));
            app.update();
        }
        let (bg, vis) = app
            .world_mut()
            .query_filtered::<(&BackgroundColor, &Visibility), With<FlashBlindOverlay>>()
            .single(app.world())
            .unwrap();
        assert_eq!(*vis, Visibility::Hidden);
        assert_eq!(bg.0, Color::NONE);
    }
}
