//! Health, vignettes, weapon cards, top-center match status and the pickup prompt.

use bevy::prelude::*;
use sotd_shared::consts::MAX_HP;
use sotd_shared::protocol::{LootKind, MatchPhase, PlayerState};
use sotd_shared::esports::ESPORTS_ZONE_PHASES;
use sotd_shared::zone::{ZONE_PHASES, storm_pulse_hp};

use super::{
    ACCENT, AMBER, DIM, HudCtx, HudSet, PANEL, PANEL_EDGE, RED, WHITE, ZONE, label, layer, mmss, panel, set_color,
    set_text, set_visible,
};
use crate::common::NearbyLoot;

const BAR_W: f32 = 260.0;
const CARD_W: f32 = 336.0;

pub(super) fn build(app: &mut App) {
    app.add_systems(Startup, (spawn_vignettes, spawn_health, spawn_weapons, spawn_top, spawn_prompt, spawn_downed_hud))
        .add_systems(Update, (update_vignettes, update_health, update_weapons, update_top, update_prompt, update_downed_hud).in_set(HudSet::Update));
}

// ---------- Vignettes ----------

#[derive(Component)]
struct DamageVignette;

#[derive(Component)]
struct ZoneVignette;

#[derive(Component)]
struct ZoneWarning;

#[derive(Component)]
struct ZoneWarningText;

/// Transparent center fading to `color` at the screen edges.
fn vignette(color: Color, alpha: f32) -> BackgroundGradient {
    RadialGradient::new(
        UiPosition::CENTER,
        RadialGradientShape::FarthestCorner,
        vec![
            ColorStop::new(color.with_alpha(0.0), percent(45)),
            ColorStop::new(color.with_alpha(alpha * 0.35), percent(75)),
            ColorStop::new(color.with_alpha(alpha), percent(100)),
        ],
    )
    .into()
}

fn full_screen() -> Node {
    Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() }
}

