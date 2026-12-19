//! Kill feed (top-right): last 5 entries, each fading out after a few seconds.

use bevy::prelude::*;
use sotd_shared::protocol::{KillCause, KillFeed, KillFeedKind};

use super::{ACCENT, DIM, HudCtx, HudSet, PANEL, PANEL_EDGE, RED, WHITE, ZONE, font, layer};
use crate::common::ClientConfig;

const MAX_ENTRIES: usize = 5;
const LIFETIME: f32 = 6.0;
const FADE: f32 = 1.0;

pub(super) fn build(app: &mut App) {
    app.add_systems(Startup, spawn).add_systems(Update, fade_entries.in_set(HudSet::Update)).add_observer(on_kill_feed);
}

#[derive(Component)]
struct FeedList;

#[derive(Component)]
struct FeedEntry {
    age: f32,
}

/// Base (fully opaque) color of a fading part: a text segment or the row background.
#[derive(Component, Clone, Copy)]
struct FeedPart(Color);

fn spawn(mut commands: Commands) {
    commands.spawn(layer("HUD kill feed", 10)).with_children(|l| {
        l.spawn((
            FeedList,
            Node {
                position_type: PositionType::Absolute,
                top: px(16),
                right: px(16),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::End,
                row_gap: px(4),
                ..default()
            },
        ));
    });
}

fn on_kill_feed(
    ev: On<KillFeed>,
    mut commands: Commands,
    ctx: Res<HudCtx>,
    config: Res<ClientConfig>,
    list: Query<(Entity, Option<&Children>), With<FeedList>>,
) {
    let Some((list, children)) = list.iter().next() else { return };
    // Drop the oldest rows beyond the cap (children are in insertion order).
    if let Some(children) = children {
        let excess = (children.len() + 1).saturating_sub(MAX_ENTRIES);
        for child in children.iter().take(excess) {
            commands.entity(child).despawn();
        }
    }
    let is_me = |n: &str| n == ctx.name || n == config.name;
    let involved = is_me(&ev.victim) || ev.killer.as_deref().is_some_and(is_me);
    let name_color = |n: &str| if is_me(n) { ACCENT } else { WHITE };
    let mut parts: Vec<(String, Color)> = Vec::new();
    match (ev.kind, ev.cause) {
        (KillFeedKind::Downed, KillCause::Weapon(w)) => {
            if let Some(killer) = &ev.killer {
                parts.push((killer.clone(), name_color(killer)));
                parts.push((format!("[{}]", w.name()), DIM));
                parts.push(("downed".into(), RED));
                parts.push((ev.victim.clone(), name_color(&ev.victim)));
            } else {
                parts.push((ev.victim.clone(), name_color(&ev.victim)));
                parts.push((format!("was downed by [{}]", w.name()), RED));
            }
        }
        (KillFeedKind::Downed, KillCause::Zone) => {
            parts.push((ev.victim.clone(), name_color(&ev.victim)));
            parts.push(("was downed by the Shattering".into(), ZONE));
        }
        (KillFeedKind::Downed, _) => {
            parts.push((ev.victim.clone(), name_color(&ev.victim)));
            parts.push(("was downed".into(), RED));
        }
        (KillFeedKind::Elimination, KillCause::Weapon(w)) => {
            if let Some(killer) = &ev.killer {
                parts.push((killer.clone(), name_color(killer)));
                parts.push((format!("[{}]", w.name()), DIM));
                parts.push(("eliminated".into(), DIM));
                parts.push((ev.victim.clone(), name_color(&ev.victim)));
            } else {
                parts.push((ev.victim.clone(), name_color(&ev.victim)));
                parts.push((format!("was eliminated by [{}]", w.name()), DIM));
            }
        }
        (KillFeedKind::Elimination, KillCause::Zone) => {
            parts.push((ev.victim.clone(), name_color(&ev.victim)));
            parts.push(("was eliminated by the Shattering".into(), ZONE));
        }
        (KillFeedKind::Elimination, KillCause::BleedOut) => {
            if let Some(killer) = &ev.killer {
                parts.push((killer.clone(), name_color(killer)));
                parts.push(("eliminated".into(), DIM));
                parts.push((ev.victim.clone(), name_color(&ev.victim)));
                parts.push(("(bled out)".into(), DIM));
            } else {
                parts.push((ev.victim.clone(), name_color(&ev.victim)));
                parts.push(("bled out".into(), RED));
            }
        }
        (KillFeedKind::Elimination, KillCause::Left) => {
            parts.push((ev.victim.clone(), name_color(&ev.victim)));
            parts.push(("left".into(), DIM));
        }
        (_, KillCause::Predator) => {
            parts.push((ev.victim.clone(), name_color(&ev.victim)));
            parts.push(("was taken by an eclipse predator".into(), ZONE));
        }
    }

    let bg = if involved { Color::srgba(0.05, 0.16, 0.22, 0.82) } else { PANEL };
    let border = if involved { ACCENT.with_alpha(0.7) } else { PANEL_EDGE };
    let row = commands
        .spawn((
            FeedEntry { age: 0.0 },
            FeedPart(bg),
            Node {
                padding: UiRect::axes(px(10), px(4)),
                column_gap: px(7),
                align_items: AlignItems::Center,
                border: UiRect { right: px(3), ..UiRect::all(px(1)) },
                border_radius: BorderRadius::all(px(4)),
                ..default()
            },
            BackgroundColor(bg),
            BorderColor::all(border),
        ))
        .with_children(|r| {
            for (s, c) in parts {
                r.spawn((Text::new(s), font(15.0), TextColor(c), FeedPart(c)));
            }
        })
        .id();
    commands.entity(list).add_child(row);
}

fn fade_entries(
    mut commands: Commands,
    time: Res<Time>,
    mut entries: Query<(Entity, &mut FeedEntry, &FeedPart, &mut BackgroundColor, &mut BorderColor, &Children)>,
    mut texts: Query<(&FeedPart, &mut TextColor), Without<FeedEntry>>,
) {
    for (entity, mut entry, part, mut bg, mut border, children) in &mut entries {
        entry.age += time.delta_secs();
        if entry.age >= LIFETIME {
            commands.entity(entity).despawn();
            continue;
        }
        let fade_start = LIFETIME - FADE;
        if entry.age < fade_start {
            continue;
        }
        let a = 1.0 - (entry.age - fade_start) / FADE;
        bg.0 = part.0.with_alpha(part.0.alpha() * a);
        let b = border.left;
        *border = BorderColor::all(b.with_alpha(b.alpha().min(a)));
        for &child in children {
            if let Ok((p, mut color)) = texts.get_mut(child) {
                color.0 = p.0.with_alpha(p.0.alpha() * a);
            }
        }
    }
}
