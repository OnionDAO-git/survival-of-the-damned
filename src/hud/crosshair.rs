//! Crosshair (spread-reactive) and hit marker.

use bevy::prelude::*;
use sotd_shared::protocol::HitMarker;

use super::{HudCtx, HudSet, RED, WHITE, layer, set_visible};
use crate::common::LocalView;

const LINE_LEN: f32 = 9.0;
const LINE_W: f32 = 2.0;
const HIT_TIME: f32 = 0.15;

pub(super) fn build(app: &mut App) {
    app.init_resource::<HitFlash>()
        .add_systems(Startup, spawn)
        .add_systems(Update, (update_crosshair, update_hit_marker).in_set(HudSet::Update))
        .add_observer(on_hit_marker);
}

#[derive(Component)]
struct CrosshairRoot;

/// One of the four spread lines; `dir` points away from the center.
#[derive(Component)]
struct CrosshairLine {
    dir: Vec2,
}

#[derive(Component)]
struct HitMarkerRoot;

/// One arm of the hit-marker X; `dir` is the diagonal it sits on.
#[derive(Component)]
struct HitArm {
    dir: Vec2,
}

#[derive(Resource, Default)]
struct HitFlash {
    remaining: f32,
    killed: bool,
    headshot: bool,
}

/// Zero-size node pinned to the screen center; children are positioned around it.
fn center_anchor() -> Node {
    Node { position_type: PositionType::Absolute, left: percent(50), top: percent(50), width: px(0), height: px(0), ..default() }
}

fn outline() -> Outline {
    Outline { width: px(1), offset: px(0), color: Color::srgba(0.0, 0.0, 0.0, 0.55) }
}

fn spawn(mut commands: Commands) {
    commands.spawn(layer("HUD crosshair", 20)).with_children(|l| {
        l.spawn((CrosshairRoot, center_anchor(), Visibility::Hidden)).with_children(|c| {
            c.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(-1.5),
                    top: px(-1.5),
                    width: px(3),
                    height: px(3),
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                BackgroundColor(WHITE),
                outline(),
            ));
            for dir in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
                c.spawn((CrosshairLine { dir }, Node { position_type: PositionType::Absolute, ..default() }, BackgroundColor(WHITE), outline()));
            }
        });
        l.spawn((HitMarkerRoot, center_anchor(), Visibility::Hidden)).with_children(|c| {
            for (dir, angle) in [(Vec2::new(1., 1.), 45f32), (Vec2::new(-1., -1.), 45.), (Vec2::new(1., -1.), -45.), (Vec2::new(-1., 1.), -45.)] {
                c.spawn((
                    HitArm { dir: dir.normalize() },
                    Node { position_type: PositionType::Absolute, ..default() },
                    UiTransform::from_rotation(Rot2::degrees(angle)),
                    BackgroundColor(WHITE),
                ));
            }
        });
    });
}

fn update_crosshair(
    ctx: Res<HudCtx>,
    view: Res<LocalView>,
    time: Res<Time>,
    mut gap: Local<f32>,
    mut root: Query<&mut Visibility, With<CrosshairRoot>>,
    mut lines: Query<(&CrosshairLine, &mut Node)>,
) {
    let visible = ctx.playing();
    for mut vis in &mut root {
        set_visible(&mut vis, visible);
    }
    if !visible {
        return;
    }
    let spread = ctx.loadout.active_weapon().map_or(0.02, |w| w.stats_for_mode(ctx.esports).spread);
    let aim = if view.aiming { 0.45 } else { 1.0 };
    let target = (4.0 + spread * 650.0) * aim + if view.aiming { 0.0 } else { 2.0 };
    // Ease toward the target gap so switching weapons / aiming animates.
    let k = 1.0 - (-time.delta_secs() * 18.0).exp();
    *gap = if *gap == 0.0 { target } else { *gap + (target - *gap) * k };
    for (line, mut node) in &mut lines {
        let horizontal = line.dir.x != 0.0;
        let (w, h) = if horizontal { (LINE_LEN, LINE_W) } else { (LINE_W, LINE_LEN) };
        // Line center sits gap + half length away from the screen center.
        let c = line.dir * (*gap + LINE_LEN * 0.5);
        node.width = px(w);
        node.height = px(h);
        node.left = px(c.x - w * 0.5);
        node.top = px(c.y - h * 0.5);
    }
}

fn on_hit_marker(hit: On<HitMarker>, mut flash: ResMut<HitFlash>) {
    flash.remaining = HIT_TIME;
    flash.killed = hit.killed;
    flash.headshot = hit.headshot;
}

fn update_hit_marker(
    ctx: Res<HudCtx>,
    time: Res<Time>,
    mut flash: ResMut<HitFlash>,
    mut root: Query<&mut Visibility, With<HitMarkerRoot>>,
    mut arms: Query<(&HitArm, &mut Node, &mut BackgroundColor)>,
) {
    let was_active = flash.remaining > 0.0;
    flash.remaining = (flash.remaining - time.delta_secs()).max(0.0);
    let active = flash.remaining > 0.0 && ctx.has_local;
    for mut vis in &mut root {
        set_visible(&mut vis, active);
    }
    if !active && !was_active {
        return;
    }
    let t = flash.remaining / HIT_TIME;
    let (len, inner, width) = if flash.headshot { (13.0, 9.0, 3.0) } else { (9.0, 7.0, 2.0) };
    let base = if flash.killed { RED } else { WHITE };
    let color = base.with_alpha(t.sqrt());
    // Arms pop outward slightly as they fade.
    let dist = inner + len * 0.5 + (1.0 - t) * 3.0;
    for (arm, mut node, mut bg) in &mut arms {
        let c = arm.dir * dist;
        node.width = px(len);
        node.height = px(width);
        node.left = px(c.x - len * 0.5);
        node.top = px(c.y - width * 0.5);
        bg.0 = color;
    }
}
