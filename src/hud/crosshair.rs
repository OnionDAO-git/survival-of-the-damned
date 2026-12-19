//! Crosshair (spread-reactive) and hit marker.

use bevy::prelude::*;
use sotd_shared::{protocol::{HitMarker, ShotFired}, weapons::WeaponKind};

use super::{HudCtx, HudSet, RED, WHITE, layer, set_visible};
use crate::common::{ClientConfig, LocalView};

const LINE_LEN: f32 = 9.0;
const LINE_W: f32 = 2.0;
const HIT_TIME: f32 = 0.15;
const SCOPE_DIAMETER: f32 = 440.0;
const SCOPE_RADIUS: f32 = SCOPE_DIAMETER * 0.5;
const SCOPE_HAIRLINE_LEN: f32 = SCOPE_DIAMETER - 8.0;
const SCOPE_TICK_STEP: f32 = 28.0;
const SCOPE_POST_START: f32 = 136.0;
const SCOPE_POST_LEN: f32 = 80.0;
const SCOPE_BG_ALPHA: f32 = 0.14;
const SCOPE_BORDER_ALPHA: f32 = 0.38;

/// Sub-pixel / sub-channel dirty thresholds so Bevy UI layout & render state
/// are not invalidated on stationary frames.
const UI_POS_EPS: f32 = 1e-2;
const UI_COLOR_EPS: f32 = 1e-3;

pub(super) fn build(app: &mut App) {
    app.init_resource::<HitFlash>()
        .init_resource::<ShotBloom>()
        .add_systems(Startup, spawn)
        .add_systems(Update, (update_crosshair, update_hit_marker).in_set(HudSet::Update))
        .add_observer(on_hit_marker)
        .add_observer(on_own_shot_bloom);
}

#[derive(Component)]
struct CrosshairRoot;

#[derive(Component)]
struct ScopeOverlayRoot;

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

/// Extra crosshair gap (px) from firing your own weapon; decays in `update_crosshair`.
#[derive(Resource, Default)]
struct ShotBloom(f32);

/// Own shots briefly widen the crosshair gap; ignores everyone else's fire.
fn on_own_shot_bloom(shot: On<ShotFired>, config: Res<ClientConfig>, mut bloom: ResMut<ShotBloom>) {
    if shot.event().shooter_client_id == config.client_id {
        bloom.0 = (bloom.0 + 7.0).min(20.0);
    }
}

#[derive(Default)]
struct CrosshairAnim {
    gap: f32,
    applied_gap: f32,
    reload_dim: f32,
    applied_dim: f32,
    scope_alpha: f32,
    initialized: bool,
}

#[inline]
fn val_differs(val: Val, target: f32, eps: f32) -> bool {
    match val {
        Val::Px(cur) => (cur - target).abs() > eps,
        _ => true,
    }
}

#[inline]
fn color_differs(a: Color, b: Color, eps: f32) -> bool {
    let a = a.to_srgba();
    let b = b.to_srgba();
    (a.red - b.red).abs() > eps
        || (a.green - b.green).abs() > eps
        || (a.blue - b.blue).abs() > eps
        || (a.alpha - b.alpha).abs() > eps
}

#[inline]
fn set_node_rect_if_changed(node: &mut Mut<Node>, left: f32, top: f32, width: f32, height: f32) {
    let w_diff = val_differs(node.width, width, UI_POS_EPS);
    let h_diff = val_differs(node.height, height, UI_POS_EPS);
    let l_diff = val_differs(node.left, left, UI_POS_EPS);
    let t_diff = val_differs(node.top, top, UI_POS_EPS);
    if w_diff || h_diff || l_diff || t_diff {
        let n = node.as_mut();
        if w_diff {
            n.width = px(width);
        }
        if h_diff {
            n.height = px(height);
        }
        if l_diff {
            n.left = px(left);
        }
        if t_diff {
            n.top = px(top);
        }
    }
}

#[inline]
fn set_bg_if_changed(bg: &mut Mut<BackgroundColor>, target: Color) {
    if color_differs(bg.0, target, UI_COLOR_EPS) {
        bg.0 = target;
    }
}

