pub const DOWNED_HP: f32 = 100.0;
pub const BLEED_OUT_SECONDS: f32 = 20.0;
pub const BLEED_OUT_RATE: f32 = DOWNED_HP / BLEED_OUT_SECONDS;
pub const CRAWL_SPEED: f32 = 2.5;
pub const REVIVE_CHANNEL_SECONDS: f32 = 4.0;
pub const REVIVE_HP: f32 = 30.0;
pub const HEAL_CHANNEL_SECONDS: f32 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DownedDamage {
    pub remaining_hp: f32,
    pub applied: f32,
    pub eliminated: bool,
}

pub fn can_enter_downed(esports: bool, has_squad: bool, alive_squadmate: bool) -> bool {
    esports && has_squad && alive_squadmate
}

pub fn revive_channel_seconds(revives_used: u8) -> f32 {
    REVIVE_CHANNEL_SECONDS + revives_used as f32
}

pub fn bleed_out_seconds(remaining_hp: f32) -> f32 {
    remaining_hp.max(0.0) / BLEED_OUT_RATE
}

pub fn damage_downed_pool(hp: f32, damage: f32) -> DownedDamage {
    let hp = hp.max(0.0);
    let applied = damage.max(0.0).min(hp);
    let remaining_hp = (hp - damage.max(0.0)).max(0.0);
    DownedDamage { remaining_hp, applied, eliminated: remaining_hp <= 0.0 }
}

pub fn heal_channel_cancelled(took_damage: bool, fired: bool, sprinted: bool) -> bool {
    took_damage || fired || sprinted
}

pub fn revive_channel_cancelled(holding_interact: bool, in_range: bool) -> bool {
    !holding_interact || !in_range
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::esports::elimination_credits;

    #[test]
    fn downing_requires_esports_squadmate_alive() {
        assert!(can_enter_downed(true, true, true));
        assert!(!can_enter_downed(false, true, true));
        assert!(!can_enter_downed(true, false, true));
        assert!(!can_enter_downed(true, true, false));
    }

    #[test]
    fn bleed_out_pool_takes_twenty_seconds() {
        assert_eq!(bleed_out_seconds(DOWNED_HP), BLEED_OUT_SECONDS);
        assert_eq!(bleed_out_seconds(DOWNED_HP - BLEED_OUT_RATE * 2.0), 18.0);
        assert_eq!(bleed_out_seconds(0.0), 0.0);
    }

    #[test]
    fn revive_channels_escalate_per_player() {
        assert_eq!(revive_channel_seconds(0), 4.0);
        assert_eq!(revive_channel_seconds(1), 5.0);
        assert_eq!(revive_channel_seconds(2), 6.0);
    }

    #[test]
    fn channel_cancel_rules_differ_for_revives_and_heals() {
        assert!(!revive_channel_cancelled(true, true));
        assert!(revive_channel_cancelled(false, true));
        assert!(revive_channel_cancelled(true, false));
        assert!(!heal_channel_cancelled(false, false, false));
        assert!(heal_channel_cancelled(true, false, false));
        assert!(heal_channel_cancelled(false, true, false));
        assert!(heal_channel_cancelled(false, false, true));
    }

    #[test]
    fn downed_damage_is_credited_only_when_elimination_occurs() {
        let first = damage_downed_pool(DOWNED_HP, 35.0);
        assert!(!first.eliminated);
        assert_eq!(first.applied, 35.0);
        let first_credits = if first.eliminated { elimination_credits(7, &[(7, first.applied)], 1.0) } else { vec![] };
        assert!(first_credits.is_empty());

        let final_hit = damage_downed_pool(first.remaining_hp, 65.0);
        assert!(final_hit.eliminated);
        let credits = if final_hit.eliminated { elimination_credits(7, &[(7, first.applied + final_hit.applied)], 1.0) } else { vec![] };
        assert_eq!(credits.len(), 1);
        assert_eq!(credits[0].points, 1.0);
    }
}
