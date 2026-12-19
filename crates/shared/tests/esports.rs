//! Deterministic esports rules tests.

use std::collections::HashSet;

use bevy::math::Vec2;
use sotd_shared::esports::*;
use sotd_shared::{consts, map, zone};

fn assert_vec2_close(a: Vec2, b: Vec2) {
    assert!(a.distance(b) < 1e-3, "{a:?} != {b:?}");
}

fn assert_zone_eq(a: &EsportsZoneState, b: &EsportsZoneState) {
    assert_eq!(a.center, b.center);
    assert_eq!(a.radius, b.radius);
    assert_eq!(a.next_center, b.next_center);
    assert_eq!(a.next_radius, b.next_radius);
    assert_eq!(a.phase, b.phase);
    assert_eq!(a.timer, b.timer);
    assert_eq!(a.shrinking, b.shrinking);
    assert_eq!(a.dps, b.dps);
    assert_eq!(a.final_arena, b.final_arena);
    assert_eq!(a.final_center, b.final_center);
}

fn total_credit(credits: &[PointCredit]) -> f32 {
    credits.iter().map(|c| c.points).sum()
}

#[test]
fn game_mode_is_explicit_and_standard_is_default() {
    assert_eq!(GameMode::default(), GameMode::Standard);
    assert_ne!(GameMode::Standard, GameMode::Esports);
    assert!(GameMode::Esports.is_esports());
    assert!(!GameMode::Standard.is_esports());
    assert_eq!(GameMode::Standard.name(), "Standard");
    assert_eq!(GameMode::Esports.name(), "Esports");
}

#[test]
fn final_arenas_have_canonical_centers_names_and_indices() {
    assert_eq!(FinalArena::Loop.center(), Vec2::ZERO);
    assert_eq!(FinalArena::Forest.center(), Vec2::new(-180.0, 40.0));
    assert_eq!(FinalArena::Snow.center(), Vec2::new(40.0, -200.0));
    assert_eq!(FinalArena::Desert.center(), Vec2::new(-45.0, 205.0));
    assert_eq!(FinalArena::Wasteland.center(), Vec2::new(200.0, -50.0));

    assert_eq!(map::biome_at(FinalArena::Loop.center()), map::Biome::Loop);
    assert_eq!(map::biome_at(FinalArena::Forest.center()), map::Biome::Forest);
    assert_eq!(map::biome_at(FinalArena::Snow.center()), map::Biome::Snow);
    assert_eq!(map::biome_at(FinalArena::Desert.center()), map::Biome::Desert);
    assert_eq!(map::biome_at(FinalArena::Wasteland.center()), map::Biome::Wasteland);

    assert_eq!(FinalArena::Loop.display_name(), "Crown Spire");
    assert_eq!(FinalArena::Forest.display_name(), "Sunken Doric Temple");
    assert_eq!(FinalArena::Snow.display_name(), "Arctic Radome Array");
    assert_eq!(FinalArena::Desert.display_name(), "Great Pyramid");
    assert_eq!(FinalArena::Wasteland.display_name(), "Sector-4 Fallout Bunker");

    let mut names = HashSet::new();
    for arena in FinalArena::ALL {
        assert!(arena.display_name().len() > arena.short_name().len());
        assert!(names.insert(arena.display_name()));
        assert_eq!(FinalArena::from_index(arena.index()), Some(arena));
        assert_eq!(arena.to_string(), arena.display_name());
    }
    assert_eq!(FinalArena::from_index(5), None);
}

#[test]
fn final_arena_seed_selection_is_deterministic_and_covers_all_arenas() {
    for seed in [0, 1, 42, u64::MAX] {
        assert_eq!(FinalArena::from_seed(seed), FinalArena::from_seed(seed));
        assert_eq!(final_arena_for_seed(seed), FinalArena::from_seed(seed));
    }
    let seen: HashSet<_> = (0..100u64).map(FinalArena::from_seed).collect();
    assert_eq!(seen.len(), FinalArena::ALL.len());
}

#[test]
fn squad_constants_describe_sixteen_trios() {
    assert_eq!(ESPORTS_SQUADS, 16);
    assert_eq!(ESPORTS_SQUAD_SIZE, 3);
    assert_eq!(ESPORTS_PLAYERS, 48);
    assert_eq!(ESPORTS_SQUADS * ESPORTS_SQUAD_SIZE, ESPORTS_PLAYERS);
}

