use std::collections::VecDeque;

use bevy::prelude::*;
use bevy_replicon::prelude::*;
use sotd_shared::{
    esports, pressure as rules,
    pressure::ExposureLevel,
    protocol::{
        EclipseChanged, EndgameStarted, EsportsInfo, MatchInfo, MatchPhase, NetTransform,
        NoisePing, PlayerState, RelayCore, RelayCoreState, ScentWarning, Squad, SquadExposurePing,
    },
    weapons::WeaponKind,
};

use crate::{MatchState, Player, ServerCfg, Sim, SimClock, Watcher};

const NOISE_BUFFER_CAPACITY: usize = 8_192;

#[derive(Clone, Copy)]
struct PositionSample {
    at: f32,
    pos: Vec2,
}

#[derive(Clone, Copy)]
struct DamageSample {
    at: f32,
    amount: f32,
}

#[derive(Default)]
struct SquadPressure {
    positions: VecDeque<PositionSample>,
    damage_dealt: VecDeque<DamageSample>,
    last_damage_at: Option<f32>,
    last_noise_engagement_at: Option<f32>,
    last_objective_at: Option<f32>,
    last_activity_at: Option<f32>,
    exposure: ExposureLevel,
    warned: bool,
    last_ping_at: Option<f32>,
}

#[derive(Clone, Copy)]
struct NoiseRecord {
    at: f32,
    squad: Option<u8>,
    pos: Vec2,
    radius: f32,
}

#[derive(Resource, Default)]
pub struct PressureRuntime {
    squads: [SquadPressure; esports::SQUAD_COUNT],
    noise: VecDeque<NoiseRecord>,
    match_start_at: Option<f32>,
    eclipse_phase: rules::EclipsePhase,
    endgame_announced: bool,
}

impl PressureRuntime {
    fn reset(&mut self) {
        *self = Self::default();
    }
}

struct Recipient {
    client_entity: Entity,
    pos: Option<Vec2>,
    squad: Option<u8>,
    alive: bool,
    watcher: bool,
}

pub fn record_shot(
    world: &mut World,
    shooter_pos: Vec3,
    weapon: WeaponKind,
    squad: Option<u8>,
    shooter: Entity,
) {
    if !world.resource::<ServerCfg>().mode.esports() {
        return;
    }
    let now = world.resource::<SimClock>().now;
    let noise = NoiseRecord {
        at: now,
        squad,
        pos: Vec2::new(shooter_pos.x, shooter_pos.z),
        radius: rules::noise_radius(weapon),
    };
    {
        let mut pressure = world.resource_mut::<PressureRuntime>();
        pressure.noise.push_back(noise);
        while pressure.noise.len() > NOISE_BUFFER_CAPACITY {
            pressure.noise.pop_front();
        }
    }
    let recipients = recipients(world);
    for recipient in recipients {
        if recipient.client_entity == shooter || recipient.watcher {
            if recipient.watcher {
                world.commands().server_trigger(ToClients {
                    targets: SendTargets::Single(ClientId::Client(recipient.client_entity)),
                    message: NoisePing {
                        pos: noise.pos,
                        radius: noise.radius,
                        at: noise.at,
                    },
                });
            }
            continue;
        }
        if !recipient.alive
            || recipient
                .pos
                .is_none_or(|pos| pos.distance(noise.pos) > rules::NOISE_REPLICATION_RANGE)
        {
            continue;
        }
        world.commands().server_trigger(ToClients {
            targets: SendTargets::Single(ClientId::Client(recipient.client_entity)),
            message: NoisePing {
                pos: noise.pos,
                radius: noise.radius,
                at: noise.at,
            },
        });
    }
}

pub fn record_damage(
    world: &mut World,
    attacker_squad: Option<u8>,
    victim_squad: Option<u8>,
    amount: f32,
) {
    if !world.resource::<ServerCfg>().mode.esports() || !amount.is_finite() || amount <= 0.0 {
        return;
    }
    let now = world.resource::<SimClock>().now;
    let mut pressure = world.resource_mut::<PressureRuntime>();
    let confirmed_noise = attacker_squad.and_then(|attacker| {
        pressure
            .noise
            .iter_mut()
            .rev()
            .find(|noise| noise.squad == Some(attacker) && now - noise.at <= 0.25)
            .map(|noise| noise.at)
    });
    if let Some(squad) = attacker_squad.and_then(|s| pressure.squads.get_mut(s as usize)) {
        squad
            .damage_dealt
            .push_back(DamageSample { at: now, amount });
        squad.last_activity_at = Some(now);
        if confirmed_noise.is_some() {
            squad.last_noise_engagement_at = Some(now);
        }
    }
    if let Some(squad) = victim_squad.and_then(|s| pressure.squads.get_mut(s as usize)) {
        squad.last_damage_at = Some(now);
        squad.last_activity_at = Some(now);
    }
}

