//! Deterministic shared simulation tests (map, movement, combat, zone).

use bevy::math::{Vec2, Vec3};
use sotd_shared::combat::{ray_shape, raycast_player, raycast_world};
use sotd_shared::consts::*;
use sotd_shared::map::*;
use sotd_shared::movement::*;
use sotd_shared::rng::SplitMix64;
use sotd_shared::zone::*;
use std::sync::OnceLock;

fn map42() -> &'static WorldMap {
    static M: OnceLock<WorldMap> = OnceLock::new();
    M.get_or_init(|| WorldMap::generate(42))
}

fn input_towards(from: Vec2, to: Vec2, sprint: bool) -> PlayerInput {
    let d = to - from;
    PlayerInput { move_dir: Vec2::new(0.0, 1.0), yaw: (-d.x).atan2(-d.y), sprint, ..Default::default() }
}

fn grounded(x: f32, z: f32) -> MoveState {
    MoveState { pos: Vec3::new(x, 0.0, z), vel_y: 0.0, grounded: true, ..Default::default() }
}

fn xz(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}

// ---------------- map ----------------

#[test]
fn map_is_deterministic_and_seed_dependent() {
    let a = WorldMap::generate(42);
    let b = WorldMap::generate(42);
    assert_eq!(a.obstacles, b.obstacles);
    assert_eq!(a.landmarks, b.landmarks);
    let c = WorldMap::generate(43);
    assert_ne!(a.obstacles, c.obstacles);
}

#[test]
fn map_layout_report_and_constraints() {
    let m = map42();
    let n = m.obstacles.len();
    println!("seed 42: {n} obstacles");
    for biome in [Biome::Loop, Biome::Forest, Biome::Snow, Biome::Desert, Biome::Wasteland] {
        let mut kinds: Vec<(String, usize)> = Vec::new();
        for o in m.obstacles.iter().filter(|o| o.biome == biome) {
            let k = format!("{:?}", o.kind);
            match kinds.iter_mut().find(|(n, _)| *n == k) {
                Some(e) => e.1 += 1,
                None => kinds.push((k, 1)),
            }
        }
        let total: usize = kinds.iter().map(|k| k.1).sum();
        println!("  {biome:?}: {total} {kinds:?}");
    }
    for l in &m.landmarks {
        println!("  landmark {:?} @ {:?} ({:?})", l.name, l.pos, l.biome);
    }
    assert!((1500..=3000).contains(&n), "obstacle count {n}");

    for o in &m.obstacles {
        let (mn, mx) = o.shape.footprint_aabb();
        assert!(mn.x >= -MAP_HALF + 1.0 && mn.y >= -MAP_HALF + 1.0, "{o:?}");
        assert!(mx.x <= MAP_HALF - 1.0 && mx.y <= MAP_HALF - 1.0, "{o:?}");
        if o.kind != ObstacleKind::Bridge {
            let (rmin, rmax) = o.shape.radial_range();
            assert!(rmax < RIVER_INNER || rmin > RIVER_OUTER, "obstacle in river: {o:?}");
        }
        if o.kind != ObstacleKind::Spire {
            assert!(o.shape.footprint_distance(Vec2::ZERO) >= PLAZA_RADIUS, "obstacle in plaza: {o:?}");
        }
        let (y0, y1) = o.shape.y_range();
        assert!(y1 > y0 && y0 >= 0.0);
    }
    assert_eq!(m.obstacles.iter().filter(|o| o.kind == ObstacleKind::Spire).count(), 1);
    for biome in [Biome::Loop, Biome::Forest, Biome::Snow, Biome::Desert, Biome::Wasteland] {
        assert!(m.landmarks.iter().any(|l| l.biome == biome), "no landmark in {biome:?}");
        assert!(m.landmarks.iter().all(|l| biome_at(l.pos) == l.biome));
    }
}

#[test]
fn map_counts_in_range_for_many_seeds() {
    for seed in 0..6u64 {
        let m = WorldMap::generate(seed * 7919 + 1);
        assert!((1500..=3000).contains(&m.obstacles.len()), "seed {seed}: {}", m.obstacles.len());
    }
}

#[test]
fn obstacles_near_has_no_duplicates_and_no_false_negatives() {
    let m = map42();
    let mut rng = SplitMix64::new(9);
    for _ in 0..500 {
        let c = Vec2::new(rng.range_f32(-300.0, 300.0), rng.range_f32(-300.0, 300.0));
        let r = rng.range_f32(0.1, 30.0);
        let near = m.obstacles_near(c, r);
        let mut sorted = near.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), near.len());
        for (i, o) in m.obstacles.iter().enumerate() {
            if o.shape.footprint_distance(c) < r {
                assert!(near.contains(&i));
            }
        }
    }
}