#[test]
fn gate_positions_are_cardinal_indexed_from_positive_x() {
    let r = SQUAD_GATE_RADIUS;
    assert_eq!(r, 96.0);
    assert_vec2_close(gate_position(0, 1), Vec2::new(r, 0.0));
    assert_vec2_close(gate_position(4, 1), Vec2::new(0.0, r));
    assert_vec2_close(gate_position(8, 1), Vec2::new(-r, 0.0));
    assert_vec2_close(gate_position(12, 1), Vec2::new(0.0, -r));
    assert_vec2_close(tribute_gate_pos(0), Vec2::new(r, 0.0));
    assert_vec2_close(tribute_gate_pos(16), Vec2::new(r, 0.0));
}

#[test]
fn gate_positions_ring_the_river_and_space_members_deterministically() {
    assert!(SQUAD_GATE_RADIUS > consts::RIVER_OUTER);
    for squad in 0..ESPORTS_SQUADS {
        let mut members = Vec::new();
        for member in 0..ESPORTS_SQUAD_SIZE {
            let p = gate_position(squad, member);
            assert!(p.is_finite());
            assert!((p.length() - SQUAD_GATE_RADIUS).abs() < 1e-3, "{p:?} length {}", p.length());
            assert_eq!(p, gate_position(squad, member));
            members.push(p);
        }
        assert!((members[0].distance(members[1]) - SQUAD_MEMBER_SPACING).abs() < 1e-2);
        assert!((members[1].distance(members[2]) - SQUAD_MEMBER_SPACING).abs() < 1e-2);
    }

    for a in 0..ESPORTS_SQUADS {
        for b in (a + 1)..ESPORTS_SQUADS {
            assert!(gate_position(a, 2).distance(gate_position(b, 0)) > 20.0);
        }
    }
    assert_eq!(checked_gate_position(16, 0), None);
    assert_eq!(checked_gate_position(0, 3), None);
}

#[test]
fn squad_assignment_is_consecutive_trios_and_invertible() {
    assert_eq!(squad_assignment(0), SquadAssignment { squad: 0, member: 0 });
    assert_eq!(squad_assignment(1), SquadAssignment { squad: 0, member: 1 });
    assert_eq!(squad_assignment(2), SquadAssignment { squad: 0, member: 2 });
    assert_eq!(squad_assignment(3), SquadAssignment { squad: 1, member: 0 });
    assert_eq!(squad_assignment(47), SquadAssignment { squad: 15, member: 2 });

    let mut seen = HashSet::new();
    for player in 0..ESPORTS_PLAYERS {
        let assignment = squad_assignment(player);
        assert!(seen.insert((assignment.squad, assignment.member)));
        assert_eq!(assignment.player_index(), player);
        assert_eq!(squad_player_index(assignment.squad as usize, assignment.member as usize), player);
        assert_eq!(assignment.gate_position(), gate_position(assignment.squad as usize, assignment.member as usize));
    }
    assert_eq!(seen.len(), ESPORTS_PLAYERS);
    assert_eq!(checked_squad_assignment(48), None);
    assert_eq!(SQUAD_COUNT, ESPORTS_SQUADS);
    assert_eq!(SQUAD_SIZE, ESPORTS_SQUAD_SIZE);
    assert_eq!(MAX_ESPORTS_PLAYERS, ESPORTS_PLAYERS);
    assert_eq!(squad_for_join_index(47), 15);
    assert_eq!(squad_for_join_index(48), 0);
}

#[test]
fn placement_table_and_helper_are_exact() {
    assert_eq!(PLACEMENT_POINTS, [12.0, 9.0, 7.0, 5.0, 4.0, 3.0, 2.0, 1.0]);
    for (i, &points) in PLACEMENT_POINTS.iter().enumerate() {
        assert_eq!(placement_points(i as u8 + 1), points);
    }
    assert_eq!(placement_points(0), 0.0);
    assert_eq!(placement_points(9), 0.0);
    assert_eq!(placement_points(16), 0.0);
}