pub fn record_objective(world: &mut World, squad: u8) {
    if !world.resource::<ServerCfg>().mode.esports() {
        return;
    }
    let now = world.resource::<SimClock>().now;
    if let Some(state) = world
        .resource_mut::<PressureRuntime>()
        .squads
        .get_mut(squad as usize)
    {
        state.last_objective_at = Some(now);
        state.last_activity_at = Some(now);
    }
}

pub fn tick_pressure(world: &mut World) {
    if !world.resource::<ServerCfg>().mode.esports() {
        return;
    }
    let in_progress = world
        .query_filtered::<&MatchInfo, ()>()
        .iter(world)
        .next()
        .is_some_and(|info| matches!(info.phase, MatchPhase::InProgress));
    if !in_progress {
        reset_if_needed(world);
        return;
    }

    let now = world.resource::<SimClock>().now;
    let (match_time, speed) = {
        let runtime = world.resource::<crate::esports_mode::EsportsRuntime>();
        (
            runtime.match_time,
            world.resource::<ServerCfg>().zone_speed.abs().max(0.01),
        )
    };
    let window = rules::SCENT_WINDOW / speed;
    let start_at = {
        let mut pressure = world.resource_mut::<PressureRuntime>();
        *pressure.match_start_at.get_or_insert(now - match_time)
    };
    let match_clock = match_time * speed;
    let zone_phase = world.resource::<MatchState>().last_zone_phase;
    let phase4_started = rules::endgame_started(zone_phase, esports::BEACON_PHASE);
    let phase = rules::eclipse_phase(match_clock);
    let phase_changed = {
        let mut pressure = world.resource_mut::<PressureRuntime>();
        if pressure.eclipse_phase == phase {
            false
        } else {
            pressure.eclipse_phase = phase;
            true
        }
    };
    if phase_changed {
        world.commands().server_trigger(ToClients {
            targets: SendTargets::All,
            message: EclipseChanged { phase },
        });
    }
    let endgame_started = {
        let mut pressure = world.resource_mut::<PressureRuntime>();
        if phase4_started && !pressure.endgame_announced {
            pressure.endgame_announced = true;
            true
        } else {
            false
        }
    };
    if endgame_started {
        world.commands().server_trigger(ToClients {
            targets: SendTargets::All,
            message: EndgameStarted,
        });
    }
    let eclipse_night = phase == rules::EclipsePhase::Night;

    let players = player_positions(world);
    let mut centroids = [None; esports::SQUAD_COUNT];
    let mut counts = [0u16; esports::SQUAD_COUNT];
    let mut sums = [Vec2::ZERO; esports::SQUAD_COUNT];
    let mut client_squads = std::collections::HashMap::<u64, u8>::new();
    for (client_id, squad, pos, alive) in &players {
        if let Some(squad) = squad {
            client_squads.insert(*client_id, *squad);
            if *alive && let Some(sum) = sums.get_mut(*squad as usize) {
                *sum += *pos;
                counts[*squad as usize] += 1;
            }
        }
    }
    for index in 0..esports::SQUAD_COUNT {
        if counts[index] > 0 {
            centroids[index] = Some(sums[index] / counts[index] as f32);
        }
    }
    mark_objective_activity(world, now, &client_squads);

    let recipients = recipients(world);
    let mut exposure_pings = Vec::new();
    let mut warnings = Vec::new();
    let mut levels = [ExposureLevel::Hidden; esports::SQUAD_COUNT];
    {
        let mut pressure = world.resource_mut::<PressureRuntime>();
        pressure
            .noise
            .retain(|noise| rules::noise_is_alive(now - noise.at));
        let movement_reset = rules::SCENT_MOVEMENT_RESET_WINDOW / speed;
        let start_inactive_at = start_at + rules::SCENT_START_AT / speed;
        for index in 0..esports::SQUAD_COUNT {
            let state = &mut pressure.squads[index];
            if let Some(pos) = centroids[index] {
                state.positions.push_back(PositionSample { at: now, pos });
            }
            state
                .positions
                .retain(|sample| now - sample.at <= window + movement_reset);
            state
                .damage_dealt
                .retain(|sample| now - sample.at <= window);

            let movement_origin = state
                .positions
                .iter()
                .rev()
                .find(|sample| now - sample.at >= movement_reset);
            if let (Some(pos), Some(origin)) = (centroids[index], movement_origin)
                && rules::meaningful_movement(pos.distance(origin.pos), now - origin.at)
            {
                state.last_activity_at = Some(now);
            }

            let damage_dealt: f32 = state.damage_dealt.iter().map(|sample| sample.amount).sum();
            let objective_recent = state.last_objective_at.is_some_and(|at| now - at <= window);
            let engagement_recent = state.last_damage_at.is_some_and(|at| now - at <= window)
                || state
                    .last_noise_engagement_at
                    .is_some_and(|at| now - at <= window);
            let movement_origin = state
                .positions
                .iter()
                .rev()
                .find(|sample| now - sample.at >= window);
            let displacement = match (centroids[index], movement_origin) {
                (Some(pos), Some(origin)) => pos.distance(origin.pos),
                _ => f32::MAX,
            };
            let window_complete = now - start_at >= window;
            let inactive = rules::inactive_conditions(
                damage_dealt,
                objective_recent,
                displacement,
                engagement_recent,
                window_complete,
            );
            let next_level = if inactive {
                let inactive_since = state
                    .last_activity_at
                    .unwrap_or(start_inactive_at)
                    .max(start_inactive_at);
                let inactive_for = (now - inactive_since).max(0.0) * speed;
                if rules::scent_warning_ready(inactive_for, eclipse_night) && !state.warned {
                    state.warned = true;
                    warnings.push(index as u8);
                }
                rules::exposure_level(inactive_for, eclipse_night)
            } else {
                state.warned = false;
                ExposureLevel::Hidden
            };

            if next_level == ExposureLevel::Hidden {
                state.last_ping_at = None;
            } else if state.exposure != next_level
                || state
                    .last_ping_at
                    .is_none_or(|at| match_clock - at >= rules::SCENT_PING_INTERVAL)
            {
                if let Some(pos) = centroids[index] {
                    let uncertainty_radius = match next_level {
                        ExposureLevel::Global => rules::SCENT_TIGHT_FUZZ_RADIUS,
                        _ => rules::SCENT_FUZZ_RADIUS,
                    };
                    exposure_pings.push((
                        index as u8,
                        next_level,
                        fuzz_position(pos, index as u8, match_clock, uncertainty_radius),
                        pos,
                        uncertainty_radius,
                    ));
                }
                state.last_ping_at = Some(match_clock);
            }
            state.exposure = next_level;
            levels[index] = next_level;
        }
    }

    for squad in warnings {
        send_squad_event(world, squad, ScentWarning { squad });
    }
    for (squad, level, pos, squad_center, uncertainty_radius) in exposure_pings {
        let ping = SquadExposurePing {
            squad,
            level,
            pos,
            uncertainty_radius,
        };
        let global = level == ExposureLevel::Global;
        for recipient in &recipients {
            if recipient.watcher {
                send_single(world, recipient.client_entity, ping);
                continue;
            }
            if !recipient.alive || recipient.squad == Some(squad) {
                continue;
            }
            if global
                || recipient
                    .pos
                    .is_some_and(|p| p.distance(squad_center) <= rules::SCENT_LOCAL_RADIUS)
            {
                send_single(world, recipient.client_entity, ping);
            }
        }
    }

    let mut info_query: QueryState<&mut EsportsInfo> = world.query();
    for mut info in info_query.iter_mut(world) {
        for (index, level) in levels.iter().copied().enumerate() {
            if info.squad_exposure.get(index).copied() != Some(level) {
                if let Some(slot) = info.squad_exposure.get_mut(index) {
                    *slot = level;
                }
            }
        }
        info.eclipse_phase = phase;
    }
}

