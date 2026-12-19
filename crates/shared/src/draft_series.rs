//! Deterministic draft and scoring rules for multi-match Crownfall series.

use std::cmp::Ordering;

use crate::esports::{self, ObjectiveTally};
use crate::rng::SplitMix64;

/// Returns a seeded shuffle of unique squad ids for the first match draft.
pub fn seeded_first_match_draft_order(seed: u64, squad_ids: &[u8]) -> Vec<u8> {
    let mut order = squad_ids.to_vec();
    order.sort_unstable();
    let mut rng = SplitMix64::new(seed);
    for i in (1..order.len()).rev() {
        let j = (rng.next_u64() % (i as u64 + 1)) as usize;
        order.swap(i, j);
    }
    order
}

/// Uses the weakest current series standing first when drafting the next match.
pub fn reverse_series_standings_draft_order(standings: &[SeriesStanding]) -> Vec<u8> {
    let mut order = series_standings_order(standings);
    order.reverse();
    order
}

/// Keeps a preferred gate if free, otherwise picks the lowest-index available gate.
pub fn preferred_gate_or_lowest_available(
    preferred_gate: usize,
    available: &[bool],
) -> Option<usize> {
    if available.get(preferred_gate) == Some(&true) {
        Some(preferred_gate)
    } else {
        available.iter().position(|is_available| *is_available)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SeriesMatchResult {
    pub placement: u8,
    pub elimination_points: f32,
    pub eliminations: u32,
    pub objectives: ObjectiveTally,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SeriesStanding {
    squad_id: u8,
    total_score: f32,
    wins: u32,
    best_match_score: f32,
    eliminations: u32,
    elimination_credit: f32,
    objective_points: f32,
    objectives: ObjectiveTally,
}

impl SeriesStanding {
    pub const fn new(squad_id: u8) -> Self {
        Self {
            squad_id,
            total_score: 0.0,
            wins: 0,
            best_match_score: 0.0,
            eliminations: 0,
            elimination_credit: 0.0,
            objective_points: 0.0,
            objectives: ObjectiveTally {
                extracts: 0,
                deposits: 0,
                steal_bonuses: 0,
                beacons: 0,
            },
        }
    }

    pub const fn squad_id(self) -> u8 {
        self.squad_id
    }

    pub const fn total_score(self) -> f32 {
        self.total_score
    }

    /// Score rounded to tenths for series standings and scoreboard display.
    pub fn rounded_score(self) -> f32 {
        esports::round_score(self.total_score)
    }

    pub const fn wins(self) -> u32 {
        self.wins
    }

    pub const fn best_match_score(self) -> f32 {
        self.best_match_score
    }

    pub const fn eliminations(self) -> u32 {
        self.eliminations
    }

    pub const fn elimination_credit(self) -> f32 {
        self.elimination_credit
    }

    pub const fn objective_points(self) -> f32 {
        self.objective_points
    }

    pub const fn objectives(self) -> ObjectiveTally {
        self.objectives
    }

    pub fn crown_eligible(self) -> bool {
        esports::crown_eligible(self.total_score)
    }

    pub fn record_match(&mut self, result: SeriesMatchResult) {
        let score = esports::add_score(
            0.0,
            esports::match_points(
                result.placement,
                result.elimination_points,
                result.objectives,
            ),
        );
        self.record_match_totals(
            result.placement,
            score,
            result.elimination_points,
            result.eliminations,
            result.objectives.points(),
        );
        self.objectives = add_objective_tallies(self.objectives, result.objectives);
    }

    pub fn record_match_totals(
        &mut self,
        placement: u8,
        match_score: f32,
        elimination_credit: f32,
        eliminations: u32,
        objective_points: f32,
    ) {
        self.total_score = esports::add_score(self.total_score, match_score);
        self.best_match_score = self.best_match_score.max(match_score);
        self.wins = self.wins.saturating_add(u32::from(placement == 1));
        self.eliminations = self.eliminations.saturating_add(eliminations);
        self.elimination_credit = esports::add_score(self.elimination_credit, elimination_credit);
        self.objective_points = esports::add_score(self.objective_points, objective_points);
    }
}

fn add_objective_tallies(left: ObjectiveTally, right: ObjectiveTally) -> ObjectiveTally {
    ObjectiveTally {
        extracts: left.extracts.saturating_add(right.extracts),
        deposits: left.deposits.saturating_add(right.deposits),
        steal_bonuses: left.steal_bonuses.saturating_add(right.steal_bonuses),
        beacons: left.beacons.saturating_add(right.beacons),
    }
}

fn compare_standings(left: &SeriesStanding, right: &SeriesStanding) -> Ordering {
    right
        .total_score
        .total_cmp(&left.total_score)
        .then_with(|| right.wins.cmp(&left.wins))
        .then_with(|| right.best_match_score.total_cmp(&left.best_match_score))
        .then_with(|| right.elimination_credit.total_cmp(&left.elimination_credit))
        .then_with(|| right.objective_points.total_cmp(&left.objective_points))
        .then_with(|| left.squad_id.cmp(&right.squad_id))
}

/// Orders standings from strongest to weakest, with squad id as the final deterministic tie-break.
pub fn series_standings_order(standings: &[SeriesStanding]) -> Vec<u8> {
    let mut ordered: Vec<_> = standings.iter().collect();
    ordered.sort_by(|left, right| compare_standings(left, right));
    ordered
        .into_iter()
        .map(|standing| standing.squad_id)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SQUADS: [u8; 5] = [2, 5, 1, 8, 3];

    fn result(
        placement: u8,
        elimination_points: f32,
        eliminations: u32,
        objectives: ObjectiveTally,
    ) -> SeriesMatchResult {
        SeriesMatchResult {
            placement,
            elimination_points,
            eliminations,
            objectives,
        }
    }

    #[test]
    fn seeded_first_match_order_is_repeatable_and_preserves_squads() {
        let first = seeded_first_match_draft_order(0xC0FF_EE, &SQUADS);
        assert_eq!(first, seeded_first_match_draft_order(0xC0FF_EE, &SQUADS));
        assert_eq!(
            first,
            seeded_first_match_draft_order(0xC0FF_EE, &[3, 8, 1, 5, 2])
        );
        let mut actual = first;
        actual.sort_unstable();
        let mut expected = SQUADS;
        expected.sort_unstable();
        assert_eq!(actual, expected);
        assert_ne!(
            seeded_first_match_draft_order(7, &SQUADS),
            seeded_first_match_draft_order(8, &SQUADS)
        );
    }

    #[test]
    fn next_draft_reverses_series_standings() {
        let mut standings = [
            SeriesStanding::new(3),
            SeriesStanding::new(1),
            SeriesStanding::new(2),
        ];
        standings[0].record_match(result(1, 0.0, 0, ObjectiveTally::default()));
        standings[1].record_match(result(2, 0.0, 0, ObjectiveTally::default()));
        standings[2].record_match(result(3, 0.0, 0, ObjectiveTally::default()));
        assert_eq!(series_standings_order(&standings), vec![3, 1, 2]);
        assert_eq!(
            reverse_series_standings_draft_order(&standings),
            vec![2, 1, 3]
        );
    }

    #[test]
    fn occupied_or_invalid_preference_falls_back_to_lowest_available_gate() {
        assert_eq!(
            preferred_gate_or_lowest_available(2, &[true, false, true, true]),
            Some(2)
        );
        assert_eq!(
            preferred_gate_or_lowest_available(2, &[false, true, false, true]),
            Some(1)
        );
        assert_eq!(
            preferred_gate_or_lowest_available(9, &[false, true, true]),
            Some(1)
        );
        assert_eq!(preferred_gate_or_lowest_available(0, &[false, false]), None);
    }

    #[test]
    fn match_records_accumulate_score_wins_best_score_eliminations_and_objectives() {
        let mut standing = SeriesStanding::new(4);
        standing.record_match(result(
            1,
            4.0,
            2,
            ObjectiveTally {
                extracts: 1,
                deposits: 1,
                steal_bonuses: 1,
                beacons: 0,
            },
        ));
        standing.record_match(result(
            2,
            0.0,
            3,
            ObjectiveTally {
                beacons: 1,
                ..ObjectiveTally::default()
            },
        ));

        assert_eq!(standing.total_score(), 32.0);
        assert_eq!(standing.rounded_score(), 32.0);
        assert_eq!(standing.wins(), 1);
        assert_eq!(standing.best_match_score(), 21.0);
        assert_eq!(standing.eliminations(), 5);
        assert_eq!(
            standing.objectives(),
            ObjectiveTally {
                extracts: 1,
                deposits: 1,
                steal_bonuses: 1,
                beacons: 1,
            }
        );
    }

    #[test]
    fn crown_requires_at_least_sixty_series_points() {
        let mut standing = SeriesStanding::new(0);
        standing.record_match(result(1, 47.0, 0, ObjectiveTally::default()));
        assert!(!standing.crown_eligible());
        standing.record_match(result(
            0,
            0.0,
            0,
            ObjectiveTally {
                extracts: 1,
                ..ObjectiveTally::default()
            },
        ));
        assert!(standing.crown_eligible());
    }

    #[test]
    fn standings_use_wins_then_best_match_elimination_credit_objectives_and_squad_id() {
        let mut most_wins = SeriesStanding::new(9);
        most_wins.record_match_totals(1, 10.0, 0.0, 0, 0.0);
        most_wins.record_match_totals(1, 10.0, 0.0, 0, 0.0);

        let mut best_match = SeriesStanding::new(8);
        best_match.record_match_totals(1, 20.0, 0.0, 0, 0.0);
        best_match.record_match_totals(2, 0.0, 0.0, 0, 0.0);

        let mut most_elimination_credit = SeriesStanding::new(7);
        most_elimination_credit.record_match_totals(1, 10.0, 2.0, 1, 0.0);
        most_elimination_credit.record_match_totals(2, 10.0, 0.0, 0, 0.0);

        let mut most_objectives = SeriesStanding::new(6);
        most_objectives.record_match_totals(1, 10.0, 1.0, 2, 1.0);
        most_objectives.record_match_totals(2, 10.0, 0.0, 0, 0.0);

        let mut lower_squad_id = SeriesStanding::new(1);
        lower_squad_id.record_match_totals(1, 10.0, 1.0, 2, 0.0);
        lower_squad_id.record_match_totals(2, 10.0, 0.0, 0, 0.0);

        let mut higher_squad_id = SeriesStanding::new(2);
        higher_squad_id.record_match_totals(1, 10.0, 1.0, 2, 0.0);
        higher_squad_id.record_match_totals(2, 10.0, 0.0, 0, 0.0);

        let standings = [
            higher_squad_id,
            most_objectives,
            most_wins,
            lower_squad_id,
            best_match,
            most_elimination_credit,
        ];
        assert_eq!(series_standings_order(&standings), vec![9, 8, 7, 6, 1, 2]);
    }

    #[test]
    fn exact_match_totals_preserve_elimination_credit_and_objective_tiebreaks() {
        let mut less_credit = SeriesStanding::new(1);
        less_credit.record_match_totals(2, 20.0, 1.0, 2, 3.0);
        let mut more_credit = SeriesStanding::new(2);
        more_credit.record_match_totals(2, 20.0, 2.0, 1, 1.0);
        let mut more_objectives = SeriesStanding::new(3);
        more_objectives.record_match_totals(2, 20.0, 2.0, 1, 4.0);

        assert_eq!(
            series_standings_order(&[less_credit, more_credit, more_objectives]),
            vec![3, 2, 1]
        );
        assert_eq!(more_credit.eliminations(), 1);
        assert_eq!(more_credit.elimination_credit(), 2.0);
        assert_eq!(more_credit.objective_points(), 1.0);
    }
}
