use sotd_shared::power::{
    ANNOUNCEMENT_LEAD, POWER_PADS, PowerPadState, PowerPadTransition, PowerWeaponKind, tick_pad,
};
use sotd_shared::weapons::WeaponKind;

#[test]
fn power_pad_schedule_is_fixed_and_mapped_to_each_weapon() {
    assert_eq!(
        POWER_PADS.map(|pad| (pad.kind, pad.first_spawn, pad.respawn)),
        [
            (PowerWeaponKind::HeavyShotgun, 120.0, Some(150.0)),
            (PowerWeaponKind::RailSniper, 210.0, Some(180.0)),
            (PowerWeaponKind::RocketLauncher, 300.0, None),
        ]
    );
    assert_eq!(PowerWeaponKind::ALL.map(PowerWeaponKind::pad_id), [0, 1, 2]);
}

#[test]
fn pad_announcement_happens_once_fifteen_seconds_before_availability() {
    let first = POWER_PADS[0].first_spawn;
    let early = tick_pad(
        PowerPadState::Waiting,
        first,
        first - ANNOUNCEMENT_LEAD - 0.01,
    );
    assert_eq!(early.state, PowerPadState::Waiting);
    assert_eq!(early.transition, PowerPadTransition::None);

    let announced = tick_pad(PowerPadState::Waiting, first, first - ANNOUNCEMENT_LEAD);
    assert_eq!(announced.state, PowerPadState::Announced);
    assert_eq!(announced.time_remaining, ANNOUNCEMENT_LEAD);
    assert_eq!(announced.transition, PowerPadTransition::Announced);

    let still_announced = tick_pad(PowerPadState::Announced, first, first - 1.0);
    assert_eq!(still_announced.state, PowerPadState::Announced);
    assert_eq!(still_announced.transition, PowerPadTransition::None);

    let available = tick_pad(PowerPadState::Announced, first, first);
    assert_eq!(available.state, PowerPadState::Available);
    assert_eq!(available.transition, PowerPadTransition::Available);
    assert_eq!(
        tick_pad(PowerPadState::Available, first, first + 1.0).transition,
        PowerPadTransition::None
    );
}

#[test]
fn cooldown_pads_announce_again_and_exhausted_rocket_never_returns() {
    let cooldown = tick_pad(PowerPadState::Cooldown, 250.0, 236.0);
    assert_eq!(cooldown.state, PowerPadState::Announced);
    assert_eq!(cooldown.transition, PowerPadTransition::Announced);
    assert_eq!(
        tick_pad(PowerPadState::Exhausted, 0.0, 1_000.0).state,
        PowerPadState::Exhausted
    );
}

#[test]
fn power_weapon_esports_stats_match_the_competitive_spec() {
    let heavy = WeaponKind::HeavyShotgun.esports_stats();
    assert_eq!(heavy.damage, 9.0);
    assert_eq!(heavy.pellets, 9);
    assert_eq!(heavy.fire_interval, 0.95);
    assert_eq!(heavy.range, 30.0);

    let rail = WeaponKind::RailSniper.esports_stats();
    assert_eq!(rail.damage, 110.0);
    assert_eq!(rail.mag, 3);
    assert_eq!(rail.fire_interval, 1.8);
    assert_eq!(WeaponKind::RailSniper.headshot_multiplier(), 1.6);

    let rocket = WeaponKind::RocketLauncher.esports_stats();
    assert_eq!(rocket.damage, 130.0);
    assert_eq!(rocket.mag, 4);
    assert_eq!(rocket.fire_interval, 1.8);
}

#[test]
fn power_weapons_are_not_in_standard_random_loot() {
    assert_eq!(WeaponKind::ALL.len(), 5);
    assert!(
        WeaponKind::ALL
            .iter()
            .all(|weapon| !weapon.is_power_weapon())
    );
    assert!(WeaponKind::HeavyShotgun.is_power_weapon());
    assert!(WeaponKind::RailSniper.is_power_weapon());
    assert!(WeaponKind::RocketLauncher.is_power_weapon());
}
