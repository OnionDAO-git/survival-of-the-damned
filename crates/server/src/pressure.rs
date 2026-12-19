//! Esports-only, sampled after authoritative movement/combat/objectives. Replicate only
//! visible hazards and the public eclipse phase. Private team state and coarse contact
//! reports are delivered per connection; admitted watch-only seats get the caster feed.
use super::*;
use sotd_shared::pressure::*;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Resource, Default)]
pub(super) struct Pressure {
    active: bool,
    bucket: Option<u32>,
    trails: BTreeMap<Team, Trail>,
    combat: BTreeMap<Team, (f32, bool)>,
    objectives: BTreeSet<Team>,
    delivered: BTreeMap<(Entity, Team), Stage>,
    noise: VecDeque<(Entity, Noise)>,
    unsent: usize,
    hunts: BTreeMap<Team, Hunt>,
    endgame_announced: bool,
}
struct Hunt {
    entity: Entity,
    axis: Vec2,
    coordinate: f32,
    next_bite: f32,
    decoy: Option<(Vec2, f32)>,
}

#[cfg(test)]
pub(super) fn queued_noise(world: &World) -> usize {
    world.resource::<Pressure>().noise.len()
}

/// Lure the nearest *existing* hunter. Keep it on its traversable avenue: a
/// decoy off the lane attracts it to the nearest point on the lane, not through walls.
pub(super) fn divert(world: &mut World, pos: Vec2, until: f32) -> bool {
    let Some(mut pressure) = world.get_resource_mut::<Pressure>() else { return false };
    let Some(hunt) = pressure.hunts.values_mut().min_by(|a, b|
        (a.axis * a.coordinate).distance_squared(pos).total_cmp(&(b.axis * b.coordinate).distance_squared(pos))
    ) else { return false };
    hunt.decoy = Some((pos, until));
    true
}
fn team(world: &World, entity: Entity) -> Option<Team> {
    world
        .get::<Squad>(entity)
        .map(|s| Team::Squad(s.0))
        .or_else(|| world.get::<Player>(entity).map(|p| Team::Solo(p.client_id)))
}
pub(super) fn pvp(world: &mut World, shooter: Entity, victim: Entity, amount: f32) {
    let (Some(s), Some(v)) = (team(world, shooter), team(world, victim)) else {
        return;
    };
    let mut p = world.resource_mut::<Pressure>();
    p.combat.entry(s).or_default().0 += amount;
    p.combat.entry(v).or_default().1 = true;
}
pub(super) fn gunshot(world: &mut World, shooter: Entity, pos: Vec2, weapon: WeaponKind) {
    if weapon == WeaponKind::CompoundBow || !world.resource::<ServerCfg>().mode.esports() {
        return;
    }
    let at = world.resource::<EsportsRuntime>().match_time;
    let mut p = world.resource_mut::<Pressure>();
    // Enough for 48 full-auto shooters over the ten-second lifetime. Draining the
    // delivery cursor never replays an old sound to a player who just walked closer.
    if p.noise.len() == 8192 {
        p.noise.pop_front();
    }
    p.noise.push_back((
        shooter,
        Noise {
            pos,
            radius: noise_radius(weapon),
            at,
        },
    ));
    p.unsent = (p.unsent + 1).min(p.noise.len());
}
fn target(client: Entity) -> SendTargets {
    SendTargets::Single(ClientId::Client(client))
}