#[test]
fn bridges_lead_to_plaza() {
    let m = map42();
    for start in [Vec2::new(95.0, 0.0), Vec2::new(-95.0, 0.0), Vec2::new(0.0, 95.0), Vec2::new(0.0, -95.0)] {
        let mut s = grounded(start.x, start.y);
        let dt = 1.0 / 30.0;
        let mut reached = false;
        for _ in 0..(20 * 30) {
            let inp = input_towards(start, Vec2::ZERO, false);
            step_player(&mut s, &inp, dt, m);
            assert!(!in_river(xz(s.pos)));
            if xz(s.pos).length() < PLAZA_RADIUS {
                reached = true;
                break;
            }
        }
        assert!(reached, "from {start:?} stuck at {:?}", s.pos);
    }
}

#[test]
fn find_open_spot_is_clear() {
    let m = map42();
    let mut rng = SplitMix64::new(1234);
    for _ in 0..1000 {
        let p = m.find_open_spot(&mut rng, |_| true);
        assert!(p.x.abs() <= MAP_HALF - PLAYER_RADIUS && p.y.abs() <= MAP_HALF - PLAYER_RADIUS);
        assert!(!in_river(p));
        assert!(!river_blocks_circle(p, PLAYER_RADIUS));
        for i in m.obstacles_near(p, 5.0) {
            assert!(m.obstacles[i].shape.footprint_distance(p) > PLAYER_RADIUS, "{p:?} overlaps {:?}", m.obstacles[i]);
        }
        assert!(is_position_free(m, p, 0.0));
    }
    // Filtered.
    for _ in 0..100 {
        let p = m.find_open_spot(&mut rng, |p| p.length() > DROP_MIN_R && p.length() < DROP_MAX_R);
        assert!(p.length() > DROP_MIN_R && p.length() < DROP_MAX_R);
    }
}

#[test]
#[should_panic(expected = "find_open_spot")]
fn find_open_spot_panics_on_impossible_filter() {
    let m = map42();
    let mut rng = SplitMix64::new(1);
    m.find_open_spot(&mut rng, |_| false);
}

#[test]
fn det_trig_matches_std() {
    for i in -100..100 {
        let a = i as f32 * 0.173;
        let (s, c) = det_sin_cos(a);
        assert!((s - a.sin()).abs() < 1e-5 && (c - a.cos()).abs() < 1e-5);
    }
}

// ---------------- movement ----------------

fn test_map(obstacles: Vec<Obstacle>) -> WorldMap {
    WorldMap::from_obstacles(0, obstacles, Vec::new())
}

fn obstacle(shape: Shape) -> Obstacle {
    Obstacle { shape, kind: ObstacleKind::Wall, biome: Biome::Loop }
}

#[test]
fn walking_into_box_and_cylinder_never_penetrates() {
    let shapes = [
        Shape::Box { center: Vec3::new(10.0, 1.0, 0.3), half: Vec3::new(2.0, 1.0, 2.0) },
        Shape::Cylinder { center: Vec2::new(10.0, 0.2), radius: 1.0, height: 3.0 },
        // Thin wall: tunnelling check at sprint speed with dt = 0.1.
        Shape::Box { center: Vec3::new(10.0, 1.0, 0.0), half: Vec3::new(0.05, 1.0, 3.0) },
    ];
    for (k, shape) in shapes.into_iter().enumerate() {
        let m = test_map(vec![obstacle(shape)]);
        for dt in [1.0 / 30.0, 0.1] {
            let mut s = grounded(0.0, 0.0);
            let steps = (5.0 / dt) as usize;
            for i in 0..steps {
                let inp = PlayerInput { move_dir: Vec2::new(0.0, 1.0), yaw: -std::f32::consts::FRAC_PI_2, sprint: true, jump: i % 40 == 0, ..Default::default() };
                step_player(&mut s, &inp, dt, &m);
                assert!(shape.footprint_distance(xz(s.pos)) >= PLAYER_RADIUS - 1e-3, "{shape:?} penetrated at {:?}", s.pos);
                // The cylinder may be slid around; the thin wall must never be crossed.
                assert!(k != 2 || s.pos.x < 10.0, "tunnelled through {shape:?}: {:?}", s.pos);
            }
        }
    }
}