#[inline]
fn set_border_if_changed(border: &mut Mut<BorderColor>, target: Color) {
    if color_differs(border.top, target, UI_COLOR_EPS)
        || color_differs(border.bottom, target, UI_COLOR_EPS)
        || color_differs(border.left, target, UI_COLOR_EPS)
        || color_differs(border.right, target, UI_COLOR_EPS)
    {
        *border.as_mut() = BorderColor::all(target);
    }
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
                let horizontal = dir.x != 0.0;
                let (w, h) = if horizontal { (LINE_LEN, LINE_W) } else { (LINE_W, LINE_LEN) };
                c.spawn((
                    CrosshairLine { dir },
                    Node {
                        position_type: PositionType::Absolute,
                        width: px(w),
                        height: px(h),
                        left: px(-w * 0.5),
                        top: px(-h * 0.5),
                        ..default()
                    },
                    BackgroundColor(WHITE),
                    outline(),
                ));
            }
        });
        l.spawn((
            ScopeOverlayRoot,
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                border: UiRect::all(px(48)),
                ..default()
            },
            BorderColor::all(Color::srgba(0.0, 0.0, 0.0, SCOPE_BORDER_ALPHA)),
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, SCOPE_BG_ALPHA)),
            Visibility::Hidden,
        ))
        .with_children(|s| {
            s.spawn(center_anchor()).with_children(|c| {
                // Circular scope ring outline with soft dark vignette halo.
                c.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(-SCOPE_RADIUS),
                        top: px(-SCOPE_RADIUS),
                        width: px(SCOPE_DIAMETER),
                        height: px(SCOPE_DIAMETER),
                        border: UiRect::all(px(2.5)),
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BorderColor::all(Color::srgba(0.08, 0.11, 0.14, 0.92)),
                    Outline { width: px(16.0), offset: px(0.0), color: Color::srgba(0.0, 0.0, 0.0, 0.42) },
                    BackgroundColor(Color::NONE),
                ));

                let hairline_color = Color::srgba(0.92, 0.96, 1.0, 0.65);
                let tick_color = Color::srgba(0.92, 0.96, 1.0, 0.78);
                let post_color = Color::srgba(0.05, 0.07, 0.10, 0.85);

                // Crisp thin horizontal & vertical hairlines.
                c.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(-SCOPE_HAIRLINE_LEN * 0.5),
                        top: px(-0.5),
                        width: px(SCOPE_HAIRLINE_LEN),
                        height: px(1.0),
                        ..default()
                    },
                    BackgroundColor(hairline_color),
                ));
                c.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(-0.5),
                        top: px(-SCOPE_HAIRLINE_LEN * 0.5),
                        width: px(1.0),
                        height: px(SCOPE_HAIRLINE_LEN),
                        ..default()
                    },
                    BackgroundColor(hairline_color),
                ));

                // Tactical outer duplex posts along cardinal axes.
                for sign in [-1.0_f32, 1.0] {
                    let h_left = if sign < 0.0 { -(SCOPE_POST_START + SCOPE_POST_LEN) } else { SCOPE_POST_START };
                    c.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: px(h_left),
                            top: px(-1.5),
                            width: px(SCOPE_POST_LEN),
                            height: px(3.0),
                            ..default()
                        },
                        BackgroundColor(post_color),
                    ));
                    let v_top = if sign < 0.0 { -(SCOPE_POST_START + SCOPE_POST_LEN) } else { SCOPE_POST_START };
                    c.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: px(-1.5),
                            top: px(v_top),
                            width: px(3.0),
                            height: px(SCOPE_POST_LEN),
                            ..default()
                        },
                        BackgroundColor(post_color),
                    ));
                }

                // Mildot ticks on both axes.
                for step in 1..=4 {
                    let offset = step as f32 * SCOPE_TICK_STEP;
                    let tick_len = if step % 2 == 0 { 8.0 } else { 5.0 };
                    for sign in [-1.0_f32, 1.0] {
                        let pos = sign * offset;
                        c.spawn((
                            Node {
                                position_type: PositionType::Absolute,
                                left: px(pos - 0.75),
                                top: px(-tick_len * 0.5),
                                width: px(1.5),
                                height: px(tick_len),
                                ..default()
                            },
                            BackgroundColor(tick_color),
                        ));
                        c.spawn((
                            Node {
                                position_type: PositionType::Absolute,
                                left: px(-tick_len * 0.5),
                                top: px(pos - 0.75),
                                width: px(tick_len),
                                height: px(1.5),
                                ..default()
                            },
                            BackgroundColor(tick_color),
                        ));
                    }
                }

                // Bright center aiming dot.
                c.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(-2.0),
                        top: px(-2.0),
                        width: px(4.0),
                        height: px(4.0),
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BackgroundColor(RED),
                    outline(),
                ));
            });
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

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn update_crosshair(
    ctx: Res<HudCtx>,
    view: Res<LocalView>,
    time: Res<Time>,
    mut anim: Local<CrosshairAnim>,
    mut bloom: ResMut<ShotBloom>,
    mut root: Query<&mut Visibility, (With<CrosshairRoot>, Without<ScopeOverlayRoot>)>,
    mut scope: Query<
        (&mut Visibility, &mut BackgroundColor, &mut BorderColor),
        (With<ScopeOverlayRoot>, Without<CrosshairRoot>, Without<CrosshairLine>),
    >,
    mut lines: Query<(&CrosshairLine, &mut Node, &mut BackgroundColor), (Without<ScopeOverlayRoot>, Without<CrosshairRoot>)>,
) {
    let dt = time.delta_secs().clamp(0.0, 0.1);
    // Fire bloom decays fast, so the gap snaps out per shot and settles back quickly.
    if bloom.0 > 0.0 && dt > 0.0 {
        bloom.0 *= (-dt * 9.0).exp();
        if bloom.0 < 0.05 {
            bloom.0 = 0.0;
        }
    }
    let playing = ctx.playing();
    let scoped = playing && view.aiming && matches!(ctx.loadout.active_weapon(), Some(WeaponKind::Sniper | WeaponKind::RailSniper));
    let show_crosshair = playing && !scoped;

    for mut vis in &mut root {
        set_visible(&mut vis, show_crosshair);
    }

    if scoped {
        let k = 1.0 - (-dt * 24.0).exp();
        anim.scope_alpha += (1.0 - anim.scope_alpha) * k;
        if (1.0 - anim.scope_alpha).abs() <= UI_COLOR_EPS {
            anim.scope_alpha = 1.0;
        }
        let bg = Color::srgba(0.0, 0.0, 0.0, SCOPE_BG_ALPHA * anim.scope_alpha);
        let border = Color::srgba(0.0, 0.0, 0.0, SCOPE_BORDER_ALPHA * anim.scope_alpha);
        for (mut vis, mut bg_c, mut border_c) in &mut scope {
            set_visible(&mut vis, true);
            set_bg_if_changed(&mut bg_c, bg);
            set_border_if_changed(&mut border_c, border);
        }
    } else {
        anim.scope_alpha = 0.0;
        for (mut vis, _, _) in &mut scope {
            set_visible(&mut vis, false);
        }
    }

    if !show_crosshair {
        return;
    }

    let spread = ctx.loadout.active_weapon().map_or(0.02, |w| w.stats_for_mode(ctx.esports).spread);
    let aim = if view.aiming { 0.45 } else { 1.0 };
    let reload_expand = if ctx.loadout.reloading { 5.0 } else { 0.0 };
    let target_gap = (4.0 + spread * 650.0) * aim + if view.aiming { 0.0 } else { 2.0 } + reload_expand + bloom.0;
    let target_dim = if ctx.loadout.reloading { 1.0 } else { 0.0 };

    if !anim.initialized {
        anim.gap = target_gap;
        anim.reload_dim = target_dim;
    } else if dt > 0.0 {
        // Ease toward target gap & reload tint, snapping cleanly within sub-pixel thresholds
        // so stationary frames stop dirtying UI nodes.
        let k_gap = 1.0 - (-dt * 18.0).exp();
        anim.gap += (target_gap - anim.gap) * k_gap;
        if (target_gap - anim.gap).abs() <= UI_POS_EPS {
            anim.gap = target_gap;
        }
        let k_dim = 1.0 - (-dt * 16.0).exp();
        anim.reload_dim += (target_dim - anim.reload_dim) * k_dim;
        if (target_dim - anim.reload_dim).abs() <= UI_COLOR_EPS {
            anim.reload_dim = target_dim;
        }
    }

    let need_layout = !anim.initialized || (anim.gap - anim.applied_gap).abs() > UI_POS_EPS;
    let need_color = !anim.initialized || (anim.reload_dim - anim.applied_dim).abs() > UI_COLOR_EPS;
    if !need_layout && !need_color {
        return;
    }

    let line_color = WHITE.with_alpha(1.0 - 0.55 * anim.reload_dim);
    for (line, mut node, mut bg) in &mut lines {
        if need_layout {
            let horizontal = line.dir.x != 0.0;
            let (w, h) = if horizontal { (LINE_LEN, LINE_W) } else { (LINE_W, LINE_LEN) };
            // Line center sits gap + half length away from the screen center.
            let c = line.dir * (anim.gap + LINE_LEN * 0.5);
            set_node_rect_if_changed(&mut node, c.x - w * 0.5, c.y - h * 0.5, w, h);
        }
        if need_color {
            set_bg_if_changed(&mut bg, line_color);
        }
    }
    anim.applied_gap = anim.gap;
    anim.applied_dim = anim.reload_dim;
    anim.initialized = true;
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
    // Avoid dirtying `HitFlash` or hidden hit-marker nodes when no flash is running.
    if flash.remaining <= 0.0 {
        for mut vis in &mut root {
            set_visible(&mut vis, false);
        }
        return;
    }

    let dt = time.delta_secs();
    if dt > 0.0 {
        flash.remaining = (flash.remaining - dt).max(0.0);
    }
    let active = flash.remaining > 0.0 && ctx.has_local;
    for mut vis in &mut root {
        set_visible(&mut vis, active);
    }
    if !active {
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
        set_node_rect_if_changed(&mut node, c.x - len * 0.5, c.y - width * 0.5, len, width);
        set_bg_if_changed(&mut bg, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ui_dirty_helpers_respect_epsilon_thresholds() {
        assert!(!val_differs(px(10.0), 10.005, UI_POS_EPS));
        assert!(val_differs(px(10.0), 10.05, UI_POS_EPS));
        assert!(val_differs(Val::Auto, 0.0, UI_POS_EPS));

        let c = Color::srgba(0.96, 0.97, 0.98, 1.0);
        assert!(!color_differs(c, Color::srgba(0.96, 0.97, 0.98, 0.9995), UI_COLOR_EPS));
        assert!(color_differs(c, Color::srgba(0.96, 0.97, 0.98, 0.95), UI_COLOR_EPS));
    }

    #[test]
    fn settled_crosshair_scope_and_hit_marker_do_not_dirty_ui_nodes() {
        let mut world = World::new();
        world.insert_resource(Time::<()>::default());
        world.insert_resource(LocalView::default());
        world.insert_resource(HitFlash::default());
        world.insert_resource(ShotBloom::default());
        let mut ctx = HudCtx { has_local: true, state: sotd_shared::protocol::PlayerState::Alive, ..default() };
        ctx.loadout.slots[0] = Some(WeaponKind::Rifle);
        world.insert_resource(ctx);

        let mut startup = Schedule::default();
        startup.add_systems(spawn);
        startup.run(&mut world);

        let mut update = Schedule::default();
        update.add_systems((update_crosshair, update_hit_marker));

        // Frame 1 initializes the crosshair gap.
        world.resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(1.0 / 60.0));
        update.run(&mut world);

        // Frame 2 with unchanged weapon/aim must not dirty any CrosshairLine Node/BackgroundColor or HitArm.
        world.resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(1.0 / 60.0));
        update.run(&mut world);
        let tick = world.read_change_tick();
        for (node, bg) in world.query_filtered::<(Ref<Node>, Ref<BackgroundColor>), With<CrosshairLine>>().iter(&world) {
            assert_ne!(node.last_changed(), tick, "settled crosshair Node must not dirty");
            assert_ne!(bg.last_changed(), tick, "settled crosshair BackgroundColor must not dirty");
        }
        for (node, bg) in world.query_filtered::<(Ref<Node>, Ref<BackgroundColor>), With<HitArm>>().iter(&world) {
            assert_ne!(node.last_changed(), tick, "inactive hit marker Node must not dirty");
            assert_ne!(bg.last_changed(), tick, "inactive hit marker BackgroundColor must not dirty");
        }
        assert_ne!(world.resource_ref::<HitFlash>().last_changed(), tick, "inactive HitFlash must not dirty");
        assert_ne!(world.resource_ref::<ShotBloom>().last_changed(), tick, "settled ShotBloom must not dirty");

        // Switch to scoped Sniper and let fade-in settle.
        world.resource_mut::<HudCtx>().loadout.slots[0] = Some(WeaponKind::Sniper);
        world.resource_mut::<LocalView>().aiming = true;
        for _ in 0..30 {
            world.resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(1.0 / 60.0));
            update.run(&mut world);
        }
        // Once settled, scope BackgroundColor & BorderColor must not dirty.
        world.resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(1.0 / 60.0));
        update.run(&mut world);
        let tick = world.read_change_tick();
        for (bg, border) in world.query_filtered::<(Ref<BackgroundColor>, Ref<BorderColor>), With<ScopeOverlayRoot>>().iter(&world) {
            assert_ne!(bg.last_changed(), tick, "settled scope BackgroundColor must not dirty");
            assert_ne!(border.last_changed(), tick, "settled scope BorderColor must not dirty");
        }
    }
}
