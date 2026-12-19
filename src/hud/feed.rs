//! Kill feed (top-right): last 5 entries, each fading out after a few seconds.

use bevy::prelude::*;
use sotd_shared::protocol::{KillCause, KillFeed, KillFeedKind};

use super::{ACCENT, DIM, HudCtx, HudSet, PANEL, PANEL_EDGE, RED, WHITE, ZONE, font, layer};
use crate::common::ClientConfig;

const MAX_ENTRIES: usize = 5;
const LIFETIME: f32 = 6.0;
const FADE: f32 = 1.0;
/// Sub-1/255 alpha epsilon to skip imperceptible color component mutations during fade.
const ALPHA_EPS: f32 = 0.003;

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
            let spawn_part = |r: &mut ChildSpawnerCommands, text: Text, c: Color| {
                r.spawn((text, font(15.0), TextColor(c), FeedPart(c)));
            };
            match (ev.kind, ev.cause) {
                (KillFeedKind::Downed, KillCause::Weapon(w)) => {
                    if let Some(killer) = &ev.killer {
                        spawn_part(r, Text::new(killer), name_color(killer));
                        spawn_part(r, Text::new(format!("[{}]", w.name())), DIM);
                        spawn_part(r, Text::new("downed"), RED);
                        spawn_part(r, Text::new(&ev.victim), name_color(&ev.victim));
                    } else {
                        spawn_part(r, Text::new(&ev.victim), name_color(&ev.victim));
                        spawn_part(r, Text::new(format!("was downed by [{}]", w.name())), RED);
                    }
                }
                (KillFeedKind::Downed, KillCause::Zone) => {
                    spawn_part(r, Text::new(&ev.victim), name_color(&ev.victim));
                    spawn_part(r, Text::new("was downed by the Shattering"), ZONE);
                }
                (KillFeedKind::Downed, _) => {
                    spawn_part(r, Text::new(&ev.victim), name_color(&ev.victim));
                    spawn_part(r, Text::new("was downed"), RED);
                }
                (KillFeedKind::Elimination, KillCause::Weapon(w)) => {
                    if let Some(killer) = &ev.killer {
                        spawn_part(r, Text::new(killer), name_color(killer));
                        spawn_part(r, Text::new(format!("[{}]", w.name())), DIM);
                        spawn_part(r, Text::new("eliminated"), DIM);
                        spawn_part(r, Text::new(&ev.victim), name_color(&ev.victim));
                    } else {
                        spawn_part(r, Text::new(&ev.victim), name_color(&ev.victim));
                        spawn_part(r, Text::new(format!("was eliminated by [{}]", w.name())), DIM);
                    }
                }
                (KillFeedKind::Elimination, KillCause::Zone) => {
                    spawn_part(r, Text::new(&ev.victim), name_color(&ev.victim));
                    spawn_part(r, Text::new("was eliminated by the Shattering"), ZONE);
                }
                (KillFeedKind::Elimination, KillCause::BleedOut) => {
                    if let Some(killer) = &ev.killer {
                        spawn_part(r, Text::new(killer), name_color(killer));
                        spawn_part(r, Text::new("eliminated"), DIM);
                        spawn_part(r, Text::new(&ev.victim), name_color(&ev.victim));
                        spawn_part(r, Text::new("(bled out)"), DIM);
                    } else {
                        spawn_part(r, Text::new(&ev.victim), name_color(&ev.victim));
                        spawn_part(r, Text::new("bled out"), RED);
                    }
                }
                (KillFeedKind::Elimination, KillCause::Left) => {
                    spawn_part(r, Text::new(&ev.victim), name_color(&ev.victim));
                    spawn_part(r, Text::new("left"), DIM);
                }
                (_, KillCause::Predator) => {
                    spawn_part(r, Text::new(&ev.victim), name_color(&ev.victim));
                    spawn_part(r, Text::new("was taken by an eclipse predator"), ZONE);
                }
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
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let fade_start = LIFETIME - FADE;
    for (entity, mut entry, part, mut bg, mut border, children) in &mut entries {
        entry.age += dt;
        if entry.age >= LIFETIME {
            commands.entity(entity).despawn();
            continue;
        }
        if entry.age < fade_start {
            continue;
        }
        let a = (1.0 - (entry.age - fade_start) / FADE).clamp(0.0, 1.0);
        let bg_alpha = part.0.alpha() * a;
        if (bg.0.alpha() - bg_alpha).abs() > ALPHA_EPS {
            bg.0 = part.0.with_alpha(bg_alpha);
        }
        let b = border.left;
        let border_alpha = b.alpha().min(a);
        if (b.alpha() - border_alpha).abs() > ALPHA_EPS {
            *border = BorderColor::all(b.with_alpha(border_alpha));
        }
        for &child in children {
            if let Ok((p, mut color)) = texts.get_mut(child) {
                let text_alpha = p.0.alpha() * a;
                if (color.0.alpha() - text_alpha).abs() > ALPHA_EPS {
                    color.0 = p.0.with_alpha(text_alpha);
                }
            }
        }
    }
}