#[test]
fn sprint_and_walk_speed_in_open() {
    let m = test_map(Vec::new());
    let dt = 1.0 / 30.0;
    for (sprint, speed) in [(true, SPRINT_SPEED), (false, WALK_SPEED)] {
        let mut s = grounded(0.0, 0.0);
        // yaw = 0 faces -Z.
        let inp = PlayerInput { move_dir: Vec2::new(0.0, 1.0), sprint, ..Default::default() };
        // 30 warm-up ticks to finish accelerating, then exactly `speed` over the next second.
        for _ in 0..30 {
            step_player(&mut s, &inp, dt, &m);
        }
        assert!((s.vel_xz.length() - speed).abs() < 1e-3, "v={:?}", s.vel_xz);
        let z0 = s.pos.z;
        for _ in 0..30 {
            step_player(&mut s, &inp, dt, &m);
        }
        assert!((s.pos.z - z0 + speed).abs() < 1e-3, "{:?}", s.pos);
        assert!(s.pos.x.abs() < 1e-4);
    }
    // Sprint does not apply when strafing; diagonal is normalized.
    let mut s = grounded(0.0, 0.0);
    let inp = PlayerInput { move_dir: Vec2::new(1.0, 1.0), sprint: false, ..Default::default() };
    for _ in 0..60 {
        step_player(&mut s, &inp, dt, &m);
    }
    assert!((s.vel_xz.length() - WALK_SPEED).abs() < 1e-3);
    assert!(s.pos.x > 0.0 && s.pos.z < 0.0);
}

#[test]
fn river_blocks_off_bridge() {
    let m = map42();
    let dt = 1.0 / 30.0;
    let target = Vec2::new(76.0, 40.0);
    let dir = target.normalize();
    // From the Loop side right at the bank, sprinting into the river.
    for start in [Vec2::ZERO, dir * 68.0] {
        let mut s = grounded(start.x, start.y);
        for _ in 0..(10 * 30) {
            let inp = input_towards(xz(s.pos), target * 2.0, true);
            step_player(&mut s, &inp, dt, m);
            let p = xz(s.pos);
            assert!(!in_river(p), "entered river at {p:?}");
            assert!(p.length() <= RIVER_INNER - PLAYER_RADIUS + 1e-3, "{p:?}");
        }
    }
    // Same on an empty map (no buildings in the way).
    let e = test_map(Vec::new());
    let mut s = grounded(0.0, 0.0);
    for _ in 0..(30 * 30) {
        step_player(&mut s, &input_towards(Vec2::ZERO, target, true), dt, &e);
        assert!(!in_river(xz(s.pos)));
    }
    assert!((xz(s.pos).length() - (RIVER_INNER - PLAYER_RADIUS)).abs() < 1e-2, "{:?}", s.pos);
}

#[test]
fn bridge_crossing_works() {
    let m = map42();
    let dt = 1.0 / 30.0;
    let mut s = grounded(30.0, 0.0);
    for _ in 0..(15 * 30) {
        step_player(&mut s, &input_towards(Vec2::ZERO, Vec2::new(1.0, 0.0), false), dt, m);
        assert!(!in_river(xz(s.pos)));
    }
    assert!(s.pos.x > RIVER_OUTER + 5.0, "{:?}", s.pos);
    // Railings keep players on the deck.
    let mut s = grounded(76.0, 0.0);
    for _ in 0..(5 * 30) {
        step_player(&mut s, &PlayerInput { move_dir: Vec2::new(0.0, 1.0), sprint: true, ..Default::default() }, dt, m);
        assert!(!in_river(xz(s.pos)));
    }
    assert!(s.pos.z.abs() < BRIDGE_HALF_WIDTH, "{:?}", s.pos);
}

#[test]
fn jump_returns_to_ground() {
    let m = test_map(Vec::new());
    let mut s = grounded(0.0, 0.0);
    let dt = 1.0 / 30.0;
    step_player(&mut s, &PlayerInput { jump: true, ..Default::default() }, dt, &m);
    assert!(!s.grounded && s.pos.y > 0.0);
    let mut max_y: f32 = 0.0;
    for _ in 0..60 {
        step_player(&mut s, &PlayerInput::default(), dt, &m);
        max_y = max_y.max(s.pos.y);
    }
    assert!(s.grounded && s.pos.y == 0.0 && s.vel_y == 0.0);
    assert!(max_y > 0.7 && max_y < 1.0, "apex {max_y}");
}

#[test]
fn movement_is_deterministic() {
    let m = map42();
    let run = || {
        let mut s = grounded(120.0, 15.0);
        let mut rng = SplitMix64::new(77);
        let mut trace = Vec::new();
        for i in 0..300u32 {
            let inp = PlayerInput {
                seq: i,
                move_dir: Vec2::new(rng.range_f32(-1.0, 1.0), rng.range_f32(-1.0, 1.0)),
                yaw: rng.range_f32(-3.2, 3.2),
                pitch: 0.0,
                sprint: rng.chance(0.5),
                jump: rng.chance(0.05),
                interact: false,
                slide: rng.chance(0.1),
            };
            step_player(&mut s, &inp, rng.range_f32(0.01, 0.12), m);
            trace.push((s.pos.x.to_bits(), s.pos.y.to_bits(), s.pos.z.to_bits(), s.vel_y.to_bits(), s.grounded));
        }
        trace
    };
    assert_eq!(run(), run());
}