fn reset_if_needed(world: &mut World) {
    let phase = world.resource::<PressureRuntime>().eclipse_phase;
    if phase != rules::EclipsePhase::Clear {
        world.commands().server_trigger(ToClients {
            targets: SendTargets::All,
            message: EclipseChanged {
                phase: rules::EclipsePhase::Clear,
            },
        });
    }
    world.resource_mut::<PressureRuntime>().reset();
    let mut q: QueryState<&mut EsportsInfo> = world.query();
    for mut info in q.iter_mut(world) {
        info.eclipse_phase = rules::EclipsePhase::Clear;
        info.squad_exposure.fill(ExposureLevel::Hidden);
    }
}

fn mark_objective_activity(
    world: &mut World,
    now: f32,
    client_squads: &std::collections::HashMap<u64, u8>,
) {
    let mut active = Vec::new();
    let mut cores: QueryState<&RelayCore> = world.query();
    for core in cores.iter(world) {
        match core.state {
            RelayCoreState::Carried => {
                if let Some(squad) = core
                    .carrier_client_id
                    .and_then(|id| client_squads.get(&id).copied())
                {
                    active.push(squad);
                }
            }
            _ if core.channel > 0.0 => {
                if let Some(squad) = core.channel_squad {
                    active.push(squad);
                }
            }
            _ => {}
        }
    }
    let mut info: QueryState<&EsportsInfo> = world.query();
    for info in info.iter(world) {
        if info.beacon_progress > 0.0
            && let Some(squad) = info.beacon_progress_squad
        {
            active.push(squad);
        }
    }
    let mut pressure = world.resource_mut::<PressureRuntime>();
    for squad in active {
        if let Some(state) = pressure.squads.get_mut(squad as usize) {
            state.last_objective_at = Some(now);
            state.last_activity_at = Some(now);
        }
    }
}

