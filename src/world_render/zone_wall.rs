//! The Shattering storm wall (open translucent cylinder) and the next-zone ground marker.

use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use sotd_shared::protocol::ZoneInfo;

use super::kit::RenderKit;

#[derive(Component)]
pub struct ZoneWall;

#[derive(Component)]
pub struct ZoneNext;

const WALL_Y: f32 = -2.0;
const WALL_HEIGHT: f32 = 150.0;
const NEXT_Y: f32 = 0.02;
const NEXT_HEIGHT: f32 = 0.7;

/// Exponential smoothing rate (1/s) for storm wall center & radius updates.
/// Averages out 30 Hz network replication steps and packet jitter into continuous motion.
const WALL_SMOOTH_RATE: f32 = 10.0;
/// Snap instead of smoothing when the zone teleports farther than this (e.g. match reset).
const WALL_SNAP_DIST: f32 = 25.0;
/// Snap when radius grows by more than this (storm only shrinks during active play).
const WALL_GROW_SNAP: f32 = 5.0;
/// Snap to exact target once within this delta during stationary/wait phases (meters).
const WALL_IDLE_CONVERGE_EPS: f32 = 2e-3;
/// Tighter convergence snap while `shrinking` is set so slow shrinks never step to packets.
const WALL_SHRINK_CONVERGE_EPS: f32 = 5e-4;
/// Minimum Transform delta (meters) required to trigger a `ZoneWall` Transform write.
const WALL_WRITE_EPS: f32 = 1e-4;
/// Minimum Transform delta (meters) required to trigger a `ZoneNext` Transform write.
const NEXT_WRITE_EPS: f32 = 1e-3;

const UV_SCROLL_SPEED: Vec2 = Vec2::new(0.02, -0.12);
/// Minimum UV offset delta required to mutate `kit.zone_wall` (silky at 240+ FPS, skips 0-dt/paused frames).
const UV_WRITE_EPS: f32 = 1e-4;

pub fn setup_zone(mut commands: Commands, kit: Res<RenderKit>) {
    commands.spawn((
        Name::new("ZoneWall"),
        ZoneWall,
        Mesh3d(kit.tube.clone()),
        MeshMaterial3d(kit.zone_wall.clone()),
        Transform::default(),
        Visibility::Hidden,
        NotShadowCaster,
        NotShadowReceiver,
    ));
    commands.spawn((
        Name::new("ZoneNext"),
        ZoneNext,
        Mesh3d(kit.tube.clone()),
        MeshMaterial3d(kit.zone_next.clone()),
        Transform::default(),
        Visibility::Hidden,
        NotShadowCaster,
        NotShadowReceiver,
    ));
}