#[test]
fn random_walks_never_end_inside_obstacles() {
    let m = map42();
    let mut rng = SplitMix64::new(5);
    for _ in 0..40 {
        let p = m.find_open_spot(&mut rng, |_| true);
        let mut s = grounded(p.x, p.y);
        let yaw = rng.range_f32(-3.2, 3.2);
        for _ in 0..150 {
            let inp = PlayerInput { move_dir: Vec2::new(0.0, 1.0), yaw, sprint: true, ..Default::default() };
            step_player(&mut s, &inp, 1.0 / 30.0, m);
            assert!(!in_river(xz(s.pos)));
            if s.grounded {
                assert!(is_position_free(m, xz(s.pos), 0.0), "inside obstacle at {:?}", s.pos);
            }
        }
    }
}

#[test]
fn drop_lands_and_is_clear() {
    let m = map42();
    let mut rng = SplitMix64::new(3);
    for k in 0..60 {
        let p = Vec2::new(rng.range_f32(-299.0, 299.0), rng.range_f32(-299.0, 299.0));
        let mut s = MoveState { pos: Vec3::new(p.x, DROP_HEIGHT, p.y), vel_y: 0.0, grounded: false, ..Default::default() };
        let inp = PlayerInput { move_dir: Vec2::new(0.3, 1.0), yaw: k as f32, ..Default::default() };
        let mut landed = false;
        for _ in 0..(10 * 30) {
            if step_drop(&mut s, &inp, 1.0 / 30.0, m) {
                landed = true;
                break;
            }
            assert!(s.pos.x.abs() <= MAP_HALF && s.pos.z.abs() <= MAP_HALF);
        }
        assert!(landed);
        assert!(s.grounded && s.pos.y == 0.0);
        assert!(is_position_free(m, xz(s.pos), 0.0), "landed inside something at {:?}", s.pos);
    }
}

// ---------------- slide & acceleration ----------------

fn sprint_input() -> PlayerInput {
    PlayerInput { move_dir: Vec2::new(0.0, 1.0), sprint: true, ..Default::default() }
}

/// Runs `s` at full sprint (warm-up) so velocity is at sprint speed, facing -Z.
fn sprinting(mut s: MoveState, m: &WorldMap, ticks: usize) -> MoveState {
    let dt = TICK_DT;
    for _ in 0..ticks {
        step_player(&mut s, &sprint_input(), dt, m);
    }
    s
}

#[test]
fn slide_boosts_above_sprint_then_decays() {
    let m = test_map(Vec::new());
    let dt = TICK_DT;
    let mut s = sprinting(grounded(0.0, 200.0), &m, 30);
    assert!((s.vel_xz.length() - SPRINT_SPEED).abs() < 0.2, "warm-up v={}", s.vel_xz.length());

    // Held slide while sprinting forward: first tick starts the slide.
    let inp = PlayerInput { move_dir: Vec2::new(0.0, 1.0), sprint: true, slide: true, ..Default::default() };
    step_player(&mut s, &inp, dt, &m);
    assert!(s.slide_left > 0.0, "slide should be active");
    assert!(s.vel_xz.length() > SPRINT_SPEED + 1.0, "boost above sprint: v={}", s.vel_xz.length());
    assert!(s.slide_cd > SLIDE_DURATION, "cooldown running");

    // Speed decays monotonically while sliding, and the slide ends at/below sprint speed.
    let mut last = s.vel_xz.length();
    let mut ticks = 0;
    loop {
        step_player(&mut s, &inp, dt, &m);
        ticks += 1;
        let v = s.vel_xz.length();
        if s.slide_left > 0.0 {
            assert!(v < last + 1e-4, "decay: {last} -> {v}");
            assert!(v > SPRINT_SPEED - 0.5, "still fast while sliding: {v}");
        } else {
            break;
        }
        last = v;
        assert!(ticks < 120, "slide must be finite");
    }
    assert!(ticks as f32 * dt <= SLIDE_DURATION + dt, "slide lasted too long: {ticks}");
}