fn spawn_vignettes(mut commands: Commands) {
    commands.spawn(layer("HUD vignettes", 1)).with_children(|l| {
        l.spawn((ZoneVignette, full_screen(), vignette(ZONE, 0.0), Visibility::Hidden));
        l.spawn((DamageVignette, full_screen(), vignette(RED, 0.0), Visibility::Hidden));
        l.spawn((
            ZoneWarning,
            Node {
                position_type: PositionType::Absolute,
                top: percent(65),
                width: percent(100),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                ..default()
            },
            Visibility::Hidden,
        ))
        .with_children(|w| {
            w.spawn(panel(Node { padding: UiRect::axes(px(18), px(8)), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, ..default() }))
                .insert(BorderColor::all(ZONE.with_alpha(0.6)))
                .with_children(|p| {
                    p.spawn(label("OUTSIDE THE ZONE", 26.0, ZONE));
                    p.spawn((ZoneWarningText, label("", 14.0, DIM)));
                });
        });
    });
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn update_vignettes(
    ctx: Res<HudCtx>,
    time: Res<Time>,
    mut last_hp: Local<Option<(Entity, f32)>>,
    mut damage: Local<f32>,
    mut dmg_q: Query<(&mut BackgroundGradient, &mut Visibility), (With<DamageVignette>, Without<ZoneVignette>)>,
    mut zone_q: Query<(&mut BackgroundGradient, &mut Visibility), (With<ZoneVignette>, Without<DamageVignette>)>,
    mut warn_root: Query<&mut Visibility, (With<ZoneWarning>, Without<DamageVignette>, Without<ZoneVignette>)>,
    mut warn_text: Query<&mut Text, With<ZoneWarningText>>,
) {
    // Damage pulse: detect HP drops on the same local entity.
    if let Some(entity) = ctx.local {
        if let Some((prev_e, prev_hp)) = *last_hp
            && prev_e == entity
            && ctx.hp < prev_hp - 0.5
        {
            let dmg = prev_hp - ctx.hp;
            *damage = (*damage + 0.35 + dmg / 45.0).min(1.0);
        }
        *last_hp = Some((entity, ctx.hp));
    } else {
        *last_hp = None;
    }
    *damage = (*damage - time.delta_secs() * 1.6).max(0.0);
    let low_hp = ctx.playing() && ctx.hp < MAX_HP * 0.25;
    let t = time.elapsed_secs();
    let low_pulse = if low_hp { 0.22 + 0.08 * (t * 4.0).sin() } else { 0.0 };
    let dmg_alpha = (*damage * 0.75).max(low_pulse);
    for (mut grad, mut vis) in &mut dmg_q {
        set_visible(&mut vis, dmg_alpha > 0.001);
        if dmg_alpha > 0.001 {
            *grad = vignette(RED, dmg_alpha);
        }
    }

    let outside = ctx.outside_zone();
    for (mut grad, mut vis) in &mut zone_q {
        set_visible(&mut vis, outside);
        if outside {
            *grad = vignette(ZONE, 0.42 + 0.08 * (t * 2.5).sin());
        }
    }
    for mut vis in &mut warn_root {
        set_visible(&mut vis, outside);
    }
    if outside && let Some(zone) = ctx.zone {
        let dist = Vec2::new(ctx.pos.x, ctx.pos.z).distance(zone.center) - zone.radius;
        for mut text in &mut warn_text {
            set_text(&mut text, format!("{:.0} m to safety  -  {:.0} dmg/s", dist.max(0.0), zone.dps));
        }
    }
}

// ---------- Health ----------

#[derive(Component)]
struct HealthRoot;
#[derive(Component)]
struct HealthFill;
#[derive(Component)]
struct HealthText;

fn hp_color(frac: f32) -> Color {
    // Hue 0 (red) -> 130 (green).
    Color::hsl(130.0 * frac.clamp(0.0, 1.0), 0.75, 0.52)
}

fn spawn_health(mut commands: Commands) {
    commands.spawn(layer("HUD health", 10)).with_children(|l| {
        l.spawn((
            HealthRoot,
            panel(Node {
                position_type: PositionType::Absolute,
                left: px(24),
                bottom: px(24),
                padding: UiRect::axes(px(14), px(10)),
                flex_direction: FlexDirection::Column,
                row_gap: px(6),
                ..default()
            }),
            Visibility::Hidden,
        ))
        .with_children(|p| {
            p.spawn(Node { align_items: AlignItems::Baseline, column_gap: px(8), ..default() }).with_children(|row| {
                row.spawn((HealthText, label("100", 30.0, WHITE)));
                row.spawn(label("HP", 14.0, DIM));
            });
            p.spawn((
                Node { width: px(BAR_W), height: px(10), border_radius: BorderRadius::all(px(3)), overflow: Overflow::clip(), ..default() },
                BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.10)),
            ))
            .with_children(|bar| {
                bar.spawn((HealthFill, Node { width: percent(100), height: percent(100), ..default() }, BackgroundColor(hp_color(1.0))));
            });
        });
    });
}

fn update_health(
    ctx: Res<HudCtx>,
    mut root: Query<&mut Visibility, With<HealthRoot>>,
    mut fill: Query<(&mut Node, &mut BackgroundColor), With<HealthFill>>,
    mut text: Query<(&mut Text, &mut TextColor), With<HealthText>>,
) {
    let visible = ctx.has_local && matches!(ctx.state, sotd_shared::protocol::PlayerState::Alive | sotd_shared::protocol::PlayerState::Dropping);
    for mut vis in &mut root {
        set_visible(&mut vis, visible);
    }
    if !visible {
        return;
    }
    let frac = (ctx.hp / MAX_HP).clamp(0.0, 1.0);
    for (mut node, mut bg) in &mut fill {
        let w = percent(frac * 100.0);
        if node.width != w {
            node.width = w;
        }
        bg.0 = hp_color(frac);
    }
    for (mut t, mut c) in &mut text {
        set_text(&mut t, format!("{:.0}", ctx.hp.max(0.0).ceil()));
        set_color(&mut c, if frac < 0.25 { RED } else { WHITE });
    }
}

// ---------- Weapons ----------