#[test]
fn damage_credit_shares_are_normalized_aggregated_and_order_independent() {
    assert!((ELIMINATOR_CREDIT_SHARE + DAMAGE_CREDIT_SHARE - 1.0).abs() < 1e-6);
    let a = [(3, 20.0), (1, 40.0), (3, 20.0)];
    let b = [(1, 40.0), (3, 20.0), (3, 20.0)];
    let shares_a = damage_credit_shares(&a);
    let shares_b = damage_credit_shares(&b);
    assert_eq!(shares_a, shares_b);
    assert_eq!(shares_a.len(), 2);
    assert!((shares_a.iter().find(|c| c.client_id == 1).unwrap().points - 0.5).abs() < 1e-6);
    assert!((shares_a.iter().find(|c| c.client_id == 3).unwrap().points - 0.5).abs() < 1e-6);
    assert!((total_credit(&shares_a) - 1.0).abs() < 1e-6);

    let varied = [
        (3, 1.0e8),
        (1, 0.33333334),
        (3, 0.125),
        (2, 17.25),
        (3, 1.5),
        (1, 3.75),
        (3, 8192.0),
        (2, 0.0625),
    ];
    let mut reversed = varied;
    reversed.reverse();
    assert_eq!(damage_credit_shares(&varied), damage_credit_shares(&reversed));
    assert!(damage_credit_shares(&[(1, 0.0), (2, -1.0), (3, f32::NAN)]).is_empty());
}

#[test]
fn elimination_credit_split_conserves_points_and_credit_damage() {
    assert!((elimination_credit(1.0, true) - 1.0).abs() < 1e-6);
    assert!((elimination_credit(0.5, true) - 0.65).abs() < 1e-6);
    assert!((elimination_credit(0.5, false) - 0.35).abs() < 1e-6);
    assert_eq!(elimination_credit(f32::NAN, true), ELIMINATOR_CREDIT_SHARE);

    let solo = elimination_credits(7, &[(7, 100.0)], 1.0);
    assert_eq!(solo.len(), 1);
    assert_eq!(solo[0].client_id, 7);
    assert!((solo[0].points - 1.0).abs() < 1e-6);

    let split = elimination_credits(7, &[(7, 50.0), (9, 50.0)], 1.0);
    assert_eq!(split.len(), 2);
    assert!((split.iter().find(|c| c.client_id == 7).unwrap().points - 0.65).abs() < 1e-6);
    assert!((split.iter().find(|c| c.client_id == 9).unwrap().points - 0.35).abs() < 1e-6);
    assert!((total_credit(&split) - 1.0).abs() < 1e-6);

    let scaled = elimination_credits(7, &[(7, 25.0), (9, 75.0)], 4.0);
    assert!((total_credit(&scaled) - 4.0).abs() < 1e-5);
    assert!((scaled.iter().find(|c| c.client_id == 9).unwrap().points - 2.1).abs() < 1e-5);
}

#[test]
fn elimination_credit_handles_duplicates_invalid_damage_and_determinism() {
    let damage = [(8, 30.0), (2, 20.0), (8, 10.0)];
    let a = elimination_credits(8, &damage, 2.0);
    let b = elimination_credits(8, &damage, 2.0);
    assert_eq!(a, b);
    assert!((total_credit(&a) - 2.0).abs() < 1e-5);

    let fallback = elimination_credits(8, &[(1, 0.0), (2, f32::NAN)], 1.0);
    assert_eq!(fallback.len(), 1);
    assert!((fallback[0].points - 1.0).abs() < 1e-6);
    assert!(elimination_credits(8, &damage, 0.0).is_empty());
    assert!(elimination_credits(8, &damage, f32::NAN).is_empty());
}