#[test]
fn no_slide_backward_idle_or_walking() {
    let m = test_map(Vec::new());
    let dt = TICK_DT;
    // Backward movement + slide: never slides.
    let mut s = sprinting(grounded(0.0, 200.0), &m, 30);
    for _ in 0..30 {
        step_player(&mut s, &PlayerInput { move_dir: Vec2::new(0.0, -1.0), sprint: true, slide: true, ..Default::default() }, dt, &m);
        assert_eq!(s.slide_left, 0.0, "backward slide must not start");
    }
    // Idle (no move input) + slide: never slides.
    let mut s = grounded(0.0, 200.0);
    for _ in 0..30 {
        step_player(&mut s, &PlayerInput { slide: true, ..Default::default() }, dt, &m);
        assert_eq!(s.slide_left, 0.0, "idle slide must not start");
        assert_eq!(s.slide_cd, 0.0);
    }
    // Walking (no sprint) + slide: never slides.
    let mut s = grounded(0.0, 200.0);
    for _ in 0..30 {
        step_player(&mut s, &PlayerInput { move_dir: Vec2::new(0.0, 1.0), slide: true, ..Default::default() }, dt, &m);
        assert_eq!(s.slide_left, 0.0, "walking slide must not start");
    }
    // Sprint-strafe (pure sideways) DOES slide per the sprint rules.
    let mut s = grounded(0.0, 200.0);
    let strafe = PlayerInput { move_dir: Vec2::new(1.0, 0.0), sprint: true, ..Default::default() };
    for _ in 0..30 {
        step_player(&mut s, &strafe, dt, &m);
    }
    let inp = PlayerInput { move_dir: Vec2::new(1.0, 0.0), sprint: true, slide: true, ..Default::default() };
    step_player(&mut s, &inp, dt, &m);
    assert!(s.slide_left > 0.0, "strafe-sprint slide should start");
}

#[test]
fn slide_cooldown_prevents_spam() {
    let m = test_map(Vec::new());
    let dt = TICK_DT;
    let mut s = sprinting(grounded(0.0, 200.0), &m, 30);
    let inp = PlayerInput { move_dir: Vec2::new(0.0, 1.0), sprint: true, slide: true, ..Default::default() };
    // Start + finish a slide (held input the whole time).
    step_player(&mut s, &inp, dt, &m);
    assert!(s.slide_left > 0.0);
    let mut t = 0.0;
    while s.slide_left > 0.0 {
        step_player(&mut s, &inp, dt, &m);
        t += dt;
        assert!(t < SLIDE_DURATION + dt * 2.0, "first slide never ended");
    }
    t = 0.0;
    // Keep holding slide through the inactive cooldown, not just the first slide.
    while s.slide_left == 0.0 {
        step_player(&mut s, &inp, dt, &m);
        t += dt;
        assert!(t < SLIDE_DURATION + SLIDE_COOLDOWN + 2.0, "second slide never started");
    }
    // Cooldown: second slide cannot start before SLIDE_COOLDOWN elapsed after the first ended.
    assert!(t >= SLIDE_COOLDOWN - dt, "re-slid too early: t={t}");
}

#[test]
fn slide_jump_out_preserves_momentum() {
    let m = test_map(Vec::new());
    let dt = TICK_DT;
    let mut s = sprinting(grounded(0.0, 200.0), &m, 30);
    let inp = PlayerInput { move_dir: Vec2::new(0.0, 1.0), sprint: true, slide: true, ..Default::default() };
    step_player(&mut s, &inp, dt, &m);
    assert!(s.slide_left > 0.0);
    let v_before = s.vel_xz.length();
    // Jump out of the slide: slide ends, airborne keeps horizontal momentum.
    let jump = PlayerInput { move_dir: Vec2::new(0.0, 1.0), sprint: true, slide: true, jump: true, ..Default::default() };
    step_player(&mut s, &jump, dt, &m);
    assert!(!s.grounded);
    assert_eq!(s.slide_left, 0.0, "jump ends the slide");
    assert!(s.vel_xz.length() > SPRINT_SPEED + 0.5, "momentum kept: {} (was {v_before})", s.vel_xz.length());
}

#[test]
fn slide_limited_steering() {
    let m = test_map(Vec::new());
    let dt = TICK_DT;
    // Sprint forward (-Z), then slide while holding a hard right strafe.
    let mut s = sprinting(grounded(0.0, 200.0), &m, 30);
    let inp = PlayerInput { move_dir: Vec2::new(1.0, 0.0), sprint: true, slide: true, ..Default::default() };
    step_player(&mut s, &inp, dt, &m);
    assert!(s.slide_left > 0.0);
    let start_z = s.pos.z;
    let mut x_first = f32::NAN;
    for i in 0..10 {
        step_player(&mut s, &inp, dt, &m);
        if i == 0 {
            x_first = s.pos.x;
        }
    }
    // Limited steering: after ~0.37s of sliding, direction rotated by at most
    // SLIDE_STEER_RATE * t (~35 deg), so forward progress still dominates.
    let fwd = start_z - s.pos.z;
    let side = s.pos.x - x_first;
    assert!(fwd > side, "steering too strong: fwd {fwd} side {side}");
    assert!(side > 0.01, "steering should curve at least somewhat");
}