pub(super) fn tick(world: &mut World) {
    if !world.resource::<ServerCfg>().mode.esports() {
        return;
    }
    let playing = world
        .query::<&MatchInfo>()
        .iter(world)
        .any(|m| matches!(m.phase, MatchPhase::InProgress));
    if !playing {
        if world.resource::<Pressure>().active {
            let old = std::mem::take(&mut *world.resource_mut::<Pressure>());
            for hunt in old.hunts.values() {
                world.despawn(hunt.entity);
            }
            let ids: Vec<_> = world.query_filtered::<Entity, With<Eclipse>>().iter(world).collect();
            for e in ids {
                world.entity_mut(e).remove::<(Eclipse, ContactClock)>();
            }
        }
        return;
    }
    let now = world.resource::<EsportsRuntime>().match_time;
    let Some((info, old, beacon, paced)) = world
        .query::<(Entity, Option<&Eclipse>, &EsportsInfo)>()
        .iter(world)
        .next()
        .map(|(e, old, i)| (e, old.copied(), i.beacon_progress_squad, i.match_time))
    else {
        return;
    };
    let phase = eclipse(true, paced);
    if old != Some(phase) {
        world.entity_mut(info).insert(phase);
        info!("pressure eclipse {phase:?} (pacing clock {paced:.1}s)");
    }
    let phase4_started = endgame_started(
        world.resource::<MatchState>().last_zone_phase,
        esports::BEACON_PHASE,
    );
    let announce_endgame = {
        let mut pressure = world.resource_mut::<Pressure>();
        if phase4_started && !pressure.endgame_announced {
            pressure.endgame_announced = true;
            true
        } else {
            false
        }
    };
    if announce_endgame {
        world.commands().server_trigger(ToClients {
            targets: SendTargets::All,
            message: EndgameStarted,
        });
    }
    world.resource_scope(|world, mut p: Mut<Pressure>| {
        p.active = true;
        p.objectives.extend(
            world
                .resource::<EsportsRuntime>()
                .channels
                .iter()
                .map(|c| Team::Squad(c.squad)),
        );
        p.objectives.extend(beacon.map(Team::Squad));
        p.objectives.extend(
            world
                .query_filtered::<(Entity, &PlayerState), With<CarryingCore>>()
                .iter(world)
                .filter(|(_, s)| **s == PlayerState::Alive)
                .filter_map(|(e, _)| team(world, e)),
        );
        let bucket = (now / SAMPLE) as u32;
        if p.bucket == Some(bucket) {
            return;
        }
        p.bucket = Some(bucket);
        world.entity_mut(info).insert(ContactClock(bucket as f32 * SAMPLE));
        evaluate(world, &mut p, bucket as f32 * SAMPLE, phase, paced);
    });
}