#[test]
fn objective_constants_events_and_tally_score_correctly() {
    assert_eq!(RELAY_COUNT, 4);
    assert_eq!(RELAY_UNLOCK_AT, 120.0);
    assert_eq!(RELAY_EXTRACT_CHANNEL, 5.0);
    assert_eq!(RELAY_DEPOSIT_CHANNEL, 4.0);
    assert_eq!(RELAY_HANDOFF_CHANNEL, 2.0);
    assert_eq!(BEACON_PHASE, 4);
    assert_eq!(BEACON_CONTROL_TARGET, 20.0);
    assert_eq!(DAMAGE_CREDIT_WINDOW, 12.0);
    assert_eq!(DAMAGE_CREDIT_ZONE_GRACE, 5.0);
    assert_eq!(OBJECTIVE_EXTRACT_POINTS, 1.0);
    assert_eq!(OBJECTIVE_DEPOSIT_POINTS, 3.0);
    assert_eq!(OBJECTIVE_STEAL_BONUS_POINTS, 1.0);
    assert_eq!(OBJECTIVE_BEACON_POINTS, 2.0);
    assert_eq!(CROWN_POINT_THRESHOLD, 60.0);
    assert_eq!(relay_extract_points(), 1.0);
    assert_eq!(relay_deposit_points(), 3.0);
    assert_eq!(relay_steal_bonus(), 1.0);
    assert_eq!(beacon_points(), 2.0);

    assert_eq!(objective_event_points(ObjectiveEvent::Extract), 1.0);
    assert_eq!(objective_event_points(ObjectiveEvent::Deposit { stolen: false }), 3.0);
    assert_eq!(objective_event_points(ObjectiveEvent::Deposit { stolen: true }), 4.0);
    assert_eq!(objective_event_points(ObjectiveEvent::Beacon), 2.0);

    let mut tally = ObjectiveTally::default();
    for event in [
        ObjectiveEvent::Extract,
        ObjectiveEvent::Extract,
        ObjectiveEvent::Deposit { stolen: false },
        ObjectiveEvent::Deposit { stolen: true },
        ObjectiveEvent::Beacon,
    ] {
        tally.record(event);
    }
    assert_eq!(tally, ObjectiveTally { extracts: 2, deposits: 2, steal_bonuses: 1, beacons: 1 });
    assert_eq!(tally.points(), 11.0);
}

#[test]
fn relay_core_snapshot_tracks_status_and_stolen_deposit_bonus() {
    let mut core = RelayCoreSnapshot::new(2, FinalArena::Snow, Vec2::new(0.0, -190.0));
    assert_eq!(core.status, RelayCoreStatus::Vault);
    assert_eq!(core.extractor_squad, None);
    assert_eq!(core.deposit_points_for(4), OBJECTIVE_DEPOSIT_POINTS);

    core.extractor_squad = Some(4);
    assert_eq!(core.steal_bonus_for(4), 0.0);
    assert_eq!(core.deposit_points_for(4), 3.0);
    assert_eq!(core.steal_bonus_for(7), OBJECTIVE_STEAL_BONUS_POINTS);
    assert_eq!(core.deposit_points_for(7), 4.0);

    core.status = RelayCoreStatus::Carried { carrier: 99, squad: 7 };
    assert_eq!(core.status, RelayCoreStatus::Carried { carrier: 99, squad: 7 });
    core.status = RelayCoreStatus::Dropped { squad: 7 };
    assert_eq!(core.status, RelayCoreStatus::Dropped { squad: 7 });
    core.status = RelayCoreStatus::Deposited { squad: 7 };
    assert_eq!(core.status, RelayCoreStatus::Deposited { squad: 7 });
}

#[test]
fn scoring_helpers_combine_placement_eliminations_and_objectives() {
    let objectives = ObjectiveTally { extracts: 2, deposits: 1, steal_bonuses: 1, beacons: 2 };
    assert_eq!(objectives.points(), 10.0);
    assert_eq!(match_points(1, 38.0, objectives), 60.0);
    assert!(crown_eligible(60.0));
    assert!(!crown_eligible(59.999));

    let score = SquadScore { squad: 3, placement_points: 12.0, elimination_points: 38.0, objectives };
    assert_eq!(score.objective_points(), 10.0);
    assert_eq!(score.total_points(), 60.0);
    assert!(score.crown_eligible());
    assert_eq!(round_score(12.34), 12.3);
    assert_eq!(add_score(0.0, 0.35), 0.35);
    assert_eq!(add_score(59.9, 0.1), 60.0);
    assert_eq!(add_score(f32::NAN, 1.0), 1.0);
    assert_eq!(round_score(f32::NAN), 0.0);
}

#[test]
fn esports_zone_phase_table_is_exact() {
    let expected = [
        (120.0, 75.0, 250.0, 1.25),
        (100.0, 65.0, 150.0, 2.5),
        (90.0, 60.0, 80.0, 5.0),
        (75.0, 50.0, 35.0, 7.5),
        (60.0, 45.0, 0.0, 10.0),
    ];
    assert_eq!(ESPORTS_ZONE_PHASES.len(), expected.len());
    for (phase, expected) in ESPORTS_ZONE_PHASES.iter().zip(expected) {
        assert_eq!((phase.wait, phase.shrink, phase.end_radius, phase.dps), expected);
    }
    assert_eq!(ESPORTS_ZONE_START_RADIUS, zone::ZONE_START_RADIUS);
}

