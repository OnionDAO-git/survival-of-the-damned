//! Series history stays on the server; only the compact cumulative table is replicated.
use super::*;
use sotd_shared::draft_series::{RoundResult, SeriesStanding, SeriesTable};

#[derive(Resource, Default)]
pub struct Tournament {
    pub roster: Vec<(Entity, esports::SquadAssignment)>,
    history: Vec<Vec<RoundResult>>,
    departed_objectives: [f32; esports::SQUAD_COUNT],
}

pub fn start(world: &mut World, squads: &[u8]) {
    let length = env_var("SOTD_SERIES_LENGTH", 1u32).max(1);
    if length > 1 {
        world.spawn(SeriesTable {
            length,
            finals: env_var("SOTD_SERIES_FINALS", 0u8) == 1,
            played: 0,
            standings: squads
                .iter()
                .map(|&squad| SeriesStanding { squad, ..default() })
                .collect(),
            champion: None,
        });
    }
}

// An extractor/depositor can disconnect. Preserve their objective subtotal before the
// player despawns; team scores themselves already include disconnected attackers.
pub fn save_departed_objectives(
    event: On<Remove<PlayerScore>>,
    players: Query<(&Squad, &PlayerScore, &Sim)>,
    mut t: ResMut<Tournament>,
) {
    if let Ok((s, p, sim)) = players.get(event.entity)
        && sim.in_match
    {
        t.departed_objectives[s.0 as usize] += p.objective_points;
    }
}

pub fn finish(world: &mut World, winner: Option<String>, squad: Option<u8>) {
    let mut phase = MatchPhase::Ended {
        winner: winner.clone(),
        restart_in: END_RESTART_DELAY,
    };
    if let Ok(entity) = world.query_filtered::<Entity, With<SeriesTable>>().single(world) {
        let mut objectives = std::mem::take(&mut world.resource_mut::<Tournament>().departed_objectives);
        for (s, p, sim) in world.query::<(&Squad, &PlayerScore, &Sim)>().iter(world) {
            if sim.in_match {
                objectives[s.0 as usize] += p.objective_points;
            }
        }
        let rt = world.resource::<EsportsRuntime>();
        if let Some(s) = rt.beacon_claimed {
            objectives[s as usize] += esports::beacon_points();
        }
        let placements = rt.placements;
        let scores = world
            .query::<&EsportsInfo>()
            .single(world)
            .unwrap()
            .squad_scores
            .clone();
        let mut table = world.get_mut::<SeriesTable>(entity).unwrap();
        let lines: Vec<_> = table
            .standings
            .iter()
            .map(|r| {
                let i = r.squad as usize;
                let score = scores[i];
                let placement = placements[i];
                let objective_points = objectives[i];
                RoundResult {
                    squad: r.squad,
                    placement,
                    score,
                    objective_points,
                    elimination_credit: (score - esports::placement_points(placement) - objective_points).max(0.),
                }
            })
            .collect();
        table.finish(&lines, squad);
        info!(
            "series standings after match {}: {:?}; round results: {:?}",
            table.played, table.standings, lines
        );
        if let Some(champion) = table.champion {
            info!("series champion: squad-{:02}", champion + 1);
        } else {
            phase = MatchPhase::Intermission {
                winner,
                restart_in: 16.,
            };
        }
        world.resource_mut::<Tournament>().history.push(lines);
    }
    set_match_phase(world, phase);
}

pub fn intermission(world: &mut World, winner: Option<String>, restart_in: f32) {
    if restart_in > TICK_DT {
        set_match_phase(
            world,
            MatchPhase::Intermission {
                winner,
                restart_in: restart_in - TICK_DT,
            },
        );
    } else {
        reset_to_lobby(world);
        // Do not carry objective points from players leaving during the intermission.
        world.resource_mut::<Tournament>().departed_objectives.fill(0.);
        draft::begin(world);
    }
}

pub fn clear(world: &mut World) {
    if let Ok(e) = world.query_filtered::<Entity, With<SeriesTable>>().single(world) {
        world.despawn(e);
    }
    *world.resource_mut::<Tournament>() = Tournament::default();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disconnected_depositor_and_team_beacon_are_objectives_not_eliminations() {
        let mut world = World::new();
        world.init_resource::<Tournament>();
        world.add_observer(save_departed_objectives);
        let mut sim = Sim::pending(Entity::PLACEHOLDER);
        sim.in_match = true;
        let leaver = world
            .spawn((
                sim,
                Squad(0),
                PlayerScore {
                    objective_points: 4.,
                    ..default()
                },
            ))
            .id();
        world.despawn(leaver);
        assert_eq!(world.resource::<Tournament>().departed_objectives[0], 4.);
        let mut rt = EsportsRuntime::default();
        rt.placements[0] = 1;
        rt.beacon_claimed = Some(0);
        world.insert_resource(rt);
        world.spawn(EsportsInfo {
            final_arena: 0,
            final_arena_name: String::new(),
            final_center: Vec2::ZERO,
            match_time: 0.,
            relays_unlocked: true,
            beacon_active: true,
            beacon_pos: Vec3::ZERO,
            beacon_progress: 0.,
            beacon_progress_squad: None,
            beacon_claimed_by: Some(0),
            squad_scores: vec![19.25],
            squad_alive: vec![1],
            squad_placements: vec![1],
        });
        world.spawn(SeriesTable {
            length: 2,
            finals: false,
            played: 0,
            standings: vec![default()],
            champion: None,
        });
        finish(&mut world, Some("squad-01".into()), Some(0));
        let line = world.resource::<Tournament>().history[0][0];
        assert_eq!(
            (line.objective_points, line.elimination_credit, line.score),
            (6., 1.25, 19.25)
        );
    }
}