#[derive(Component)]
struct WeaponsRoot;
#[derive(Component)]
struct SlotCard(usize);
#[derive(Component)]
struct SlotName(usize);
#[derive(Component)]
struct SlotAmmo(usize);
#[derive(Component)]
struct SlotKey(usize);
#[derive(Component)]
struct WeaponStatus;
#[derive(Component)]
struct MedkitText;

fn spawn_weapons(mut commands: Commands) {
    commands.spawn(layer("HUD weapons", 10)).with_children(|l| {
        l.spawn((
            WeaponsRoot,
            Node {
                position_type: PositionType::Absolute,
                right: px(24),
                bottom: px(24),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::End,
                row_gap: px(6),
                ..default()
            },
            Visibility::Hidden,
        ))
        .with_children(|col| {
            col.spawn((WeaponStatus, label("", 18.0, ACCENT)));
            for i in 0..2 {
                col.spawn((
                    SlotCard(i),
                    panel(Node {
                        width: px(CARD_W),
                        padding: UiRect::axes(px(12), px(8)),
                        column_gap: px(10),
                        align_items: AlignItems::Center,
                        border: UiRect { left: px(3), ..UiRect::all(px(1)) },
                        ..default()
                    }),
                ))
                .with_children(|card| {
                    card.spawn((SlotKey(i), label(format!("{}", i + 1), 14.0, DIM)));
                    card.spawn(Node { flex_direction: FlexDirection::Column, flex_grow: 1.0, ..default() }).with_children(|c| {
                        c.spawn((SlotName(i), label("", 14.0, WHITE)));
                    });
                    card.spawn((SlotAmmo(i), label("", 20.0, WHITE)));
                });
            }
            col.spawn(panel(Node { padding: UiRect::axes(px(12), px(6)), column_gap: px(8), align_items: AlignItems::Center, ..default() }))
                .with_children(|p| {
                    p.spawn(label("+", 18.0, Color::srgb(0.29, 0.87, 0.5)));
                    p.spawn((MedkitText, label("", 15.0, WHITE)));
                    p.spawn(label("[H]", 14.0, ACCENT));
                });
        });
    });
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn update_weapons(
    ctx: Res<HudCtx>,
    time: Res<Time>,
    mut root: Query<&mut Visibility, With<WeaponsRoot>>,
    mut cards: Query<(&SlotCard, &mut BackgroundColor, &mut BorderColor)>,
    mut names: Query<(&SlotName, &mut Text, &mut TextColor), (Without<SlotAmmo>, Without<SlotKey>, Without<WeaponStatus>, Without<MedkitText>)>,
    mut ammo: Query<(&SlotAmmo, &mut Text, &mut TextColor), (Without<SlotName>, Without<SlotKey>, Without<WeaponStatus>, Without<MedkitText>)>,
    mut keys: Query<(&SlotKey, &mut TextColor), (Without<SlotName>, Without<SlotAmmo>, Without<WeaponStatus>, Without<MedkitText>)>,
    mut status: Query<(&mut Text, &mut TextColor), (With<WeaponStatus>, Without<SlotName>, Without<SlotAmmo>, Without<MedkitText>)>,
    mut medkit: Query<&mut Text, (With<MedkitText>, Without<SlotName>, Without<SlotAmmo>, Without<WeaponStatus>)>,
) {
    let visible = ctx.playing();
    for mut vis in &mut root {
        set_visible(&mut vis, visible);
    }
    if !visible {
        return;
    }
    let lo = &ctx.loadout;
    let active = lo.active as usize & 1;
    let ammo_color = |i: usize| -> Color {
        let Some(w) = lo.slots[i] else { return DIM };
        let mag = lo.mags[i];
        if mag == 0 {
            RED
        } else if (mag as f32) <= (w.stats_for_mode(ctx.esports).mag as f32 * 0.25).max(1.0) {
            AMBER
        } else {
            WHITE
        }
    };
    for (card, mut bg, mut border) in &mut cards {
        let is_active = card.0 == active && lo.slots[card.0].is_some();
        bg.0 = if is_active { Color::srgba(0.05, 0.12, 0.17, 0.82) } else { PANEL.with_alpha(0.55) };
        *border = if is_active {
            BorderColor { left: ACCENT, top: ACCENT.with_alpha(0.35), right: ACCENT.with_alpha(0.35), bottom: ACCENT.with_alpha(0.35) }
        } else {
            BorderColor::all(PANEL_EDGE)
        };
    }
    for (slot, mut text, mut color) in &mut names {
        match lo.slots[slot.0] {
            Some(w) => {
                set_text(&mut text, w.name().to_uppercase());
                set_color(&mut color, if slot.0 == active { WHITE } else { DIM });
            }
            None => {
                set_text(&mut text, "EMPTY");
                set_color(&mut color, DIM.with_alpha(0.4));
            }
        }
    }
    for (slot, mut text, mut color) in &mut ammo {
        if let Some(w) = lo.slots[slot.0] {
            set_text(&mut text, if w.limited() { format!("{} · LIMITED",lo.mags[slot.0]) } else { format!("{} / {}", lo.mags[slot.0], lo.reserve) });
            let c = ammo_color(slot.0);
            set_color(&mut color, if slot.0 == active { c } else { c.with_alpha(0.55) });
        } else {
            set_text(&mut text, "");
        }
    }
    for (key, mut color) in &mut keys {
        set_color(&mut color, if key.0 == active { ACCENT } else { DIM });
    }
    let empty_mag = lo.slots[active].is_some() && lo.mags[active] == 0;
    for (mut text, mut color) in &mut status {
        if lo.reloading {
            let dots = ".".repeat(1 + (time.elapsed_secs() * 3.0) as usize % 3);
            set_text(&mut text, format!("RELOADING{dots:<3}"));
            set_color(&mut color, ACCENT);
        } else if empty_mag && lo.reserve > 0 && !lo.slots[active].is_some_and(|w|w.limited()) {
            set_text(&mut text, "[R] RELOAD");
            set_color(&mut color, RED);
        } else if empty_mag {
            set_text(&mut text, "NO AMMO");
            set_color(&mut color, RED);
        } else {
            set_text(&mut text, "");
        }
    }
    for mut text in &mut medkit {
        set_text(&mut text, format!("MEDKIT x{}", lo.medkits));
    }
}

// ---------- Top center ----------

#[derive(Component)]
struct TopRoot;
#[derive(Component)]
struct AliveText;
#[derive(Component)]
struct KillsText;
#[derive(Component)]
struct ZoneText;
#[derive(Component)]
struct ZonePill;

fn spawn_top(mut commands: Commands) {
    commands.spawn(layer("HUD top", 10)).with_children(|l| {
        l.spawn((
            TopRoot,
            Node {
                position_type: PositionType::Absolute,
                top: px(16),
                width: percent(100),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(6),
                ..default()
            },
            Visibility::Hidden,
        ))
        .with_children(|col| {
            col.spawn(Node { column_gap: px(8), ..default() }).with_children(|row| {
                row.spawn(panel(Node { padding: UiRect::axes(px(14), px(6)), ..default() }))
                    .with_children(|p| {
                        p.spawn((AliveText, label("", 20.0, WHITE)));
                    });
                row.spawn(panel(Node { padding: UiRect::axes(px(14), px(6)), ..default() }))
                    .with_children(|p| {
                        p.spawn((KillsText, label("", 20.0, ACCENT)));
                    });
            });
            col.spawn((ZonePill, panel(Node { padding: UiRect::axes(px(12), px(4)), ..default() })))
                .with_children(|p| {
                    p.spawn((ZoneText, label("", 16.0, WHITE)));
                });
        });
    });
}

#[allow(clippy::type_complexity)]
fn update_top(
    ctx: Res<HudCtx>,
    mut root: Query<&mut Visibility, With<TopRoot>>,
    mut alive: Query<&mut Text, (With<AliveText>, Without<KillsText>, Without<ZoneText>)>,
    mut kills: Query<&mut Text, (With<KillsText>, Without<AliveText>, Without<ZoneText>)>,
    mut zone_text: Query<(&mut Text, &mut TextColor), (With<ZoneText>, Without<AliveText>, Without<KillsText>)>,
    mut zone_pill: Query<(&mut Visibility, &mut BorderColor), (With<ZonePill>, Without<TopRoot>)>,
) {
    let visible = matches!(ctx.phase, Some(MatchPhase::InProgress | MatchPhase::Ended { .. }));
    for mut vis in &mut root {
        set_visible(&mut vis, visible);
    }
    if !visible {
        return;
    }
    for mut t in &mut alive {
        set_text(&mut t, format!("{} ALIVE", ctx.alive));
    }
    for mut t in &mut kills {
        set_text(&mut t, format!("{} KILL{}", ctx.kills, if ctx.kills == 1 { "" } else { "S" }));
    }
    for (mut t, mut c) in &mut zone_text {
        let phases = if ctx.esports { &ESPORTS_ZONE_PHASES } else { &ZONE_PHASES };
        let damage_label = |phase: u8| {
            if ctx.esports {
                format!("{:.0}HP/s", phases[(phase as usize).min(phases.len() - 1)].dps)
            } else {
                format!("{}HP", storm_pulse_hp(phase))
            }
        };
        let (s, color) = match ctx.zone {
            Some(_) if !ctx.in_progress() => (String::new(), WHITE),
            Some(z) if z.phase as usize >= phases.len() => {
                (format!("FINAL ZONE · -{}", damage_label(z.phase)), ZONE)
            }
            Some(z) => {
                let round = z.phase as usize + 1;
                let hp = damage_label(z.phase);
                let next_str = if round < phases.len() {
                    let next = phases[round];
                    let next_hp = damage_label(z.phase + 1);
                    format!("  |  NEXT Z{}: {} (-{})", round + 1, mmss(next.wait), next_hp)
                } else {
                    String::new()
                };
                if z.shrinking {
                    (format!("Z{}/{} SHRINKING {} (-{}){}", round, phases.len(), mmss(z.timer), hp, next_str), ZONE)
                } else {
                    (format!("Z{}/{} OPEN {} (-{}){}", round, phases.len(), mmss(z.timer), hp, next_str), WHITE)
                }
            }
            None => (String::new(), WHITE),
        };
        for (mut vis, mut border) in &mut zone_pill {
            set_visible(&mut vis, !s.is_empty());
            let b = BorderColor::all(if color == ZONE { ZONE.with_alpha(0.55) } else { PANEL_EDGE });
            if *border != b {
                *border = b;
            }
        }
        set_text(&mut t, s);
        set_color(&mut c, color);
    }
}

// ---------- Interaction prompt ----------

#[derive(Component)]
struct PromptRoot;
#[derive(Component)]
struct PromptText;
#[derive(Component)]
struct PromptKey;
#[derive(Component)]
struct PromptProgress;
#[derive(Component)]
struct PromptProgressTrack;

fn spawn_prompt(mut commands: Commands) {
    commands.spawn(layer("HUD prompt", 12)).with_children(|l| {
        l.spawn((
            PromptRoot,
            Node {
                position_type: PositionType::Absolute,
                top: percent(58),
                width: percent(100),
                justify_content: JustifyContent::Center,
                ..default()
            },
            Visibility::Hidden,
        ))
        .with_children(|row| {
            row.spawn(panel(Node { padding: UiRect::axes(px(12), px(7)), flex_direction: FlexDirection::Column, row_gap: px(5), ..default() }))
                .with_children(|panel| {
                    panel.spawn(Node { column_gap: px(10), align_items: AlignItems::Center, ..default() }).with_children(|p| {
                        p.spawn((
                            Node {
                                padding: UiRect::axes(px(7), px(1)),
                                border: UiRect::all(px(1)),
                                border_radius: BorderRadius::all(px(4)),
                                ..default()
                            },
                            BorderColor::all(ACCENT),
                            BackgroundColor(ACCENT.with_alpha(0.15)),
                        ))
                        .with_children(|k| {
                            k.spawn((PromptKey, label("E", 16.0, ACCENT)));
                        });
                        p.spawn((PromptText, label("", 17.0, WHITE)));
                    });
                    panel.spawn((
                        PromptProgressTrack,
                        Node { width: px(190), height: px(4), ..default() },
                        BackgroundColor(WHITE.with_alpha(0.12)),
                        Visibility::Hidden,
                    ))
                        .with_children(|bar| {
                            bar.spawn((PromptProgress, Node { width: percent(0), height: percent(100), ..default() }, BackgroundColor(ACCENT), Visibility::Hidden));
                        });
                });
        });
    });
}

fn update_prompt(
    ctx: Res<HudCtx>,
    loot: Res<NearbyLoot>,
    mut root: Query<&mut Visibility, (With<PromptRoot>, Without<PromptProgress>, Without<PromptProgressTrack>)>,
    mut text: Query<&mut Text, With<PromptText>>,
    mut key: Query<&mut Text, (With<PromptKey>, Without<PromptText>)>,
    mut progress: Query<(&mut Node, &mut Visibility), With<PromptProgress>>,
    mut progress_track: Query<&mut Visibility, (With<PromptProgressTrack>, Without<PromptProgress>)>,
) {
    let channel = ctx.channel.filter(|(_, _, total)| ctx.playing() && *total > 0.0);
    let revive = ctx.can_revive && channel.is_none();
    let loot_kind = loot.0.filter(|_| ctx.playing() && channel.is_none() && !revive).map(|(_, k)| k);
    let visible = ctx.playing() && (channel.is_some() || revive || loot_kind.is_some());
    for mut vis in &mut root {
        set_visible(&mut vis, visible);
    }
    let (key_text, prompt, channel_fraction) = if let Some((is_revive, progress, total)) = channel {
        let fraction = (progress / total).clamp(0.0, 1.0);
        let channel_name = if is_revive { "REVIVING" } else { "HEALING" };
        (channel_name, format!("{:.0}%", fraction * 100.0), Some(fraction))
    } else if revive {
        ("HOLD E", "— REVIVE (4s)".to_string(), None)
    } else if let Some(kind) = loot_kind {
        let prompt = match kind {
            LootKind::Weapon(w, rounds) => format!("Pick up {} ({rounds})", w.name()),
            LootKind::Ammo(n) => format!("Ammo +{n}"),
            LootKind::Medkit => "Medkit".to_string(),
        };
        ("E", prompt, None)
    } else {
        ("E", String::new(), None)
    };
    for mut t in &mut key {
        set_text(&mut t, key_text);
    }
    for mut t in &mut text {
        set_text(&mut t, prompt.as_str());
    }
    for mut vis in &mut progress_track {
        set_visible(&mut vis, channel_fraction.is_some());
    }
    for (mut node, mut vis) in &mut progress {
        let Some(fraction) = channel_fraction else {
            set_visible(&mut vis, false);
            continue;
        };
        node.width = percent(fraction * 100.0);
        set_visible(&mut vis, true);
    }
}

// ---------- Downed state ----------

#[derive(Component)]
struct DownedHudRoot;
#[derive(Component)]
struct DownedHudText;

fn spawn_downed_hud(mut commands: Commands) {
    commands.spawn(layer("HUD downed state", 13)).with_children(|layer| {
        layer.spawn((
            DownedHudRoot,
            panel(Node {
                position_type: PositionType::Absolute,
                top: percent(68),
                width: percent(100),
                justify_content: JustifyContent::Center,
                padding: UiRect::axes(px(14), px(8)),
                ..default()
            }),
            Visibility::Hidden,
        )).with_children(|root| {
            root.spawn((DownedHudText, label("DOWNED", 20.0, RED)));
        });
    });
}

fn update_downed_hud(ctx: Res<HudCtx>, mut root: Query<&mut Visibility, With<DownedHudRoot>>, mut text: Query<&mut Text, With<DownedHudText>>) {
    let is_downed = ctx.has_local && ctx.state == PlayerState::Downed && ctx.downed_hp.is_some();
    for mut vis in &mut root {
        set_visible(&mut vis, is_downed);
    }
    if !is_downed {
        return;
    }
    let seconds = (ctx.downed_hp.unwrap_or_default().max(0.0) / 5.0).ceil() as u32;
    for mut t in &mut text {
        set_text(&mut t, format!("DOWNED — bleed out in {seconds}s"));
    }
}
