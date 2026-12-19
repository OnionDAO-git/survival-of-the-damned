use serde::{Deserialize, Serialize};

use crate::weapons::WeaponKind;

pub const SCENT_START_AT: f32 = 180.0;
pub const SCENT_WINDOW: f32 = 45.0;
pub const SCENT_DAMAGE_THRESHOLD: f32 = 50.0;
pub const SCENT_MOVEMENT_THRESHOLD: f32 = 15.0;
pub const SCENT_MOVEMENT_RESET_WINDOW: f32 = 10.0;
pub const SCENT_WARNING_AT: f32 = 45.0;
pub const SCENT_EXPOSED_AT: f32 = 75.0;
pub const SCENT_GLOBAL_AT: f32 = 105.0;
pub const SCENT_PING_INTERVAL: f32 = 15.0;
pub const SCENT_LOCAL_RADIUS: f32 = 120.0;
pub const SCENT_FUZZ_RADIUS: f32 = 15.0;
pub const SCENT_TIGHT_FUZZ_RADIUS: f32 = 5.0;
pub const NOISE_DURATION: f32 = 10.0;
pub const NOISE_REPLICATION_RANGE: f32 = 160.0;
pub const ECLIPSE_WARNING_AT: f32 = 8.0 * 60.0;
pub const ECLIPSE_NIGHT_AT: f32 = 9.0 * 60.0;
pub const ECLIPSE_TRANSITION_DURATION: f32 = 10.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExposureLevel {
    #[default]
    Hidden,
    Localized,
    Global,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum EclipsePhase {
    #[default]
    Clear,
    Warning,
    Night,
}

pub fn inactive_conditions(
    damage_dealt: f32,
    objective_recent: bool,
    centroid_displacement: f32,
    engagement_recent: bool,
    window_complete: bool,
) -> bool {
    window_complete
        && damage_dealt.is_finite()
        && damage_dealt < SCENT_DAMAGE_THRESHOLD
        && !objective_recent
        && centroid_displacement.is_finite()
        && centroid_displacement < SCENT_MOVEMENT_THRESHOLD
        && !engagement_recent
}

pub fn meaningful_movement(displacement: f32, elapsed: f32) -> bool {
    displacement.is_finite()
        && elapsed.is_finite()
        && displacement > SCENT_MOVEMENT_THRESHOLD
        && elapsed >= SCENT_MOVEMENT_RESET_WINDOW
}

pub fn exposure_level(inactive_for: f32, eclipse_night: bool) -> ExposureLevel {
    let scale = if eclipse_night { 0.5 } else { 1.0 };
    if inactive_for >= SCENT_GLOBAL_AT * scale {
        ExposureLevel::Global
    } else if inactive_for >= SCENT_EXPOSED_AT * scale {
        ExposureLevel::Localized
    } else {
        ExposureLevel::Hidden
    }
}

pub fn scent_warning_ready(inactive_for: f32, eclipse_night: bool) -> bool {
    inactive_for >= SCENT_WARNING_AT * if eclipse_night { 0.5 } else { 1.0 }
}

pub const fn noise_radius(weapon: WeaponKind) -> f32 {
    match weapon {
        WeaponKind::Sniper | WeaponKind::Shotgun => 60.0,
        WeaponKind::Pistol | WeaponKind::Rifle => 40.0,
        WeaponKind::Smg => 30.0,
    }
}

pub fn noise_is_alive(age: f32) -> bool {
    age.is_finite() && (0.0..NOISE_DURATION).contains(&age)
}

pub fn eclipse_phase(match_clock: f32) -> EclipsePhase {
    if match_clock >= ECLIPSE_NIGHT_AT {
        EclipsePhase::Night
    } else if match_clock >= ECLIPSE_WARNING_AT {
        EclipsePhase::Warning
    } else {
        EclipsePhase::Clear
    }
}

pub const fn endgame_started(zone_phase: u8, beacon_phase: u8) -> bool {
    zone_phase >= beacon_phase
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inactivity_requires_a_complete_quiet_window_and_all_three_signals() {
        assert!(!inactive_conditions(0.0, false, 0.0, false, false));
        assert!(inactive_conditions(49.99, false, 14.99, false, true));
        assert!(!inactive_conditions(50.0, false, 0.0, false, true));
        assert!(!inactive_conditions(0.0, true, 0.0, false, true));
        assert!(!inactive_conditions(0.0, false, 15.0, false, true));
        assert!(!inactive_conditions(0.0, false, 0.0, true, true));
    }

    #[test]
    fn movement_resets_only_after_ten_seconds_and_more_than_fifteen_units() {
        assert!(!meaningful_movement(15.0, 10.0));
        assert!(!meaningful_movement(15.01, 9.99));
        assert!(meaningful_movement(15.01, 10.0));
        assert!(meaningful_movement(15.01, 10.01));
    }

    #[test]
    fn escalation_boundaries_and_eclipse_halving_are_exact() {
        assert!(!scent_warning_ready(44.99, false));
        assert!(scent_warning_ready(45.0, false));
        assert_eq!(exposure_level(74.99, false), ExposureLevel::Hidden);
        assert_eq!(exposure_level(75.0, false), ExposureLevel::Localized);
        assert_eq!(exposure_level(104.99, false), ExposureLevel::Localized);
        assert_eq!(exposure_level(105.0, false), ExposureLevel::Global);
        assert!(!scent_warning_ready(22.49, true));
        assert!(scent_warning_ready(22.5, true));
        assert_eq!(exposure_level(37.49, true), ExposureLevel::Hidden);
        assert_eq!(exposure_level(37.5, true), ExposureLevel::Localized);
        assert_eq!(exposure_level(52.49, true), ExposureLevel::Localized);
        assert_eq!(exposure_level(52.5, true), ExposureLevel::Global);
    }

    #[test]
    fn noise_radius_and_decay_match_weapon_classes() {
        assert_eq!(noise_radius(WeaponKind::Sniper), 60.0);
        assert_eq!(noise_radius(WeaponKind::Shotgun), 60.0);
        assert_eq!(noise_radius(WeaponKind::Rifle), 40.0);
        assert_eq!(noise_radius(WeaponKind::Pistol), 40.0);
        assert_eq!(noise_radius(WeaponKind::Smg), 30.0);
        assert!(noise_is_alive(0.0));
        assert!(noise_is_alive(9.99));
        assert!(!noise_is_alive(10.0));
        assert!(!noise_is_alive(-0.1));
    }

    #[test]
    fn eclipse_messages_follow_scaled_clock_separately_from_endgame() {
        assert_eq!(eclipse_phase(479.99), EclipsePhase::Clear);
        assert_eq!(eclipse_phase(480.0), EclipsePhase::Warning);
        assert_eq!(eclipse_phase(540.0), EclipsePhase::Night);
        assert!(endgame_started(4, 4));
        assert!(!endgame_started(3, 4));
    }
}