#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use sotd_shared::weapons::WeaponKind;

    fn feed_test_app() -> App {
        let mut app = App::new();
        app.insert_resource(ClientConfig {
            server_url: String::new(),
            menu: false,
            private_match: false,
            room_claim: None,
            name: "Hero".into(),
            client_id: 1,
            offline: false,
            spectate: false,
            broadcast: false,
        })
        .insert_resource(Time::<()>::default())
        .init_resource::<HudCtx>()
        .add_systems(Startup, spawn)
        .add_systems(Update, fade_entries)
        .add_observer(on_kill_feed);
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
    fn fade_entries_skips_pre_fade_and_border_plateau_mutations_and_despawns() {
        let mut app = feed_test_app();
        app.update();

        app.world_mut().trigger(KillFeed {
            killer: Some("Alpha".into()),
            victim: "Beta".into(),
            cause: KillCause::Weapon(WeaponKind::Pistol),
            kind: KillFeedKind::Elimination,
        });
        app.update();

        let (entry_e, children): (Entity, Vec<Entity>) = {
            let mut q = app.world_mut().query_filtered::<(Entity, &Children), With<FeedEntry>>();
            let (e, ch) = q.single(app.world()).unwrap();
            (e, ch.iter().collect())
        };
        assert_eq!(children.len(), 4);
        assert_eq!(app.world().entity(children[0]).get::<Text>().unwrap().as_str(), "Alpha");
        assert_eq!(app.world().entity(children[2]).get::<Text>().unwrap().as_str(), "eliminated");
        assert_eq!(app.world().entity(children[3]).get::<Text>().unwrap().as_str(), "Beta");

        // Advance 2.0s (well before fade_start = 5.0s): no color components should mutate.
        let before_pre = app.world().read_change_tick();
        app.world_mut().resource_mut::<Time<()>>().advance_by(Duration::from_secs_f32(2.0));
        app.update();
        assert_unchanged::<BackgroundColor>(app.world(), entry_e, before_pre);
        assert_unchanged::<BorderColor>(app.world(), entry_e, before_pre);
        for &c in &children {
            assert_unchanged::<TextColor>(app.world(), c, before_pre);
        }

        // Advance to age = 5.3s (a = 0.7): bg and text fade, but PANEL_EDGE border (alpha 0.08 < 0.7) must NOT mutate!
        let before_fade = app.world().read_change_tick();
        app.world_mut().resource_mut::<Time<()>>().advance_by(Duration::from_secs_f32(3.3));
        app.update();
        assert_changed::<BackgroundColor>(app.world(), entry_e, before_fade);
        assert_unchanged::<BorderColor>(app.world(), entry_e, before_fade);
        for &c in &children {
            assert_changed::<TextColor>(app.world(), c, before_fade);
        }

        // Zero-dt tick during fade: no mutations!
        let before_zero = app.world().read_change_tick();
        app.world_mut().resource_mut::<Time<()>>().advance_by(Duration::ZERO);
        app.update();
        assert_unchanged::<BackgroundColor>(app.world(), entry_e, before_zero);
        assert_unchanged::<BorderColor>(app.world(), entry_e, before_zero);
        for &c in &children {
            assert_unchanged::<TextColor>(app.world(), c, before_zero);
        }

        // Advance to age = 5.95s (a = 0.05 < 0.08): border NOW fades!
        let before_tail = app.world().read_change_tick();
        app.world_mut().resource_mut::<Time<()>>().advance_by(Duration::from_secs_f32(0.65));
        app.update();
        assert_changed::<BorderColor>(app.world(), entry_e, before_tail);

        // Advance past LIFETIME: entry despawns cleanly.
        app.world_mut().resource_mut::<Time<()>>().advance_by(Duration::from_secs_f32(0.1));
        app.update();
        assert!(app.world().get_entity(entry_e).is_err());
    }
}