fn evaluate(world: &mut World, p: &mut Pressure, t: f32, phase: Eclipse, paced: f32) {
    let people = player_snapshots(world);
    let mut living: BTreeMap<Team, Vec<PlayerSnap>> = BTreeMap::new();
    let mut listeners = Vec::new();
    for person in people {
        let Some(sim) = world.get::<Sim>(person.entity) else {
            continue;
        };
        if !sim.joined {
            continue;
        }
        let key = person.squad.map(Team::Squad).unwrap_or(Team::Solo(person.client_id));
        let watch = sim.join_index.is_none() && world.get::<Watcher>(person.entity).is_some();
        let alive = person.in_match && person.state == PlayerState::Alive;
        if alive {
            living.entry(key).or_default().push(person);
        }
        if watch || alive {
            listeners.push((sim.client_entity, person, key, watch));
        }
    }
    while p.noise.front().is_some_and(|(_, n)| t - n.at >= NOISE_LIFE) {
        p.noise.pop_front();
    }
    let first = p.noise.len().saturating_sub(p.unsent);
    for (client, person, _, watch) in &listeners {
        let audible: Vec<_> = p
            .noise
            .range(first..)
            .filter(|(shooter, n)| {
                *shooter != person.entity && n.live(t) && (*watch || in_range(n.pos, person.pos.xz(), n.radius))
            })
            .map(|(_, n)| Noise { pos: fuzz(n.pos), ..*n })
            .collect();
        // Bounded batches also keep a full-lobby volley below the transport MTU.
        for batch in audible.chunks(32) {
            world.commands().server_trigger(ToClients {
                targets: target(*client),
                message: NoiseBatch(batch.to_vec()),
            });
        }
    }
    p.unsent = 0;
    let objectives = std::mem::take(&mut p.objectives);
    let combat = std::mem::take(&mut p.combat);
    if !evaluating(true, paced) {
        return;
    }
    p.trails.retain(|k, _| living.contains_key(k));
    let mut deliveries = BTreeMap::new();
    let mut hunting = BTreeSet::new();
    for (&key, members) in &living {
        let center = members.iter().map(|m| m.pos.xz()).sum::<Vec2>() / members.len() as f32;
        let (dealt, hit) = combat.get(&key).copied().unwrap_or_default();
        let trail = p.trails.entry(key).or_default();
        let previous = trail.stage;
        trail.sample(t, center, dealt, hit, objectives.contains(&key), phase);
        let stage = trail.stage;
        if stage != previous {
            info!("pressure {key:?}: {previous:?} -> {stage:?}");
        }
        let ping = trail.ping_due(t);
        let global = stage == Stage::Exposed;
        let uncertainty_radius = if global {
            TIGHT_FUZZ_RADIUS
        } else {
            FUZZ_RADIUS
        };
        for &(client, person, own, watch) in &listeners {
            if (own == key && !watch || watch && stage >= Stage::Hunted) && stage != Stage::Clear {
                deliveries.insert((client, key), stage);
            }
            if ping
                && (watch
                    || own != key
                        && (global || in_range(center, person.pos.xz(), PING_RANGE)))
            {
                world.commands().server_trigger(ToClients {
                    targets: target(client),
                    message: ExposurePing {
                        team: key,
                        center: fuzz_with_radius(center, uncertainty_radius),
                        at: t,
                        uncertainty_radius,
                    },
                });
            }
        }
        if phase == Eclipse::Night && stage >= Stage::Hunted {
            hunting.insert(key);
            let hunt = p.hunts.entry(key).or_insert_with(|| {
                let axis = if center.x.abs() >= center.y.abs() {
                    Vec2::X
                } else {
                    Vec2::Y
                };
                let axis = if center.dot(axis) >= 0. { axis } else { -axis };
                let coordinate = HUNT_REACH;
                Hunt {
                    entity: world.spawn(Predator(axis * coordinate)).id(),
                    axis,
                    coordinate,
                    next_bite: t + BITE_COOLDOWN,
                    decoy: None,
                }
            });
            // Sweep through the coarse contact instead of stopping on the exact target.
            let sweep = if (t / 4.) as u32 % 2 == 0 { 10. } else { -10. };
            let decoy = hunt.decoy.filter(|(_, until)| t < *until);
            let goal = decoy.map_or_else(|| fuzz(center).dot(hunt.axis) + sweep, |(pos, _)| pos.dot(hunt.axis))
                .clamp(HUNT_INNER, HUNT_REACH);
            let step = HUNT_SPEED * SAMPLE;
            hunt.coordinate += (goal - hunt.coordinate).clamp(-step, step);
            let pos = hunt.axis * hunt.coordinate;
            world.entity_mut(hunt.entity).insert(Predator(pos));
            if decoy.is_none() && t >= hunt.next_bite {
                // Deterministic nearest marked squad member, using 3-D contact (no biting
                // players on a roof above the avenue). Hazards aren't combat/score targets.
                if let Some(victim) = members
                    .iter()
                    .filter(|m| m.pos.distance(Vec3::new(pos.x, 0., pos.y)) <= BITE_RANGE)
                    .min_by(|a, b| {
                        a.pos
                            .xz()
                            .distance_squared(pos)
                            .total_cmp(&b.pos.xz().distance_squared(pos))
                    })
                {
                    damage::predator_attack(world, victim.entity);
                    hunt.next_bite = t + BITE_COOLDOWN;
                }
            }
        }
    }
    p.hunts.retain(|key, h| {
        if hunting.contains(key) {
            true
        } else {
            world.despawn(h.entity);
            false
        }
    });
    for (&(client, key), &stage) in &deliveries {
        if p.delivered.get(&(client, key)) != Some(&stage) {
            world.commands().server_trigger(ToClients {
                targets: target(client),
                message: ScentStatus { team: key, stage },
            });
        }
    }
    for &(client, key) in p.delivered.keys() {
        if !deliveries.contains_key(&(client, key)) && world.get::<ConnectedClient>(client).is_some() {
            world.commands().server_trigger(ToClients {
                targets: target(client),
                message: ScentStatus {
                    team: key,
                    stage: Stage::Clear,
                },
            });
        }
    }
    p.delivered = deliveries;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stationary_firing_team_attracts_an_unscored_corridor_hazard_only_at_night() {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            bevy::state::app::StatesPlugin,
            RepliconPlugins,
            ProtocolPlugin,
        ))
        .init_resource::<Pressure>()
        .init_resource::<SimClock>()
        .init_resource::<EsportsRuntime>()
        .init_resource::<DamageLedger>()
        .insert_resource(ServerCfg {
            port: 0,
            min_players: 2,
            lobby_countdown: 0.,
            zone_speed: 1.,
            relay_unlock_at: 120.,
            seed: 7,
            mode: GameMode::Esports,
            private: false,
        });
        app.finish();
        app.cleanup();
        let w = app.world_mut();
        let client = w.spawn_empty().id();
        let caster = w.spawn_empty().id();
        w.spawn((
            Watcher,
            Sim {
                joined: true,
                ..Sim::pending(caster)
            },
            Player {
                client_id: 2,
                name: String::new(),
                is_bot: false,
            },
            PlayerState::Spectating,
            NetTransform::default(),
        ));
        let target = Vec3::X * 140.;
        let actor = w
            .spawn((
                Sim {
                    in_match: true,
                    joined: true,
                    ..Sim::pending(client)
                },
                Player {
                    client_id: 1,
                    name: String::new(),
                    is_bot: false,
                },
                Squad(1),
                PlayerState::Alive,
                NetTransform {
                    pos: target,
                    ..default()
                },
                Shield(1.),
                Health(100.),
                PlayerScore::default(),
            ))
            .id();
        // A real accepted-shot hook every sample, but no PvP damage.
        for i in 0..=210 {
            let t = i as f32 * SAMPLE;
            w.resource_mut::<EsportsRuntime>().match_time = t;
            gunshot(w, actor, target.xz(), WeaponKind::Pistol);
            w.resource_scope(|w, mut pressure: Mut<Pressure>| {
                evaluate(w, &mut pressure, t, Eclipse::Day, START + t);
                assert!(pressure.hunts.is_empty());
                assert!(pressure.noise.iter().all(|(_, n)| n.live(t)));
                assert_eq!(pressure.unsent, 0);
                if t == WINDOW {
                    assert_eq!(pressure.delivered.get(&(client, Team::Squad(1))), Some(&Stage::Scent));
                    assert!(!pressure.delivered.contains_key(&(caster, Team::Squad(1))));
                }
                if t == HUNT_AT {
                    assert_eq!(pressure.delivered.get(&(caster, Team::Squad(1))), Some(&Stage::Hunted));
                }
            });
        }
        assert_eq!(
            w.resource::<Pressure>().delivered[&(client, Team::Squad(1))],
            Stage::Exposed
        );
        for i in 211..=234 {
            if i == 212 {
                assert!(divert(w, Vec2::ZERO, 216. * SAMPLE));
            }
            w.resource_scope(|w, mut pressure: Mut<Pressure>| {
                evaluate(w, &mut pressure, i as f32 * SAMPLE, Eclipse::Night, 540.);
            });
            let Predator(pos) = w.query::<&Predator>().single(w).unwrap();
            assert_eq!(pos.y, 0.);
            assert!(pos.x.abs() <= HUNT_REACH);
            if i == 215 {
                assert!(pos.x < 137., "hunter should leave the marked squad for the thumper");
            }
        }
        assert!(w.get::<Health>(actor).unwrap().0 < 100.);
        assert_eq!(w.get::<Shield>(actor).unwrap().0, 0.);
        assert!(w.resource::<DamageLedger>().by_victim.is_empty());
        assert_eq!(w.get::<PlayerScore>(actor).unwrap().damage_dealt, 0.);
        // Old PvP damage cannot turn a later predator kill into elimination credit.
        // Recent PvP attribution is covered by the lifecycle tests.
        w.get_mut::<Health>(actor).unwrap().0 = 1.;
        w.resource_mut::<SimClock>().now = esports::DAMAGE_CREDIT_ZONE_GRACE + 0.1;
        w.resource_mut::<DamageLedger>().record(
            actor,
            DamageRecord {
                attacker_client_id: 3,
                attacker_squad: 0,
                amount: 5.,
                at: 0.,
            },
            esports::DAMAGE_CREDIT_WINDOW,
        );
        for i in 235..=270 {
            w.resource_scope(|w, mut pressure: Mut<Pressure>| {
                evaluate(w, &mut pressure, i as f32 * SAMPLE, Eclipse::Night, 540.);
            });
        }
        assert_eq!(w.get::<PlayerState>(actor), Some(&PlayerState::Dead));
        assert_eq!(w.get::<PlayerScore>(actor).unwrap().elimination_credit, 0.);
        assert!(w.resource::<DamageLedger>().by_victim.is_empty());
        assert!(w.query::<&Predator>().iter(w).next().is_none());
    }
}
