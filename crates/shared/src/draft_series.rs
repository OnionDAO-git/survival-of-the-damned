//! Public Tribute Gate board and deterministic tournament rules.
use bevy::prelude::*;
use bevy_replicon::prelude::Replicated;
use serde::{Deserialize, Serialize};

use crate::{
    esports::{self, FinalArena, SQUAD_COUNT},
    rng::SplitMix64,
};

/// Canonicalize the input before Fisher-Yates: ECS iteration order is not a seed.
pub fn seeded_first_match_draft_order(seed: u64, squads: &[u8]) -> Vec<u8> {
    let mut order = squads.to_vec();
    order.sort_unstable();
    shuffle(&mut order, &mut SplitMix64::new(seed));
    order
}

fn shuffle<T>(items: &mut [T], rng: &mut SplitMix64) {
    for i in (1..items.len()).rev() {
        let j = (rng.next_u64() % (i as u64 + 1)) as usize;
        items.swap(i, j);
    }
}

/// `played` counts completed games in THIS series, not in the lifetime of the server.
pub fn series_arena(seed: u64, played: u32) -> FinalArena {
    use FinalArena::*;
    let mut rng = SplitMix64::new(seed);
    let mut outer = [Forest, Snow, Desert, Wasteland];
    shuffle(&mut outer, &mut rng);
    let six = [Loop, outer[0], outer[1], Loop, outer[2], outer[3]];
    if let Some(&arena) = six.get(played as usize) {
        return arena;
    }
    // Draw extras without replacement. Rotate past a collision at the 6→7 boundary.
    let mut extras = FinalArena::ALL;
    shuffle(&mut extras, &mut rng);
    if extras[0] == outer[3] {
        extras.rotate_left(1);
    }
    extras[(played as usize - six.len()) % extras.len()]
}

#[derive(Component, Clone, Debug, Serialize, Deserialize)]
#[require(Replicated)]
pub struct DraftBoard {
    pub round: u64, // Monotonic across series: stale client requests cannot claim a later pick.
    pub final_arena: FinalArena, // Public declaration; also the authority for launch.
    pub order: Vec<u8>,
    pub gates: [Option<u8>; SQUAD_COUNT], // indexed by squad
    pub captains: [Option<u64>; SQUAD_COUNT],
    pub turn_seconds: u8,
    pub total_seconds: u8,
}

impl DraftBoard {
    pub fn current(&self) -> Option<u8> {
        self.order.iter().copied().find(|&s| self.gates[s as usize].is_none())
    }

    pub fn free(&self, gate: u8) -> bool {
        (gate as usize) < SQUAD_COUNT && !self.gates.contains(&Some(gate))
    }

    pub fn lowest_free(&self) -> Option<u8> {
        (0..SQUAD_COUNT as u8).find(|&gate| self.free(gate))
    }

    pub fn accepts(&self, client: u64, pick: PickGate) -> bool {
        self.round == pick.round
            && self
                .current()
                .is_some_and(|s| self.captains[s as usize] == Some(client))
            && self.free(pick.gate)
    }
}

#[derive(Event, Clone, Copy, Debug, Serialize, Deserialize)]
pub struct PickGate {
    pub round: u64,
    pub gate: u8,
}

