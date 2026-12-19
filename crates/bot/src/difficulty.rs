//! Bot combat difficulty profiles: engagement range, reaction time, aim error, and fire
//! cadence. Pure data + a small target-tracking state machine so the behavior is unit
//! testable without a bevy world.

use sotd_shared::rng::SplitMix64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Difficulty {
    Easy,
    Medium,
    Hard,
    /// Per-bot mix resolved by bot index: idx % 3 -> easy, medium, hard.
    Mixed,
}

impl Difficulty {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "easy" => Some(Self::Easy),
            "medium" => Some(Self::Medium),
            "hard" => Some(Self::Hard),
            "mixed" => Some(Self::Mixed),
            _ => None,
        }
    }

    /// Resolve `Mixed` to a concrete difficulty by bot index; concrete difficulties pass through.
    pub fn resolve(self, idx: usize) -> Self {
        if self == Self::Mixed {
            match idx % 3 {
                0 => Self::Easy,
                1 => Self::Medium,
                _ => Self::Hard,
            }
        } else {
            self
        }
    }

    /// Combat tuning for a concrete difficulty. `Mixed` resolves to Medium as a fallback;
    /// callers should `resolve` first.
    pub fn profile(self) -> Profile {
        match self {
            Self::Easy => Profile { range: 35.0, reaction: 0.65, error: 0.085, cadence: 2.4 },
            Self::Medium | Self::Mixed => Profile { range: 48.0, reaction: 0.30, error: 0.038, cadence: 1.7 },
            Self::Hard => Profile { range: 60.0, reaction: 0.0, error: 0.0, cadence: 1.3 },
        }
    }
}

/// Combat tuning row: engagement range (meters), reaction delay before the first shot
/// (seconds), max signed yaw error (radians), fire interval multiplier.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Profile {
    pub range: f32,
    pub reaction: f32,
    pub error: f32,
    pub cadence: f32,
}

/// Per-bot aim state for the currently engaged target. The reaction clock and aim error
/// reset whenever the target changes (including target loss); the error is resampled only
/// on target switch and after each shot, never per frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Engagement {
    pub target: Option<u64>,
    pub since: f32,
    pub error: f32,
}

impl Engagement {
    /// Track the visible target for this tick. On any change — new target, switch, or loss
    /// (`None`) — the reaction clock restarts at `now`. On acquisition or switch, a fresh
    /// signed yaw error is sampled uniformly in ±`max_error`; on loss (`None`), `error`
    /// resets to `0.0` without consuming RNG. A non-positive `max_error` (Hard) is exact
    /// and consumes no RNG.
    pub fn track(&mut self, target: Option<u64>, now: f32, max_error: f32, rng: &mut SplitMix64) {
        if target != self.target {
            self.target = target;
            self.since = now;
            if target.is_some() {
                self.resample(max_error, rng);
            } else {
                self.error = 0.0;
            }
        }
    }

    /// True once the reaction delay has elapsed for the current target.
    /// Compares `now >= self.since + reaction` rather than `now - self.since >= reaction`
    /// so exact boundary timestamps like `1.0 + 0.30` don't lose 1 ULP to subtraction
    /// cancellation in f32.
    pub fn ready(&self, now: f32, reaction: f32) -> bool {
        self.target.is_some() && now >= self.since + reaction
    }