#[test]
fn slide_collision_stays_robust_and_deterministic() {
    // Sliding into a wall: no penetration, no tunnelling, deterministic.
    let shape = Shape::Box { center: Vec3::new(0.0, 1.0, 150.0), half: Vec3::new(4.0, 1.0, 1.0) };
    let run = || {
        let m = test_map(vec![obstacle(shape)]);
        let dt = TICK_DT;
        let mut s = sprinting(grounded(0.0, 200.0), &m, 30);
        let inp = PlayerInput { move_dir: Vec2::new(0.0, 1.0), sprint: true, slide: true, ..Default::default() };
        for _ in 0..90 {
            step_player(&mut s, &inp, dt, &m);
        }
        s
    };
    let a = run();
    let b = run();
    assert_eq!(a.pos, b.pos);
    assert_eq!(a.vel_xz, b.vel_xz);
    assert!(shape.footprint_distance(xz(a.pos)) >= PLAYER_RADIUS - 1e-3, "penetrated: {:?}", a.pos);
    assert!(a.pos.z > 151.0, "tunnelled through wall: {:?}", a.pos);
    // The wall killed the velocity into it — the player is slow at the wall.
    assert!(a.vel_xz.length() < SPRINT_SPEED, "v={}", a.vel_xz.length());
}

#[test]
fn acceleration_is_fast_and_stopping_is_fast() {
    let m = test_map(Vec::new());
    let dt = TICK_DT;
    // From standstill to ~full sprint within a quarter second.
    let mut s = grounded(0.0, 200.0);
    let inp = sprint_input();
    let mut reached = usize::MAX;
    for i in 0..30 {
        step_player(&mut s, &inp, dt, &m);
        if s.vel_xz.length() >= SPRINT_SPEED - 1e-3 {
            reached = i;
            break;
        }
    }
    assert!(reached < 8, "sprint reached after {} ticks", reached + 1);
    // Walk accelerates even faster (lower target speed).
    let mut s = grounded(0.0, 200.0);
    for i in 0..30 {
        step_player(&mut s, &PlayerInput { move_dir: Vec2::new(0.0, 1.0), ..Default::default() }, dt, &m);
        if s.vel_xz.length() >= WALK_SPEED - 1e-3 {
            assert!(i < 5, "walk reached after {} ticks", i + 1);
            break;
        }
    }
    // Stopping: from full sprint, no input, near-zero velocity within a quarter second.
    let mut s = sprinting(grounded(0.0, 200.0), &m, 30);
    let idle = PlayerInput::default();
    let mut stopped = usize::MAX;
    for i in 0..30 {
        step_player(&mut s, &idle, dt, &m);
        if s.vel_xz.length() < 0.5 {
            stopped = i;
            break;
        }
    }
    assert!(stopped < 8, "stopped after {} ticks (v={})", stopped + 1, s.vel_xz.length());
    // Speed caps hold: sprint input never exceeds sprint cap in open ground.
    let mut s = sprinting(grounded(0.0, 200.0), &m, 60);
    assert!(s.vel_xz.length() <= SPRINT_SPEED + 1e-3);
    let walk = PlayerInput { move_dir: Vec2::new(0.0, 1.0), ..Default::default() };
    for _ in 0..30 {
        step_player(&mut s, &walk, dt, &m);
    }
    assert!((s.vel_xz.length() - WALK_SPEED).abs() < 1e-2, "walk cap v={}", s.vel_xz.length());
}

#[test]
fn movement_determinism_with_slide_and_accel() {
    let m = map42();
    let run = || {
        let mut s = grounded(120.0, 15.0);
        let mut rng = SplitMix64::new(99);
        let mut trace = Vec::new();
        for i in 0..400u32 {
            let inp = PlayerInput {
                seq: i,
                move_dir: Vec2::new(rng.range_f32(-1.0, 1.0), rng.range_f32(-1.0, 1.0)),
                yaw: rng.range_f32(-3.2, 3.2),
                pitch: 0.0,
                sprint: rng.chance(0.6),
                jump: rng.chance(0.05),
                interact: false,
                slide: rng.chance(0.4),
            };
            step_player(&mut s, &inp, TICK_DT, m);
            trace.push((
                s.pos.x.to_bits(),
                s.pos.z.to_bits(),
                s.vel_xz.x.to_bits(),
                s.vel_xz.y.to_bits(),
                s.slide_left.to_bits(),
                s.slide_cd.to_bits(),
            ));
        }
        trace
    };
    assert_eq!(run(), run());
}

