use bevy::prelude::*;
use sotd_shared::{
    draft_series::{SeriesStanding as ScoreStanding, series_standings_order},
    esports,
    protocol::{
        EsportsInfo, PlayerScore, SeriesMatchResult, SeriesSquadLine, SeriesStanding,
        SeriesStandings, Squad,
    },
};

#[derive(Resource, Default, Clone)]
pub struct SeriesRuntime {
    pub active: bool,
    pub length: u16,
    pub current_match: u16,
    pub rosters: Vec<Vec<u64>>,
    pub standings: Vec<ScoreStanding>,
    pub history: Vec<SeriesMatchResult>,
    eligible_at_match_start: Vec<bool>,
    pub champion: Option<u8>,
    pub completed: bool,
}

impl SeriesRuntime {
    pub fn begin(&mut self, length: u16, rosters: Vec<Vec<u64>>) {
        *self = Self {
            active: true,
            length: length.max(1),
            current_match: 1,
            standings: rosters
                .iter()
                .enumerate()
                .filter(|(_, roster)| !roster.is_empty())
                .map(|(squad, _)| ScoreStanding::new(squad as u8))
                .collect(),
            rosters,
            eligible_at_match_start: Vec::new(),
            history: Vec::new(),
            champion: None,
            completed: false,
        };
    }

    pub fn begin_match(&mut self, match_number: u16) {
        self.current_match = match_number;
        self.eligible_at_match_start = self
            .standings
            .iter()
            .map(|line| line.crown_eligible())
            .collect();
    }

    pub fn finish_match(&mut self, world: &mut World, winner: Option<u8>) -> bool {
        let mut scores = [0.0_f32; 16];
        let mut placements = [0_u8; 16];
        if let Some(info) = world.query::<&EsportsInfo>().iter(world).next() {
            for (i, value) in info.squad_scores.iter().copied().enumerate().take(16) {
                scores[i] = value;
            }
            for (i, value) in info.squad_placements.iter().copied().enumerate().take(16) {
                placements[i] = value;
            }
        }

        let mut eliminations = [0.0_f32; 16];
        let mut objectives = [0.0_f32; 16];
        let mut elimination_counts = [0_u32; 16];
        for (squad, score, kills) in world
            .query::<(&Squad, &PlayerScore, &crate::Kills)>()
            .iter(world)
        {
            let i = squad.0 as usize;
            if i < 16 {
                eliminations[i] += score.elimination_credit;
                objectives[i] += score.objective_points;
                elimination_counts[i] = elimination_counts[i].saturating_add(kills.0 as u32);
            }
        }

        let mut lines = Vec::new();
        let mut champion = None;
        for (standing_index, standing) in self.standings.iter_mut().enumerate() {
            let squad = standing.squad_id();
            let i = squad as usize;
            let match_score = scores[i];
            let elimination_credit = eliminations[i];
            let objective_points = objectives[i];
            let placement = placements[i];
            standing.record_match_totals(
                placement,
                match_score,
                elimination_credit,
                elimination_counts[i],
                objective_points,
            );
            lines.push(SeriesSquadLine {
                squad,
                placement,
                match_score,
                elimination_credit,
                objective_points,
            });
            let was_eligible = self
                .eligible_at_match_start
                .get(standing_index)
                .copied()
                .unwrap_or(false);
            if winner == Some(squad) && was_eligible {
                champion = winner;
            }
        }
        self.history.push(SeriesMatchResult {
            match_number: self.current_match,
            winner,
            squads: lines,
        });
        let summary = self
            .standings
            .iter()
            .map(|line| {
                format!(
                    "squad {:02}={:.1} pts (wins {}, eliminations {:.1}, objectives {:.1})",
                    line.squad_id() + 1,
                    line.rounded_score(),
                    line.wins(),
                    line.elimination_credit(),
                    line.objective_points(),
                )
            })
            .collect::<Vec<_>>()
            .join(", ");
        info!(
            "series standings after match {}: {}",
            self.current_match, summary
        );
        if champion.is_some() || self.current_match >= self.length {
            self.completed = true;
            self.champion = champion;
            self.active = false;
            info!(
                "series completed after {} matches{}",
                self.history.len(),
                champion
                    .map(|squad| format!("; champion squad {:02}", squad + 1))
                    .unwrap_or_default()
            );
        }
        sync_public(world, self, false);
        self.completed
    }
}

pub fn sync_public(world: &mut World, runtime: &SeriesRuntime, intermission: bool) {
    let standings = series_standings_order(&runtime.standings)
        .into_iter()
        .filter_map(|squad| {
            runtime
                .standings
                .iter()
                .find(|line| line.squad_id() == squad)
        })
        .map(|line| SeriesStanding {
            squad: line.squad_id(),
            total_points: line.rounded_score(),
            match_wins: line.wins().min(u16::MAX as u32) as u16,
            best_match_score: esports::round_score(line.best_match_score()),
            elimination_credit: line.elimination_credit(),
            objective_points: line.objective_points(),
            crown_eligible: line.crown_eligible(),
        })
        .collect();
    let public = SeriesStandings {
        current_match: runtime.current_match,
        match_length: runtime.length,
        intermission,
        completed: runtime.completed,
        champion: runtime.champion,
        standings,
        history: runtime.history.clone(),
    };
    let mut q = world.query::<&mut SeriesStandings>();
    if let Some(mut state) = q.iter_mut(world).next() {
        *state = public;
    } else {
        world.spawn(public);
    }
}