    /// Sample a fresh uniform signed yaw error in ±`max_error`. Exact (and RNG-free) when
    /// `max_error` is non-positive (or NaN).
    pub fn resample(&mut self, max_error: f32, rng: &mut SplitMix64) {
        self.error = if max_error > 0.0 { rng.range_f32(-max_error, max_error) } else { 0.0 };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixed_resolves_in_easy_medium_hard_order() {
        assert_eq!(Difficulty::Mixed.resolve(0), Difficulty::Easy);
        assert_eq!(Difficulty::Mixed.resolve(1), Difficulty::Medium);
        assert_eq!(Difficulty::Mixed.resolve(2), Difficulty::Hard);
        assert_eq!(Difficulty::Mixed.resolve(3), Difficulty::Easy);
        assert_eq!(Difficulty::Mixed.resolve(4), Difficulty::Medium);
        assert_eq!(Difficulty::Mixed.resolve(5), Difficulty::Hard);
    }

    #[test]
    fn concrete_difficulties_pass_through_resolve() {
        for d in [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard] {
            for idx in 0..6 {
                assert_eq!(d.resolve(idx), d);
            }
        }
    }

    #[test]
    fn profiles_scale_monotonically_and_mixed_falls_back_to_medium() {
        let easy = Difficulty::Easy.profile();
        let med = Difficulty::Medium.profile();
        let hard = Difficulty::Hard.profile();
        assert_eq!(Difficulty::Mixed.profile(), med);
        assert!(easy.range < med.range && med.range < hard.range);
        assert!(easy.reaction > med.reaction && med.reaction > hard.reaction);
        assert!(easy.error > med.error && med.error > hard.error);
        assert!(easy.cadence > med.cadence && med.cadence > hard.cadence);
    }

    #[test]
    fn parse_accepts_exact_names_only() {
        assert_eq!(Difficulty::parse("easy"), Some(Difficulty::Easy));
        assert_eq!(Difficulty::parse("medium"), Some(Difficulty::Medium));
        assert_eq!(Difficulty::parse("hard"), Some(Difficulty::Hard));
        assert_eq!(Difficulty::parse("mixed"), Some(Difficulty::Mixed));
        assert_eq!(Difficulty::parse("Easy"), None);
        assert_eq!(Difficulty::parse(""), None);
    }

    #[test]
    fn reaction_resets_on_target_switch() {
        let p = Difficulty::Medium.profile();
        let mut rng = SplitMix64::new(7);
        let mut eng = Engagement::default();
        eng.track(Some(1), 0.0, p.error, &mut rng);
        assert!(!eng.ready(0.1, p.reaction));
        assert!(eng.ready(0.3, p.reaction));
        // Switching targets at t=1.0 restarts the clock.
        eng.track(Some(2), 1.0, p.error, &mut rng);
        assert_eq!(eng.since, 1.0);
        assert!(!eng.ready(1.2, p.reaction));
        assert!(!eng.ready(1.299, p.reaction));
        assert!(eng.ready(1.0 + p.reaction, p.reaction));
        assert!(eng.ready(1.31, p.reaction));
    }

    #[test]
    fn reaction_resets_on_target_loss() {
        let p = Difficulty::Medium.profile();
        let mut rng = SplitMix64::new(7);
        let mut eng = Engagement::default();
        eng.track(Some(1), 0.0, p.error, &mut rng);
        assert!(eng.ready(0.3, p.reaction));
        let rng_before_loss = rng.clone();
        eng.track(None, 1.0, p.error, &mut rng);
        assert_eq!(eng.target, None);
        assert_eq!(eng.error, 0.0);
        assert!(!eng.ready(5.0, p.reaction));
        // Losing a target must not consume RNG.
        let (mut a, mut b) = (rng_before_loss, rng.clone());
        assert_eq!(a.next_u64(), b.next_u64());
        // Reacquiring restarts the clock again.
        eng.track(Some(1), 2.0, p.error, &mut rng);
        assert_eq!(eng.since, 2.0);
        assert!(!eng.ready(2.2, p.reaction));
        assert!(eng.ready(2.0 + p.reaction, p.reaction));
    }

    #[test]
    fn no_reset_while_target_is_unchanged() {
        let p = Difficulty::Easy.profile();
        let mut rng = SplitMix64::new(7);
        let mut eng = Engagement::default();
        eng.track(Some(1), 0.0, p.error, &mut rng);
        let err = eng.error;
        eng.track(Some(1), 0.5, p.error, &mut rng);
        assert_eq!(eng.since, 0.0);
        assert_eq!(eng.error, err);
    }

    #[test]
    fn hard_is_instant_and_exact_and_rng_free() {
        let p = Difficulty::Hard.profile();
        assert_eq!(p.reaction, 0.0);
        assert_eq!(p.error, 0.0);
        let mut rng = SplitMix64::new(42);
        let before = rng.clone();
        let mut eng = Engagement::default();
        eng.track(Some(9), 3.0, p.error, &mut rng);
        assert!(eng.ready(3.0, p.reaction), "hard engages with zero reaction delay");
        assert!(!eng.ready(2.9, p.reaction), "clock earlier than since is never ready");
        assert_eq!(eng.error, 0.0);
        eng.resample(p.error, &mut rng);
        assert_eq!(eng.error, 0.0);
        // Cloning the pre-track rng and stepping both must agree: track consumed nothing.
        let mut a = before;
        let mut b = rng;
        assert_eq!(a.next_u64(), b.next_u64());
    }

    #[test]
    fn sampled_errors_are_bounded_by_profile() {
        for d in [Difficulty::Easy, Difficulty::Medium] {
            let p = d.profile();
            let mut rng = SplitMix64::new(1);
            let mut eng = Engagement::default();
            let mut saw_nonzero = false;
            for i in 0..200u64 {
                // Force a resample each round by alternating targets.
                eng.track(Some(i), i as f32, p.error, &mut rng);
                assert!(eng.error.abs() <= p.error, "{d:?} error {} exceeds ±{}", eng.error, p.error);
                saw_nonzero |= eng.error != 0.0;
                eng.resample(p.error, &mut rng);
                assert!(eng.error.abs() <= p.error);
            }
            assert!(saw_nonzero, "{d:?} should produce non-zero aim error");
        }
    }
}