// ---------------- combat ----------------

fn brute_raycast(m: &WorldMap, o: Vec3, d: Vec3, max: f32) -> Option<f32> {
    let mut best: Option<f32> = None;
    let mut take = |t: f32| {
        if t >= 0.0 && t <= max && best.is_none_or(|b| t < b) {
            best = Some(t);
        }
    };
    if d.y < 0.0 {
        take(-o.y / d.y);
    }
    for (p, v) in [(o.x, d.x), (o.z, d.z)] {
        if v > 0.0 {
            take((MAP_HALF - p) / v);
        } else if v < 0.0 {
            take((-MAP_HALF - p) / v);
        }
    }
    for ob in &m.obstacles {
        if let Some(t) = ray_shape(&ob.shape, o, d) {
            take(t);
        }
    }
    best
}

#[test]
fn raycast_known_box_and_cylinder() {
    let m = test_map(vec![
        obstacle(Shape::Box { center: Vec3::new(100.0, 2.0, 105.0), half: Vec3::new(3.0, 3.0, 3.0) }),
        obstacle(Shape::Cylinder { center: Vec2::new(-50.0, 0.0), radius: 1.5, height: 10.0 }),
    ]);
    // Long diagonal ray crossing many cells.
    let o = Vec3::new(-250.0, 2.0, -250.0);
    let d = Vec3::new(1.0, 0.0, 1.0).normalize();
    let h = raycast_world(&m, o, d, 600.0).expect("hit box");
    let expected = (102.0f32 + 250.0) * std::f32::consts::SQRT_2;
    assert!((h.dist - expected).abs() < 1e-3, "{} vs {expected}", h.dist);
    assert!((h.point.z - 102.0).abs() < 1e-3);
    // Short max_dist misses.
    assert!(raycast_world(&m, o, d, 400.0).is_none());

    // Cylinder side.
    let o = Vec3::new(0.0, 5.0, 0.0);
    let h = raycast_world(&m, o, Vec3::NEG_X, 300.0).unwrap();
    assert!((h.dist - 48.5).abs() < 1e-3, "{}", h.dist);
    // Cylinder top cap from above.
    let h = raycast_world(&m, Vec3::new(-50.0, 30.0, 0.5), Vec3::NEG_Y, 100.0).unwrap();
    assert!((h.dist - 20.0).abs() < 1e-3);
    // Ground hit for a downward ray.
    let d = Vec3::new(0.0, -1.0, 1.0).normalize();
    let h = raycast_world(&m, Vec3::new(0.0, 10.0, 0.0), d, 100.0).unwrap();
    assert!((h.dist - 10.0 * std::f32::consts::SQRT_2).abs() < 1e-3);
    assert!(h.point.y.abs() < 1e-4);
    // Upward ray misses everything; wall hit when long enough.
    assert!(raycast_world(&m, Vec3::new(0.0, 1.0, 0.0), Vec3::Y, 1000.0).is_none());
    assert!(raycast_world(&m, Vec3::new(0.0, 1.0, 0.0), Vec3::Z, 250.0).is_none());
    let h = raycast_world(&m, Vec3::new(0.0, 1.0, 0.0), Vec3::Z, 1000.0).unwrap();
    assert!((h.dist - MAP_HALF).abs() < 1e-3);
}

#[test]
fn raycast_grid_matches_brute_force() {
    let m = map42();
    let mut rng = SplitMix64::new(2024);
    for _ in 0..3000 {
        let o = Vec3::new(rng.range_f32(-299.0, 299.0), rng.range_f32(0.5, 40.0), rng.range_f32(-299.0, 299.0));
        let d = Vec3::new(rng.range_f32(-1.0, 1.0), rng.range_f32(-0.3, 0.3), rng.range_f32(-1.0, 1.0)).normalize();
        let a = raycast_world(m, o, d, 300.0).map(|h| h.dist);
        let b = brute_raycast(m, o, d, 300.0);
        match (a, b) {
            (Some(a), Some(b)) => assert!((a - b).abs() < 1e-3, "{o:?} {d:?}: {a} vs {b}"),
            (None, None) => {}
            _ => panic!("{o:?} {d:?}: {a:?} vs {b:?}"),
        }
    }
}

