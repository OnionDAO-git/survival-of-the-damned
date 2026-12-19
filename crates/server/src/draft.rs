use bevy::prelude::*;
use bevy_replicon::prelude::*;
use sotd_shared::{
    draft_series::{
        preferred_gate_or_lowest_available, reverse_series_standings_draft_order,
        seeded_first_match_draft_order,
    },
    esports,
    protocol::{
        DraftInfo, DraftPickEvent, DraftPickRequest, MatchInfo, MatchPhase, Player, PlayerState,
        Squad,
    },
};

use super::Sim;
use crate::series::SeriesRuntime;

#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SquadMember(pub u8);

#[derive(Resource, Default)]
pub struct DraftPickInbox(Vec<(ClientId, DraftPickRequest)>);

pub fn on_pick(
    trigger: On<FromClient<DraftPickRequest>>,
    mut inbox: ResMut<DraftPickInbox>,
    match_info: Query<&MatchInfo>,
) {
    if match_info
        .iter()
        .any(|info| matches!(info.phase, MatchPhase::Drafting { .. }))
    {
        inbox.0.push((trigger.client_id, trigger.message));
    }
}

pub fn begin_draft(world: &mut World) {
    world.resource_mut::<DraftPickInbox>().0.clear();
    let (draft_seconds, pick_seconds, series_length, seed, next_match_num) = {
        let cfg = world.resource::<super::ServerCfg>();
        let match_num = world
            .resource::<super::MatchState>()
            .match_num
            .saturating_add(1);
        (
            cfg.draft_seconds,
            cfg.pick_seconds,
            cfg.series_length,
            cfg.seed,
            match_num,
        )
    };

    if !world.resource::<SeriesRuntime>().active {
        let mut entrants = {
            let mut q = world.query::<(Entity, &Player, &PlayerState, &Sim)>();
            q.iter(world)
                .filter(|(_, _, state, sim)| **state != PlayerState::Spectating && sim.joined)
                .map(|(entity, player, _, sim)| {
                    (
                        entity,
                        sim.join_index.unwrap_or(usize::MAX),
                        player.client_id,
                    )
                })
                .collect::<Vec<_>>()
        };
        entrants.sort_by_key(|(_, join_index, client_id)| (*join_index, *client_id));
        entrants.truncate(esports::ESPORTS_PLAYERS);

        let mut rosters = Vec::new();
        for (squad_index, group) in entrants.chunks(esports::ESPORTS_SQUAD_SIZE).enumerate() {
            let roster = group
                .iter()
                .map(|(_, _, client_id)| *client_id)
                .collect::<Vec<_>>();
            for (member, (entity, _, _)) in group.iter().enumerate() {
                if let Ok(mut player) = world.get_entity_mut(*entity) {
                    player.insert((Squad(squad_index as u8), SquadMember(member as u8)));
                }
            }
            rosters.push(roster);
        }
        world
            .resource_mut::<SeriesRuntime>()
            .begin(series_length, rosters);
        world.resource_mut::<SeriesRuntime>().begin_match(1);
    } else {
        let next = world
            .resource::<SeriesRuntime>()
            .current_match
            .saturating_add(1);
        world.resource_mut::<SeriesRuntime>().begin_match(next);
    }

    let (rosters, standings, current_match) = {
        let runtime = world.resource::<SeriesRuntime>();
        (
            runtime.rosters.clone(),
            runtime.standings.clone(),
            runtime.current_match,
        )
    };
    let active_squads: Vec<u8> = rosters
        .iter()
        .enumerate()
        .filter(|(_, roster)| !roster.is_empty())
        .map(|(squad, _)| squad as u8)
        .collect();
    let captains = captain_ids(world, &rosters);
    let mut order = if current_match <= 1 {
        let match_seed = seed ^ next_match_num.wrapping_mul(0x9E37_79B9);
        seeded_first_match_draft_order(match_seed, &active_squads)
    } else {
        reverse_series_standings_draft_order(&standings)
    };
    order.retain(|squad| active_squads.contains(squad));
    let first = order.first().copied();
    let draft = DraftInfo {
        overall_remaining: draft_seconds.max(0.1),
        pick_remaining: pick_seconds.max(0.1).min(draft_seconds.max(0.1)),
        current_squad: first,
        pick_order: order,
        picks: vec![None; esports::ESPORTS_SQUADS],
        captains,
    };
    world.spawn(draft);
    super::set_match_phase(
        world,
        MatchPhase::Drafting {
            remaining: draft_seconds.max(0.1),
        },
    );
    let series_state = world.resource::<SeriesRuntime>().clone();
    crate::series::sync_public(world, &series_state, false);
    info!(
        "tribute gate draft started for {} squads",
        active_squads.len()
    );
}

fn captain_ids(world: &mut World, rosters: &[Vec<u64>]) -> Vec<Option<u64>> {
    // The lowest connected client ID in each stable roster captains that squad's picks.
    let connected: std::collections::BTreeSet<u64> = {
        let mut q = world.query::<(&Player, &Sim)>();
        q.iter(world)
            .filter(|(_, sim)| sim.joined)
            .map(|(player, _)| player.client_id)
            .collect()
    };
    (0..esports::ESPORTS_SQUADS)
        .map(|squad| {
            rosters
                .get(squad)
                .into_iter()
                .flatten()
                .copied()
                .filter(|id| connected.contains(id))
                .min()
        })
        .collect()
}