#[allow(clippy::type_complexity)]
pub fn update_zone(
    time: Res<Time>,
    zone: Query<&ZoneInfo>,
    mut wall: Query<(&mut Transform, &mut Visibility), (With<ZoneWall>, Without<ZoneNext>)>,
    mut next: Query<(&mut Transform, &mut Visibility), (With<ZoneNext>, Without<ZoneWall>)>,
    kit: Res<RenderKit>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let dt = time.delta_secs().max(0.0);
    let z = zone.iter().next().copied();
    let wall_visible = z.is_some_and(|z| z.radius > 0.1 && z.radius.is_finite() && z.center.is_finite());

    if let Ok((mut tr, mut vis)) = wall.single_mut() {
        if let Some(z) = z.filter(|_| wall_visible) {
            // Read current rendered state via Deref so steady frames never mark Transform changed.
            let was_hidden = *vis == Visibility::Hidden;
            let cur_center = Vec2::new(tr.translation.x, tr.translation.z);
            let cur_radius = tr.scale.x;
            let uninitialized =
                (tr.translation.y - WALL_Y).abs() > WALL_WRITE_EPS || (tr.scale.y - WALL_HEIGHT).abs() > WALL_WRITE_EPS;

            let target_center = z.center;
            let target_radius = z.radius;
            let center_err_sq = cur_center.distance_squared(target_center);
            let radius_delta = target_radius - cur_radius;
            let radius_err = radius_delta.abs();
            let converge_eps = if z.shrinking { WALL_SHRINK_CONVERGE_EPS } else { WALL_IDLE_CONVERGE_EPS };

            let snap = was_hidden
                || uninitialized
                || radius_delta > WALL_GROW_SNAP
                || radius_err > WALL_SNAP_DIST
                || center_err_sq > WALL_SNAP_DIST * WALL_SNAP_DIST
                || (center_err_sq <= converge_eps * converge_eps && radius_err <= converge_eps);

            let (next_center, next_radius) = if snap {
                (target_center, target_radius)
            } else if dt > 0.0 {
                let alpha = 1.0 - (-dt * WALL_SMOOTH_RATE).exp();
                (cur_center.lerp(target_center, alpha), cur_radius + radius_delta * alpha)
            } else {
                (cur_center, cur_radius)
            };

            let target_pos = Vec3::new(next_center.x, WALL_Y, next_center.y);
            let target_scale = Vec3::new(next_radius, WALL_HEIGHT, next_radius);
            let write_eps_sq = WALL_WRITE_EPS * WALL_WRITE_EPS;
            if uninitialized
                || tr.translation.distance_squared(target_pos) > write_eps_sq
                || tr.scale.distance_squared(target_scale) > write_eps_sq
            {
                tr.translation = target_pos;
                tr.scale = target_scale;
            }
            vis.set_if_neq(Visibility::Inherited);
        } else {
            vis.set_if_neq(Visibility::Hidden);
        }
    }

    if let Ok((mut tr, mut vis)) = next.single_mut() {
        let next_visible = z.is_some_and(|z| {
            wall_visible
                && z.next_radius > 0.1
                && z.next_radius.is_finite()
                && z.next_center.is_finite()
                && (z.next_radius < z.radius - 0.5 || z.next_center.distance_squared(z.center) > 0.25)
        });
        if let Some(z) = z.filter(|_| next_visible) {
            let target_pos = Vec3::new(z.next_center.x, NEXT_Y, z.next_center.y);
            let target_scale = Vec3::new(z.next_radius, NEXT_HEIGHT, z.next_radius);
            let write_eps_sq = NEXT_WRITE_EPS * NEXT_WRITE_EPS;
            if tr.translation.distance_squared(target_pos) > write_eps_sq
                || tr.scale.distance_squared(target_scale) > write_eps_sq
            {
                tr.translation = target_pos;
                tr.scale = target_scale;
            }
            vis.set_if_neq(Visibility::Inherited);
        } else {
            vis.set_if_neq(Visibility::Hidden);
        }
    }

    // Scroll the storm streaks with wrapped [0, 1) UVs (preserves f32 precision on long sessions)
    // and inspect immutably first so hidden/paused frames never trigger `AssetEvent::Modified`.
    if wall_visible {
        let t = time.elapsed_secs_f64();
        let uv = Vec2::new(
            (t * f64::from(UV_SCROLL_SPEED.x)).rem_euclid(1.0) as f32,
            (t * f64::from(UV_SCROLL_SPEED.y)).rem_euclid(1.0) as f32,
        );
        let uv_dirty = mats.get(&kit.zone_wall).is_some_and(|m| {
            (m.uv_transform.translation.x - uv.x).abs() > UV_WRITE_EPS
                || (m.uv_transform.translation.y - uv.y).abs() > UV_WRITE_EPS
        });
        if uv_dirty && let Some(mut m) = mats.get_mut(&kit.zone_wall) {
            m.uv_transform = bevy::math::Affine2::from_translation(uv);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn test_app() -> App {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default());
        app.insert_resource(Assets::<Image>::default());
        app.insert_resource(Assets::<Mesh>::default());
        app.insert_resource(Assets::<StandardMaterial>::default());
        app.add_message::<AssetEvent<StandardMaterial>>();
        app.init_resource::<RenderKit>();
        app.add_systems(Startup, setup_zone);
        app.add_systems(Update, update_zone);
        app
    }

    fn advance_and_update(app: &mut App, dt_us: u64) {
        app.world_mut().resource_mut::<Time>().advance_by(Duration::from_micros(dt_us));
        app.update();
    }

    fn wall_transform(app: &mut App) -> Transform {
        let world = app.world_mut();
        *world.query_filtered::<&Transform, With<ZoneWall>>().single(world).unwrap()
    }

    #[test]
    fn storm_cylinder_and_next_ring_do_not_cast_or_receive_shadows() {
        let mut app = test_app();
        app.update();

        let world = app.world_mut();
        let mut wall_q = world.query_filtered::<(Has<NotShadowCaster>, Has<NotShadowReceiver>), With<ZoneWall>>();
        assert_eq!(wall_q.single(world).unwrap(), (true, true));

        let mut next_q = world.query_filtered::<(Has<NotShadowCaster>, Has<NotShadowReceiver>), With<ZoneNext>>();
        assert_eq!(next_q.single(world).unwrap(), (true, true));
    }

    #[test]
    fn stationary_zone_suppresses_transform_writes_and_hidden_skips_material_writes() {
        let mut app = test_app();
        // No ZoneInfo yet -> hidden; material should never be modified.
        app.update();
        let tick_hidden = app.world().read_change_tick();
        advance_and_update(&mut app, 16_667);
        assert!(!app.world().resource_ref::<Assets<StandardMaterial>>().last_changed().is_newer_than(tick_hidden, app.world().read_change_tick()));

        // Spawn active stationary wait-phase ZoneInfo -> snaps cleanly on first visible frame.
        app.world_mut().spawn(ZoneInfo {
            center: Vec2::new(15.0, -20.0),
            radius: 220.0,
            next_center: Vec2::new(30.0, 10.0),
            next_radius: 120.0,
            shrinking: false,
            ..default()
        });
        advance_and_update(&mut app, 16_667);
        let tr = wall_transform(&mut app);
        assert!((tr.translation - Vec3::new(15.0, WALL_Y, -20.0)).length() < 1e-4);
        assert!((tr.scale - Vec3::new(220.0, WALL_HEIGHT, 220.0)).length() < 1e-4);

        // Next frame with identical stationary ZoneInfo -> neither ZoneWall nor ZoneNext Transform changes.
        let tick_before = app.world().read_change_tick();
        advance_and_update(&mut app, 16_667);
        let world = app.world_mut();
        let now = world.read_change_tick();
        let mut wall_q = world.query_filtered::<Ref<Transform>, With<ZoneWall>>();
        assert!(!wall_q.single(world).unwrap().last_changed().is_newer_than(tick_before, now));
        let mut next_q = world.query_filtered::<Ref<Transform>, With<ZoneNext>>();
        assert!(!next_q.single(world).unwrap().last_changed().is_newer_than(tick_before, now));

        // Zero-dt (paused) frame -> storm UV material is also not re-written.
        let tick_paused = app.world().read_change_tick();
        advance_and_update(&mut app, 0);
        assert!(!app.world().resource_ref::<Assets<StandardMaterial>>().last_changed().is_newer_than(tick_paused, app.world().read_change_tick()));
    }

    #[test]
    fn shrinking_interpolates_smoothly_across_30hz_network_steps_and_snaps_on_reset() {
        let mut app = test_app();
        let zone_ent = app
            .world_mut()
            .spawn(ZoneInfo {
                center: Vec2::ZERO,
                radius: 220.0,
                next_center: Vec2::new(40.0, -30.0),
                next_radius: 120.0,
                shrinking: true,
                timer: 80.0,
                ..default()
            })
            .id();
        advance_and_update(&mut app, 8_333);

        // Simulate 30 Hz server packets while client renders at 120 FPS (4 render frames per packet).
        let mut prev_r = wall_transform(&mut app).scale.x;
        let mut prev_x = wall_transform(&mut app).translation.x;
        for step in 1..=10 {
            let f = step as f32 / 100.0;
            {
                let mut zi = app.world_mut().get_mut::<ZoneInfo>(zone_ent).unwrap();
                zi.center = Vec2::new(40.0 * f, -30.0 * f);
                zi.radius = 220.0 - 100.0 * f;
            }
            for _ in 0..4 {
                advance_and_update(&mut app, 8_333);
                let tr = wall_transform(&mut app);
                // Every single 120 FPS frame should progress smoothly (no 3-frame stalls, no sudden jumps).
                assert!(tr.scale.x < prev_r, "radius should decrease smoothly every frame");
                assert!(prev_r - tr.scale.x < 0.5, "radius should not snap abruptly to network step");
                assert!(tr.translation.x > prev_x, "center should glide smoothly every frame");
                prev_r = tr.scale.x;
                prev_x = tr.translation.x;
            }
        }

        // When shrinking stops, the wall smoothly settles to exact target and then stops mutating Transform.
        app.world_mut().get_mut::<ZoneInfo>(zone_ent).unwrap().shrinking = false;
        let target = *app.world().get::<ZoneInfo>(zone_ent).unwrap();
        for _ in 0..120 {
            advance_and_update(&mut app, 8_333);
        }
        let settled = wall_transform(&mut app);
        assert!((settled.scale.x - target.radius).abs() < 1e-4);
        assert!((Vec2::new(settled.translation.x, settled.translation.z) - target.center).length() < 1e-4);

        let tick_settled = app.world().read_change_tick();
        advance_and_update(&mut app, 8_333);
        let world = app.world_mut();
        let mut wall_q = world.query_filtered::<Ref<Transform>, With<ZoneWall>>();
        assert!(!wall_q.single(world).unwrap().last_changed().is_newer_than(tick_settled, world.read_change_tick()));

        // Match reset jumps radius back to 430 -> should snap immediately instead of slowly expanding.
        {
            let mut zi = app.world_mut().get_mut::<ZoneInfo>(zone_ent).unwrap();
            zi.center = Vec2::ZERO;
            zi.radius = 430.0;
            zi.shrinking = false;
        }
        advance_and_update(&mut app, 8_333);
        let reset_tr = wall_transform(&mut app);
        assert!((reset_tr.scale.x - 430.0).abs() < 1e-4);
        assert!((reset_tr.translation - Vec3::new(0.0, WALL_Y, 0.0)).length() < 1e-4);
    }

    #[test]
    fn storm_uv_scroll_stays_wrapped_in_unit_range_at_large_uptime() {
        let mut app = test_app();
        app.world_mut().spawn(ZoneInfo { center: Vec2::ZERO, radius: 100.0, ..default() });
        app.world_mut().resource_mut::<Time>().advance_by(Duration::from_secs(100_000));
        app.update();

        let kit = app.world().resource::<RenderKit>();
        let mat = app.world().resource::<Assets<StandardMaterial>>().get(&kit.zone_wall).unwrap();
        let t = mat.uv_transform.translation;
        assert!((0.0..1.0).contains(&t.x), "u out of [0, 1): {}", t.x);
        assert!((0.0..1.0).contains(&t.y), "v out of [0, 1): {}", t.y);
    }
}