#[test]
fn raycast_player_body_and_head() {
    let p = Vec3::new(10.0, 0.0, 0.0);
    let (t, head) = raycast_player(Vec3::new(0.0, 1.0, 0.0), Vec3::X, 100.0, p).unwrap();
    assert!((t - (10.0 - PLAYER_HIT_RADIUS)).abs() < 1e-4 && !head);
    let (_, head) = raycast_player(Vec3::new(0.0, 1.7, 0.0), Vec3::X, 100.0, p).unwrap();
    assert!(head);
    assert!(raycast_player(Vec3::new(0.0, 1.0, 0.0), Vec3::X, 5.0, p).is_none());
    assert!(raycast_player(Vec3::new(0.0, 1.0, 0.0), Vec3::Z, 100.0, p).is_none());
    assert!(raycast_player(Vec3::new(0.0, 2.0, 0.0), Vec3::X, 100.0, p).is_none());
    // Top cap from above -> headshot.
    let (t, head) = raycast_player(Vec3::new(10.0, 5.0, 0.0), Vec3::NEG_Y, 100.0, p).unwrap();
    assert!((t - (5.0 - PLAYER_HEIGHT)).abs() < 1e-4 && head);
}

#[test]
fn raycast_performance() {
    let m = map42();
    let mut rng = SplitMix64::new(99);
    let start = std::time::Instant::now();
    let mut hits = 0;
    for _ in 0..10_000 {
        let o = Vec3::new(rng.range_f32(-290.0, 290.0), rng.range_f32(0.5, 3.0), rng.range_f32(-290.0, 290.0));
        let d = Vec3::new(rng.range_f32(-1.0, 1.0), rng.range_f32(-0.05, 0.05), rng.range_f32(-1.0, 1.0)).normalize();
        if raycast_world(m, o, d, 300.0).is_some() {
            hits += 1;
        }
    }
    let el = start.elapsed();
    println!("10k raycasts: {el:?} ({hits} hits)");
    assert!(el.as_secs_f32() < 2.0, "{el:?}");
}

// ---------------- zone ----------------

#[test]
fn zone_shrinks_correctly_for_many_seeds() {
    for seed in 0..50u64 {
        let mut z = ZoneState::new(seed);
        assert_eq!(z.center, Vec2::ZERO);
        assert_eq!(z.radius, ZONE_START_RADIUS);
        assert!(!z.shrinking && z.timer == ZONE_PHASES[0].wait);
        let mut targets = vec![(z.center, z.radius), (z.next_center, z.next_radius)];
        let mut last_r = z.radius;
        let mut t = 0.0;
        while !z.finished() {
            z.tick(0.5);
            t += 0.5;
            assert!(t < 2000.0);
            assert!(z.radius <= last_r + 1e-4, "seed {seed}: radius grew {last_r} -> {}", z.radius);
            last_r = z.radius;
            if (z.next_center, z.next_radius) != *targets.last().unwrap() && !z.finished() {
                targets.push((z.next_center, z.next_radius));
            }
        }
        assert_eq!(z.radius, 0.0);
        assert!(!z.shrinking && z.timer == 0.0);
        assert_eq!(z.dps, ZONE_PHASES[ZONE_PHASES.len() - 1].dps);
        assert_eq!(targets.len(), ZONE_PHASES.len() + 1);
        for w in targets.windows(2) {
            let ((pc, pr), (c, r)) = (w[0], w[1]);
            assert!(pc.distance(c) + r <= pr + 1e-3, "seed {seed}: ({c:?},{r}) not inside ({pc:?},{pr})");
        }
        for &(c, r) in &targets {
            if r >= LOOP_RADIUS {
                assert!(c.length() + LOOP_RADIUS <= r + 1e-3, "seed {seed}: {c:?} {r} misses the Loop");
            } else {
                assert!(c.length() + r <= LOOP_RADIUS + 1e-3, "seed {seed}: {c:?} {r} outside the Loop");
            }
        }
    }
}

#[test]
fn zone_large_dt_carries_over_and_is_deterministic() {
    let mut a = ZoneState::new(7);
    let mut b = ZoneState::new(7);
    a.tick(120.0 + 95.0 + 10.0);
    for _ in 0..450 {
        b.tick(0.5);
    }
    assert_eq!(a.phase, 1);
    assert_eq!(b.phase, 1);
    assert!(!a.shrinking && (a.timer - 80.0).abs() < 1e-3);
    assert_eq!(a.center, b.center);
    assert_eq!(a.next_center, b.next_center);
    assert!((a.radius - 220.0).abs() < 1e-4);
    // Mid-shrink lerp.
    let mut c = ZoneState::new(7);
    let (c0, r0, c1, r1) = (c.center, c.radius, c.next_center, c.next_radius);
    c.tick(120.0 + 95.0 * 0.5);
    assert!(c.shrinking);
    assert!((c.radius - (r0 + r1) * 0.5).abs() < 1e-3);
    assert!(c.center.distance((c0 + c1) * 0.5) < 1e-3);
    // Finish in one huge tick.
    let mut d = ZoneState::new(7);
    d.tick(10_000.0);
    assert!(d.finished() && d.radius == 0.0);
}