fn lowest_available_gate(picks: &[Option<u8>]) -> Option<u8> {
    let available = (0..esports::ESPORTS_SQUADS as u8)
        .map(|gate| !picks.iter().any(|pick| *pick == Some(gate)))
        .collect::<Vec<_>>();
    preferred_gate_or_lowest_available(usize::MAX, &available).map(|gate| gate as u8)
}

fn set_next_turn(info: &mut DraftInfo, pick_seconds: f32) {
    info.current_squad = info
        .pick_order
        .iter()
        .copied()
        .find(|squad| info.picks.get(*squad as usize).is_some_and(Option::is_none));
    info.pick_remaining = pick_seconds.min(info.overall_remaining).max(0.0);
}

fn write_pick(
    world: &mut World,
    squad: u8,
    gate: u8,
    picker_client_id: Option<u64>,
    automatic: bool,
    pick_seconds: f32,
) {
    if gate as usize >= esports::ESPORTS_SQUADS {
        return;
    }
    let mut event = None;
    {
        let mut q = world.query::<&mut DraftInfo>();
        if let Some(mut draft) = q.iter_mut(world).next()
            && draft.current_squad == Some(squad)
            && draft.picks.get(gate as usize).is_some()
            && !draft.picks.iter().any(|pick| *pick == Some(gate))
        {
            draft.picks[squad as usize] = Some(gate);
            set_next_turn(&mut draft, pick_seconds);
            event = Some(DraftPickEvent {
                squad,
                gate,
                picker_client_id,
                automatic,
            });
        }
    }
    if let Some(event) = event {
        info!(
            "draft pick: squad {:02} chose gate {:02}{}",
            squad + 1,
            gate + 1,
            if automatic { " (automatic)" } else { "" }
        );
        world.commands().server_trigger(ToClients {
            targets: SendTargets::All,
            message: event,
        });
    }
}

fn consume_pick_requests(world: &mut World, pick_seconds: f32) {
    let requests = std::mem::take(&mut world.resource_mut::<DraftPickInbox>().0);
    for (client_id, request) in requests {
        if request.gate as usize >= esports::ESPORTS_SQUADS {
            continue;
        }
        let Some(player_entity) = super::client_player_entity(world, client_id) else {
            continue;
        };
        let client_id = {
            let Ok(player) = world.get_entity(player_entity) else {
                continue;
            };
            let Some(player) = player.get::<Player>() else {
                continue;
            };
            player.client_id
        };
        let squad = {
            let mut q = world.query::<&DraftInfo>();
            let Some(info) = q.iter(world).next() else {
                continue;
            };
            let Some(squad) = info.current_squad else {
                continue;
            };
            if info.captains.get(squad as usize).copied().flatten() != Some(client_id) {
                continue;
            }
            if info.picks.iter().any(|pick| *pick == Some(request.gate)) {
                continue;
            }
            squad
        };
        write_pick(
            world,
            squad,
            request.gate,
            Some(client_id),
            false,
            pick_seconds,
        );
    }
}

pub fn tick(world: &mut World) -> bool {
    let pick_seconds = world.resource::<super::ServerCfg>().pick_seconds;
    consume_pick_requests(world, pick_seconds);

    let mut auto_events = Vec::new();
    let (completed, remaining) = {
        let mut q = world.query::<&mut DraftInfo>();
        let Some(mut draft) = q.iter_mut(world).next() else {
            return false;
        };
        draft.overall_remaining = (draft.overall_remaining - super::TICK_DT).max(0.0);
        if draft.overall_remaining <= 0.0 {
            for squad in draft.pick_order.clone() {
                if draft.picks.get(squad as usize).is_some_and(Option::is_none)
                    && let Some(gate) = lowest_available_gate(&draft.picks)
                {
                    draft.picks[squad as usize] = Some(gate);
                    auto_events.push((squad, gate));
                }
            }
            draft.current_squad = None;
        } else if draft.current_squad.is_some() {
            draft.pick_remaining = (draft.pick_remaining - super::TICK_DT).max(0.0);
            if draft.pick_remaining <= 0.0 {
                if let Some(gate) = lowest_available_gate(&draft.picks) {
                    if let Some(squad) = draft.current_squad {
                        if let Some(slot) = draft.picks.get_mut(squad as usize) {
                            *slot = Some(gate);
                        }
                        auto_events.push((squad, gate));
                        set_next_turn(&mut draft, pick_seconds);
                    }
                }
            }
        }
        let completed = draft.pick_order.iter().all(|squad| {
            draft
                .picks
                .get(*squad as usize)
                .is_some_and(Option::is_some)
        });
        (completed, draft.overall_remaining)
    };
    for (squad, gate) in auto_events {
        info!(
            "draft timeout: assigning squad {:02} lowest available gate {:02}",
            squad + 1,
            gate + 1
        );
        world.commands().server_trigger(ToClients {
            targets: SendTargets::All,
            message: DraftPickEvent {
                squad,
                gate,
                picker_client_id: None,
                automatic: true,
            },
        });
    }
    super::set_match_phase(world, MatchPhase::Drafting { remaining });
    completed
}

pub fn picked_gate(world: &mut World, squad: u8) -> u8 {
    let mut q = world.query::<&DraftInfo>();
    q.iter(world)
        .next()
        .and_then(|info| info.picks.get(squad as usize).copied().flatten())
        .unwrap_or(squad)
}

pub fn finish(world: &mut World) {
    world.resource_mut::<DraftPickInbox>().0.clear();
    let entities: Vec<Entity> = {
        let mut q = world.query_filtered::<Entity, With<DraftInfo>>();
        q.iter(world).collect()
    };
    for entity in entities {
        let _ = world.get_entity_mut(entity).map(|entity| entity.despawn());
    }
}