#[test]
fn esports_zone_initial_state_and_info_mirror_zone_semantics() {
    let z = EsportsZoneState::new(FinalArena::Wasteland);
    assert_eq!(z.final_center, FinalArena::Wasteland.center());
    assert_eq!(z.center, Vec2::ZERO);
    assert_eq!(z.radius, ESPORTS_ZONE_START_RADIUS);
    assert_eq!(z.next_center, zone_center_for_radius(FinalArena::Wasteland, 250.0));
    assert_eq!(z.next_radius, 250.0);
    assert_eq!(z.phase, 0);
    assert_eq!(z.timer, 120.0);
    assert!(!z.shrinking);
    assert_eq!(z.dps, 1.25);
    assert!(!z.finished());
    assert!(!z.is_outside(Vec2::ZERO));
    assert!(z.is_outside(Vec2::new(431.0, 0.0)));

    let info = z.info();
    assert_eq!(info.center, z.center);
    assert_eq!(info.radius, z.radius);
    assert_eq!(info.next_center, z.next_center);
    assert_eq!(info.next_radius, z.next_radius);
    assert_eq!(info.phase, z.phase);
    assert_eq!(info.timer, z.timer);
    assert_eq!(info.shrinking, z.shrinking);
    assert_eq!(info.dps, z.dps);
}

#[test]
fn zone_center_path_is_nested_and_monotonic_toward_each_arena() {
    for arena in FinalArena::ALL {
        let target = arena.center();
        assert_vec2_close(zone_center_for_radius(arena, ESPORTS_ZONE_START_RADIUS), Vec2::ZERO);
        assert_eq!(zone_center_for_radius(arena, 0.0), target);
        let mut previous_distance = target.length();
        let mut previous = (Vec2::ZERO, ESPORTS_ZONE_START_RADIUS);
        for radius in [250.0, 150.0, 80.0, 35.0, 0.0] {
            let center = zone_center_for_radius(arena, radius);
            assert!(previous.0.distance(center) + radius <= previous.1 + 1e-3, "{arena:?} r{radius}");
            let distance = center.distance(target);
            assert!(distance <= previous_distance + 1e-3, "{arena:?} moved away at r{radius}");
            previous_distance = distance;
            previous = (center, radius);
        }
    }
}

#[test]
fn esports_zone_tick_matches_standard_wait_boundary_and_midshrink_lerp() {
    let mut z = EsportsZoneState::new(FinalArena::Snow);
    z.tick(120.0);
    assert!(z.shrinking);
    assert_eq!(z.phase, 0);
    assert_eq!(z.timer, 75.0);
    assert_eq!(z.center, Vec2::ZERO);
    assert_eq!(z.radius, ESPORTS_ZONE_START_RADIUS);

    let target = z.next_center;
    z.tick(37.5);
    assert!(z.shrinking);
    assert!((z.timer - 37.5).abs() < 1e-4);
    assert!((z.radius - 340.0).abs() < 1e-3);
    assert_vec2_close(z.center, target * 0.5);
}

#[test]
fn esports_zone_large_dt_carries_over_and_is_deterministic() {
    let mut a = EsportsZoneState::new(FinalArena::Forest);
    let mut b = EsportsZoneState::new(FinalArena::Forest);
    a.tick(120.0 + 75.0 + 10.0);
    for _ in 0..410 {
        b.tick(0.5);
    }
    assert_eq!(a.phase, 1);
    assert_eq!(b.phase, 1);
    assert!(!a.shrinking);
    assert!((a.timer - 90.0).abs() < 1e-3);
    assert_eq!(a.radius, 250.0);
    assert_zone_eq(&a, &b);

    let mut c = EsportsZoneState::new(FinalArena::Forest);
    c.tick(137.25);
    let mut d = EsportsZoneState::new(FinalArena::Forest);
    d.tick(137.25);
    assert_zone_eq(&c, &d);
}