fn player_positions(world: &mut World) -> Vec<(u64, Option<u8>, Vec2, bool)> {
    let mut q: QueryState<(&Player, &NetTransform, &PlayerState, &Sim, Option<&Squad>)> =
        world.query();
    let mut players = q
        .iter(world)
        .filter(|(_, _, state, sim, _)| {
            sim.in_match && matches!(**state, PlayerState::Alive | PlayerState::Dropping)
        })
        .map(|(player, net, state, _, squad)| {
            (
                player.client_id,
                squad.map(|s| s.0),
                Vec2::new(net.pos.x, net.pos.z),
                *state == PlayerState::Alive,
            )
        })
        .collect::<Vec<_>>();
    players.sort_by_key(|(client_id, _, _, _)| *client_id);
    players
}

fn recipients(world: &mut World) -> Vec<Recipient> {
    let mut q: QueryState<(
        &Sim,
        &PlayerState,
        Option<&NetTransform>,
        Option<&Squad>,
        Option<&Watcher>,
    )> = world.query();
    let mut recipients = q
        .iter(world)
        .map(|(sim, state, net, squad, watcher)| Recipient {
            client_entity: sim.client_entity,
            pos: net.map(|n| Vec2::new(n.pos.x, n.pos.z)),
            squad: squad.map(|s| s.0),
            alive: sim.in_match && matches!(*state, PlayerState::Alive | PlayerState::Dropping),
            watcher: watcher.is_some(),
        })
        .collect::<Vec<_>>();
    recipients.sort_by_key(|recipient| recipient.client_entity.index());
    recipients
}

fn send_squad_event<E: Event + Clone>(world: &mut World, squad: u8, message: E) {
    for recipient in recipients(world)
        .into_iter()
        .filter(|recipient| recipient.squad == Some(squad))
    {
        send_single(world, recipient.client_entity, message.clone());
    }
}

fn send_single<E: Event>(world: &mut World, client_entity: Entity, message: E) {
    world.commands().server_trigger(ToClients {
        targets: SendTargets::Single(ClientId::Client(client_entity)),
        message,
    });
}

fn fuzz_position(pos: Vec2, squad: u8, clock: f32, radius: f32) -> Vec2 {
    let pulse = (clock / rules::SCENT_PING_INTERVAL).floor() as u64;
    let seed = pulse
        .wrapping_mul(0x9e37_79b9)
        .wrapping_add(u64::from(squad) * 0x85eb_ca6b);
    let angle = (seed % 65_521) as f32 / 65_521.0 * std::f32::consts::TAU;
    let offset = (seed.rotate_left(17) % 10_001) as f32 / 20_002.0 * radius;
    pos + Vec2::new(angle.cos(), angle.sin()) * offset
}