#[derive(Event, Clone, Copy, Debug, Serialize, Deserialize)]
pub struct GatePicked {
    pub squad: u8,
    pub gate: u8,
    pub timeout: bool,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct RoundResult {
    pub squad: u8,
    pub score: f32,
    pub placement: u8,
    pub elimination_credit: f32,
    pub objective_points: f32,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct SeriesStanding {
    pub squad: u8,
    pub total: f32,
    pub wins: u32,
    pub best: f32,
    pub elimination_credit: f32,
    pub objectives: f32,
}

impl SeriesStanding {
    pub fn record(&mut self, r: &RoundResult, winner: Option<u8>) {
        self.total += r.score;
        self.best = self.best.max(r.score);
        self.wins += u32::from(Some(self.squad) == winner);
        self.elimination_credit += r.elimination_credit;
        self.objectives += r.objective_points;
    }
    pub fn eligible(&self) -> bool {
        esports::crown_eligible(self.total)
    }
}

pub fn rank(rows: &mut [SeriesStanding]) {
    rows.sort_by(|a, b| {
        b.total
            .total_cmp(&a.total)
            .then_with(|| b.wins.cmp(&a.wins))
            .then_with(|| b.best.total_cmp(&a.best))
            .then_with(|| b.elimination_credit.total_cmp(&a.elimination_credit))
            .then_with(|| b.objectives.total_cmp(&a.objectives))
            .then_with(|| a.squad.cmp(&b.squad))
    });
}

#[derive(Component, Clone, Debug, Serialize, Deserialize)]
#[require(Replicated)]
pub struct SeriesTable {
    pub length: u32,
    pub finals: bool,
    pub played: u32,
    pub standings: Vec<SeriesStanding>, // strongest first
    pub champion: Option<u8>,
}

impl SeriesTable {
    pub fn next_order(&self) -> Vec<u8> {
        self.standings.iter().rev().map(|s| s.squad).collect()
    }
    pub fn finish(&mut self, lines: &[RoundResult], winner: Option<u8>) {
        // Eligibility is locked BEFORE this match's points. Crossing 60 and winning
        // the same match isn't a Crown Point victory.
        let crown = winner.filter(|s| {
            self.finals
                && self.played >= FINALS_MIN_GAMES - 1
                && self.standings.iter().any(|r| r.squad == *s && r.eligible())
        });
        for line in lines {
            if let Some(row) = self.standings.iter_mut().find(|s| s.squad == line.squad) {
                row.record(line, winner);
            }
        }
        rank(&mut self.standings);
        self.played += 1;
        self.champion = crown.or_else(|| (self.played >= self.length).then(|| self.standings[0].squad));
    }
}

pub const FINALS_MIN_GAMES: u32 = 6;
pub const FINALS_MAX_GAMES: u32 = 10;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeded_arena_schedule_and_extras() {
        use FinalArena::*;
        let eight = |seed| std::array::from_fn(|i| series_arena(seed, i as u32));
        assert_eq!(eight(42), [Loop, Desert, Forest, Loop, Wasteland, Snow, Desert, Forest]);
        let mut extra_pairs = std::collections::HashSet::new();
        for seed in 0..256 {
            let games = eight(seed);
            assert!(games.windows(2).all(|w| w[0] != w[1]));
            for arena in FinalArena::ALL {
                assert_eq!(
                    games[..6].iter().filter(|&&a| a == arena).count(),
                    if arena == Loop { 2 } else { 1 }
                );
            }
            extra_pairs.insert((games[6], games[7]));
        }
        assert!(extra_pairs.len() > 1);
    }

    #[test]
    fn seed_and_timeout() {
        let ids = [2, 5, 1, 8, 3];
        let mut shuffled = seeded_first_match_draft_order(7, &ids);
        assert_ne!(shuffled, seeded_first_match_draft_order(8, &ids));
        shuffled.sort_unstable();
        assert_eq!(shuffled, [1, 2, 3, 5, 8]);
        let order = seeded_first_match_draft_order(7, &[3, 1, 2]);
        assert_eq!(order, seeded_first_match_draft_order(7, &[2, 3, 1]));
        let mut b = DraftBoard {
            round: 4,
            final_arena: FinalArena::Loop,
            order,
            gates: [None; 16],
            captains: [Some(11); 16],
            total_seconds: 60,
            turn_seconds: 15,
        };
        let s = b.current().unwrap();
        b.gates[s as usize] = Some(0);
        assert_eq!(b.lowest_free(), Some(1));
        let p = PickGate { round: 4, gate: 1 };
        assert!(b.accepts(11, p));
        assert!(!b.accepts(12, p));
        assert!(!b.accepts(11, PickGate { round: 3, ..p }));
        assert!(!b.accepts(11, PickGate { gate: 0, ..p }));
        assert!(!b.accepts(11, PickGate { gate: 16, ..p }));
    }
    #[test]
    fn points_then_all_design_ties_and_reverse_order() {
        let base = SeriesStanding {
            total: 20.,
            ..default()
        };
        let mut rows = vec![
            SeriesStanding {
                squad: 0,
                wins: 99,
                total: 19.,
                ..base
            },
            SeriesStanding {
                squad: 1,
                objectives: 1.,
                ..base
            },
            SeriesStanding {
                squad: 2,
                elimination_credit: 0.1,
                ..base
            },
            SeriesStanding {
                squad: 3,
                best: 10.,
                ..base
            },
            SeriesStanding {
                squad: 4,
                wins: 1,
                ..base
            },
            SeriesStanding {
                squad: 5,
                objectives: 1.,
                ..base
            },
        ];
        rank(&mut rows);
        let t = SeriesTable {
            length: 5,
            played: 0,
            champion: None,
            finals: false,
            standings: rows,
        };
        assert_eq!(t.next_order(), [0, 5, 1, 2, 3, 4]);
    }
    #[test]
    fn only_previously_eligible_finals_winner_clinches_early() {
        assert!(
            !SeriesStanding {
                total: 59.99,
                ..default()
            }
            .eligible()
        );
        for finals in [true, false] {
            let mut t = SeriesTable {
                length: 8,
                finals,
                played: 5,
                standings: vec![default()],
                champion: None,
            };
            let lines = [RoundResult {
                score: 60.,
                elimination_credit: 2.4,
                objective_points: 3.,
                ..default()
            }];
            t.finish(&lines, Some(0));
            assert!(t.standings[0].eligible());
            assert_eq!(t.champion, None);
            t.finish(&lines, Some(0));
            assert_eq!(t.champion, finals.then_some(0));
            assert_eq!(t.standings[0].total, 120.);
            assert_eq!(t.standings[0].elimination_credit, 4.8);
            assert_eq!(t.standings[0].objectives, 6.);
            assert_eq!(t.standings[0].wins, 2);
            if !finals {
                t.finish(&lines, None);
                assert_eq!(t.champion, Some(0));
            }
        }
    }

    #[test]
    fn eligible_winner_cannot_clinch_until_game_six() {
        let mut t = SeriesTable {
            length: 10,
            finals: true,
            played: 0,
            standings: vec![SeriesStanding { total: 60., ..default() }],
            champion: None,
        };
        for game in 1..=6 {
            t.finish(&[], Some(0));
            assert_eq!(t.champion, (game == 6).then_some(0));
        }
    }
}