#[test]
fn esports_zone_progresses_to_selected_final_arena_for_all_arenas() {
    for arena in FinalArena::ALL {
        let mut z = EsportsZoneState::new(arena);
        let target = arena.center();
        let mut last_target_distance = z.center.distance(target);
        let mut previous = (z.center, z.radius);
        for phase in ESPORTS_ZONE_PHASES {
            assert!(previous.0.distance(z.next_center) + z.next_radius <= previous.1 + 1e-3);
            z.tick(phase.wait + phase.shrink);
            assert_eq!(z.radius, phase.end_radius);
            assert_vec2_close(z.center, zone_center_for_radius(arena, phase.end_radius));
            let target_distance = z.center.distance(target);
            assert!(target_distance <= last_target_distance + 1e-3);
            last_target_distance = target_distance;
            previous = (z.center, z.radius);
        }
        assert!(z.finished());
        assert_eq!(z.center, target);
        assert_eq!(z.next_center, target);
        assert_eq!(z.radius, 0.0);
        assert_eq!(z.next_radius, 0.0);
        assert!(!z.shrinking);
        assert_eq!(z.timer, 0.0);
        assert_eq!(z.dps, 10.0);
    }
}

#[test]
fn esports_zone_can_follow_generated_landmark_center() {
    let center = Vec2::new(-42.0, 198.0);
    let mut z = EsportsZoneState::with_center(FinalArena::Desert, center);
    assert_eq!(z.final_arena, FinalArena::Desert);
    assert_eq!(z.final_center, center);
    assert_eq!(z.next_center, zone_center_toward(center, 250.0));
    assert_eq!(zone_center_toward(center, 0.0), center);

    z.tick(10_000.0);
    assert!(z.finished());
    assert_eq!(z.center, center);
    assert_eq!(z.next_center, center);
    assert_eq!(z.radius, 0.0);
}

#[test]
fn esports_zone_finish_in_one_huge_tick_and_invalid_dt_is_ignored() {
    let mut z = EsportsZoneState::new(FinalArena::Desert);
    let before = z.clone();
    z.tick(0.0);
    z.tick(-1.0);
    z.tick(f32::NAN);
    z.tick(f32::INFINITY);
    assert_zone_eq(&z, &before);

    z.tick(10_000.0);
    assert!(z.finished());
    assert_eq!(z.center, FinalArena::Desert.center());
    assert_eq!(z.radius, 0.0);
    assert_eq!(z.dps, 10.0);
}

#[test]
fn esports_zone_stage_transitions_match_standard_zone_shape() {
    let mut esports = EsportsZoneState::new(FinalArena::Loop);
    let mut standard = sotd_shared::zone::ZoneState::new(7);

    esports.tick(120.0);
    standard.tick(120.0);
    assert!(esports.shrinking && standard.shrinking);
    assert_eq!(esports.phase, standard.phase);
    assert_eq!(esports.timer, 75.0);
    assert_eq!(standard.timer, 95.0);

    esports.tick(75.0);
    standard.tick(95.0);
    assert_eq!(esports.phase, standard.phase);
    assert!(!esports.shrinking && !standard.shrinking);
    assert_eq!(esports.timer, 100.0);
    assert_eq!(standard.timer, 90.0);
    assert_eq!(esports.dps, standard.dps);
}

#[test]
fn esports_zone_seeded_constructor_is_deterministic() {
    for seed in [0, 9, 42, u64::MAX] {
        let a = EsportsZoneState::from_seed(seed);
        let b = EsportsZoneState::from_seed(seed);
        assert_zone_eq(&a, &b);
        assert_eq!(a.final_arena, FinalArena::from_seed(seed));
    }
}

#[test]
fn replication_friendly_types_implement_serde() {
    fn assert_serde<T: serde::Serialize + for<'de> serde::Deserialize<'de> + Clone + Send + Sync + 'static>() {}
    assert_serde::<GameMode>();
    assert_serde::<FinalArena>();
    assert_serde::<SquadAssignment>();
    assert_serde::<PointCredit>();
    assert_serde::<ObjectiveEvent>();
    assert_serde::<ObjectiveTally>();
    assert_serde::<RelayCoreStatus>();
    assert_serde::<RelayCoreSnapshot>();
    assert_serde::<SquadScore>();
    assert_serde::<EsportsZoneState>();
}
