//! Fixed competitive pads, finite floor pickups, and server-swept rocket flight.
use super::*;
use sotd_shared::power::*;

#[derive(Component, Clone, Copy)]
struct Flight {
    shooter: Entity,
    dir: Vec3,
    remaining: f32,
}
#[derive(Component)]
struct Expires(f32);

/// One refreshable burn per victim, owned by the latest successful incendiary hit.
#[derive(Component, Clone, Copy)]
pub(super) struct Burn {
    shooter: Entity,
    until: f32,
    last: f32,
}

pub(super) fn ignite(world: &mut World, victim: Entity, shooter: Entity) {
    let now = world.resource::<SimClock>().now;
    if matches!(world.get::<PlayerState>(victim), Some(PlayerState::Alive | PlayerState::Downed)) {
        world.entity_mut(victim).insert(Burn { shooter, until: now + 3., last: now });
    }
}

pub(super) fn tick_burn(world: &mut World, victim: Entity, now: f32) {
    let Some(burn) = world.get::<Burn>(victim).copied() else { return };
    if !matches!(world.get::<PlayerState>(victim), Some(PlayerState::Alive | PlayerState::Downed))
        || world.get::<Player>(burn.shooter).is_none()
    {
        world.entity_mut(victim).remove::<Burn>();
        return;
    }
    let elapsed = (now.min(burn.until) - burn.last).max(0.);
    // Advance before resolution: a death may remove the component.
    world.get_mut::<Burn>(victim).unwrap().last = now;
    if elapsed > 0. {
        resolve_damage(world, burn.shooter, WeaponKind::IncendiaryHeavy, Vec3::ZERO, Vec3::ZERO,
            vec![(victim, false, 6. * elapsed)], true);
    }
    if now >= burn.until || world.get::<PlayerState>(victim) == Some(&PlayerState::Dead) {
        world.entity_mut(victim).remove::<Burn>();
    }
}

fn tick_burns(world: &mut World) {
    let now = world.resource::<SimClock>().now;
    let victims: Vec<_> = world.query_filtered::<Entity, With<Burn>>().iter(world).collect();
    for victim in victims {
        tick_burn(world, victim, now);
    }
}

pub(super) fn clear(world: &mut World) {
    let victims: Vec<_> = world.query_filtered::<Entity, With<Burn>>().iter(world).collect();
    for victim in victims {
        world.entity_mut(victim).remove::<Burn>();
    }
    let mut q = world.query_filtered::<Entity, Or<(With<PowerPad>, With<Flight>, With<Expires>)>>();
    for e in q.iter(world).collect::<Vec<_>>() {
        world.despawn(e);
    }
}

pub(super) fn setup(world: &mut World) {
    clear(world);
    let map = world.resource::<WorldMap>();
    let forest = landmark_or_anchor(map, "Sunken Doric Temple", esports::FinalArena::Forest);
    let snow = landmark_or_anchor(map, "Arctic Radome Array", esports::FinalArena::Snow);
    // Opposite the relay vaults, without consuming or perturbing the loot RNG.
    let spots = [
        forest - Vec2::X * 15.,
        snow + Vec2::Y * 13.,
        map.ground_zero,
        landmark_or_anchor(map, "Crown Spire", esports::FinalArena::Loop) + Vec2::X * 14.,
        landmark_or_anchor(map, "Ranger Lookout Tower", esports::FinalArena::Forest) + Vec2::X * 10.,
        landmark_or_anchor(map, "Sector-4 Fallout Bunker", esports::FinalArena::Wasteland) - Vec2::Y * 12.,
    ]
    .map(|p| {
        let spot = open_spot_near(map, p, 48., |q| map.is_open_spot(q, 1.5));
        assert!(map.is_open_spot(spot, 1.5), "no open power pad near {p}");
        spot
    });
    for (weapon, pos) in PAD_WEAPONS.into_iter().zip(spots) {
        world.spawn(PowerPad::new(weapon, Vec3::new(pos.x, 0., pos.y)));
    }
}

pub(super) fn tick(world: &mut World) {
    if !world.resource::<ServerCfg>().mode.esports()
        || !world
            .query::<&MatchInfo>()
            .iter(world)
            .any(|m| matches!(m.phase, MatchPhase::InProgress))
    {
        return;
    }
    let Some(clock) = world.get_resource::<endgame::Endgame>() else {
        return;
    };
    let now = clock.seconds() as f32;
    advance_pads(world, now);
    expire_drops(world, now);
    tick_flights(world);
    tick_burns(world);
}

fn advance_pads(world: &mut World, now: f32) {
    let pads: Vec<_> = world
        .query::<(Entity, &PowerPad)>()
        .iter(world)
        .map(|(e, p)| (e, *p))
        .collect();
    for (e, mut pad) in pads {
        let old = pad;
        pad.advance(now);
        if old.state != pad.state {
            info!("power {:?} {} at {:.1}", pad.state, pad.weapon.name(), now);
            replay::event(
                world,
                || serde_json::json!({"type":"power_pad", "weapon":pad.weapon, "state":pad.state, "due":pad.due}),
            );
            world.commands().server_trigger(ToClients {
                targets: SendTargets::All,
                message: PadNotice {
                    weapon: pad.weapon,
                    available: pad.state == PadState::Available,
                },
            });
        }
        if pad.state == PadState::Available {
            let player = world
                .query::<(Entity, &Player, &Sim, &PlayerState, &NetTransform, &Loadout)>()
                .iter(world)
                .filter(|(_, _, sim, s, n, _)| {
                    sim.in_match
                        && **s == PlayerState::Alive
                        && n.pos.distance(pad.pos) <= PICKUP_RANGE
                })
                .min_by(|a, b| {
                    a.4.pos
                        .distance_squared(pad.pos)
                        .total_cmp(&b.4.pos.distance_squared(pad.pos))
                        .then(a.1.client_id.cmp(&b.1.client_id))
                })
                .map(|(e, p, _, _, n, _)| (e, p.client_id, n.pos));
            if let Some((player, id, pos)) = player {
                let mut lo = world.get_mut::<Loadout>(player).unwrap();
                let slot = lo
                    .slots
                    .iter()
                    .position(Option::is_none)
                    .unwrap_or(lo.active as usize);
                let displaced = lo.slots[slot].map(|w| LootKind::Weapon(w, lo.mags[slot]));
                lo.slots[slot] = Some(pad.weapon);
                lo.mags[slot] = pad.weapon.stats().mag;
                lo.active = slot as u8;
                lo.reloading = false;
                if pad.weapon == WeaponKind::TacticalDmr {
                    // The normal-reloading Crown kit is useful even to an empty-handed bot.
                    lo.reserve = lo.reserve.saturating_add(16);
                    lo.medkits = lo.medkits.saturating_add(1).min(2);
                }
                world.get_mut::<Sim>(player).unwrap().reload_end = None;
                if let Some(kind) = displaced {
                    world.spawn(LootItem { pos, kind });
                }
                pad.taken(now);
                replay::event(
                    world,
                    || serde_json::json!({"type":"power_pickup", "weapon":pad.weapon, "id":id.to_string(), "state":pad.state, "due":pad.due}),
                );
                info!(
                    "power pickup {} by {} at {:.1}; {:?} due {:.1}",
                    pad.weapon.name(),
                    id,
                    now,
                    pad.state,
                    pad.due
                );
            }
        }
        if pad != old {
            *world.get_mut::<PowerPad>(e).unwrap() = pad;
        }
    }
}

fn expire_drops(world: &mut World, now: f32) {
    let new: Vec<_> = world
        .query_filtered::<(Entity, &LootItem), Without<Expires>>()
        .iter(world)
        .filter(|(_, l)| matches!(l.kind,LootKind::Weapon(w,_) if w.limited()))
        .map(|(e, _)| e)
        .collect();
    for e in new {
        world.entity_mut(e).insert(Expires(now + DROP_LIFE));
    }
    let expired: Vec<_> = world
        .query::<(Entity, &Expires, &LootItem)>()
        .iter(world)
        .filter(|(_, t, _)| now >= t.0)
        .map(|(e, _, l)| (e, l.kind))
        .collect();
    for (e, kind) in expired {
        world.despawn(e);
        info!("power drop expired {kind:?} at {now:.1}");
    }
}

pub(super) fn launch(world: &mut World, shooter: Entity, pos: Vec3, dir: Vec3) {
    world.spawn((
        RocketPos(pos),
        Flight {
            shooter,
            dir,
            remaining: WeaponKind::RocketLauncher.stats().range,
        },
    ));
}

fn tick_flights(world: &mut World) {
    let rockets: Vec<_> = world
        .query::<(Entity, &RocketPos, &Flight)>()
        .iter(world)
        .map(|(e, p, f)| (e, p.0, *f))
        .collect();
    for (entity, pos, flight) in rockets {
        let shooter = flight.shooter;
        if world.get::<Player>(shooter).is_none() {
            world.despawn(entity);
            continue;
        }
        let team = world.get::<Squad>(shooter).map(|s| s.0);
        let distance = (ROCKET_SPEED * TICK_DT).min(flight.remaining);
        let targets: Vec<_> = world
            .query::<(Entity, &NetTransform, &PlayerState, Option<&Squad>)>()
            .iter(world)
            .filter(|(e, _, s, t)| {
                matches!(**s, PlayerState::Alive | PlayerState::Downed)
                    && (*e == shooter || team.is_none() || t.map(|s| s.0) != team)
            })
            .map(|(e, n, _, _)| (e, n.pos))
            .collect();
        let wall = raycast_world(world.resource::<WorldMap>(), pos, flight.dir, distance);
        let limit = wall.map_or(distance, |h| h.dist);
        let direct = targets
            .iter()
            .filter(|(e, _)| *e != shooter)
            .filter_map(|(e, p)| raycast_player(pos, flight.dir, limit, *p).map(|(d, _)| (*e, d)))
            .min_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
        let at = pos + flight.dir * direct.map_or(limit, |(_, d)| d);
        if direct.is_some() || wall.is_some() || distance >= flight.remaining {
            world.despawn(entity);
            let mut hits = Vec::new();
            for (e, p) in targets {
                let hit = direct.is_some_and(|(id, _)| id == e);
                let dist = if hit {
                    0.
                } else {
                    (p + Vec3::Y * (PLAYER_HEIGHT * 0.5)).distance(at)
                };
                let dmg = splash(dist)
                    + if hit {
                        WeaponKind::RocketLauncher.stats().damage
                    } else {
                        0.
                    };
                if dmg > 0. {
                    hits.push((e, false, dmg));
                }
            }
            resolve_volley(world, shooter, WeaponKind::RocketLauncher, pos, at, hits);
        } else {
            world.get_mut::<Flight>(entity).unwrap().remaining -= distance;
            world.get_mut::<RocketPos>(entity).unwrap().0 = at;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn arena() -> App {
        let mut a = App::new();
        a.add_plugins((
            MinimalPlugins,
            bevy::state::app::StatesPlugin,
            RepliconPlugins.set(ServerPlugin::new(PostUpdate)),
            ProtocolPlugin,
        ))
        .insert_resource(ServerCfg {
            mode: GameMode::Esports,
            port: 0,
            min_players: 1,
            lobby_countdown: 0.,
            zone_speed: 1.,
            relay_unlock_at: 120.,
            seed: 3,
            private: false,
        })
        .insert_resource(WorldMap::from_obstacles(3, vec![], vec![]))
        .insert_resource(ServerRng(SplitMix64::new(3)))
        .init_resource::<EsportsRuntime>()
        .init_resource::<SimClock>()
        .init_resource::<DamageLedger>()
        .init_resource::<pressure::Pressure>();
        a.finish();
        a.cleanup();
        a
    }
    fn player(w: &mut World, id: u64, team: u8, pos: Vec3) -> Entity {
        let client = w.spawn_empty().id();
        w.spawn((
            Player {
                name: id.to_string(),
                client_id: id,
                is_bot: false,
            },
            Sim {
                in_match: true,
                ..Sim::pending(client)
            },
            Squad(team),
            PlayerState::Alive,
            NetTransform { pos, ..default() },
            Health(300.),
            Shield(0.),
            Loadout::default(),
            Kills::default(),
            PlayerScore::default(),
        ))
        .id()
    }

    fn equip(w: &mut World, shooter: Entity, weapon: WeaponKind) {
        w.entity_mut(shooter).insert(Loadout {
            slots: [Some(weapon), None], mags: [weapon.stats().mag, 0], ..default()
        });
    }

    fn fire_at(w: &mut World, shooter: Entity, target: Entity, head: bool) {
        let origin = w.get::<NetTransform>(shooter).unwrap().pos + Vec3::Y * MUZZLE_HEIGHT;
        let target = w.get::<NetTransform>(target).unwrap().pos
            + Vec3::Y * if head { PLAYER_HEIGHT - 0.05 } else { MUZZLE_HEIGHT };
        let client = ClientId::Client(w.get::<Sim>(shooter).unwrap().client_entity);
        process_fire(w, client, Fire { origin, dir: (target - origin).normalize() });
    }

    fn live(w: &mut World) {
        w.spawn(MatchInfo { phase: MatchPhase::InProgress, total: 4, alive: 4, seed: 3 });
    }

    #[test]
    fn accepted_dmr_and_bow_exact_head_and_distance_rules() {
        for (weapon, distance, head) in [
            (WeaponKind::TacticalDmr, 50., false),
            (WeaponKind::TacticalDmr, 50., true),
            (WeaponKind::TacticalDmr, 135., false),
            (WeaponKind::TacticalDmr, 135., true),
            (WeaponKind::TacticalDmr, 180., false),
            (WeaponKind::TacticalDmr, 180., true),
            (WeaponKind::CompoundBow, 50., false),
            (WeaponKind::CompoundBow, 50., true),
        ] {
            let mut app = arena();
            let w = app.world_mut();
            live(w);
            let shooter = player(w, 1, 0, Vec3::ZERO);
            let target = player(w, 2, 1, Vec3::X * distance);
            equip(w, shooter, weapon);
            let origin = Vec3::Y * MUZZLE_HEIGHT;
            let aim = Vec3::X * distance + Vec3::Y * if head { PLAYER_HEIGHT - 0.05 } else { MUZZLE_HEIGHT };
            let (hit_distance, actual_head) = raycast_player(origin, (aim - origin).normalize(), 200., Vec3::X * distance).unwrap();
            assert_eq!(actual_head, head);
            let expected = if weapon == WeaponKind::TacticalDmr {
                34. * (1. - 0.2 * ((hit_distance - 100.) / 70.).clamp(0., 1.))
                    * if head { 1.75 } else { 1. }
            } else { 45. * if head { 2. } else { 1. } };
            fire_at(w, shooter, target, head);
            assert!((w.get::<Health>(target).unwrap().0 - (300. - expected)).abs() < 0.001,
                "{weapon:?} {distance} head={head}: actual={} expected={expected}", 300. - w.get::<Health>(target).unwrap().0);
            assert!((w.get::<PlayerScore>(shooter).unwrap().damage_dealt - expected).abs() < 0.001);
            assert_eq!(w.get::<Loadout>(shooter).unwrap().mags[0], weapon.stats().mag - 1);
        }
    }

    #[test]
    fn bow_is_deterministic_silent_and_emits_no_shot_event() {
        use bevy_replicon::test_app::{ServerTestAppExt, TestClientEntity};
        #[derive(Resource, Default)]
        struct Received { shots: usize, hits: usize }
        let mut server = arena();
        let mut client = App::new();
        client.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin, RepliconPlugins, ProtocolPlugin))
            .init_resource::<Received>()
            .add_observer(|_: On<ShotFired>, mut r: ResMut<Received>| r.shots += 1)
            .add_observer(|_: On<HitMarker>, mut r: ResMut<Received>| r.hits += 1);
        client.finish();
        client.cleanup();
        server.connect_client(&mut client);
        let owner = **client.world().resource::<TestClientEntity>();
        let w = server.world_mut();
        live(w);
        let shooter = player(w, 1, 0, Vec3::ZERO);
        let target = player(w, 2, 1, Vec3::X * 50.);
        {
            let mut sim = w.get_mut::<Sim>(shooter).unwrap();
            sim.client_entity = owner;
            sim.joined = true;
            sim.join_index = Some(0);
        }
        equip(w, shooter, WeaponKind::CompoundBow);
        for n in 0..3 {
            w.resource_mut::<SimClock>().now = n as f32;
            // Perturb the random stream; bow aim must never consult it.
            w.resource_mut::<ServerRng>().0.next_u64();
            fire_at(w, shooter, target, false);
            assert_eq!(w.get::<Health>(target).unwrap().0, 300. - 45. * (n + 1) as f32);
        }
        assert_eq!(pressure::queued_noise(w), 0);
        server.update();
        server.exchange_with_client(&mut client);
        client.update();
        assert_eq!(client.world().resource::<Received>().shots, 0);
        assert_eq!(client.world().resource::<Received>().hits, 3);
        let w = server.world_mut();
        equip(w, shooter, WeaponKind::TacticalDmr);
        w.resource_mut::<SimClock>().now = 4.;
        fire_at(w, shooter, target, false);
        assert_eq!(pressure::queued_noise(w), 1);
        server.update();
        server.exchange_with_client(&mut client);
        client.update();
        assert_eq!(client.world().resource::<Received>().shots, 1, "positive control for shot delivery");
    }

    #[test]
    fn incendiary_direct_and_refresh_bypass_shields_without_stacking() {
        let mut app = arena();
        let w = app.world_mut();
        live(w);
        let a = player(w, 1, 0, Vec3::ZERO);
        let b = player(w, 2, 2, Vec3::Z * 3.);
        let target = player(w, 3, 1, Vec3::X * 10.);
        w.entity_mut(target).insert(Shield(100.));
        equip(w, a, WeaponKind::IncendiaryHeavy);
        equip(w, b, WeaponKind::IncendiaryHeavy);
        fire_at(w, a, target, false);
        assert_eq!(w.get::<Shield>(target).unwrap().0, 84.);
        assert_eq!(w.get::<Health>(target).unwrap().0, 300.);
        w.resource_mut::<SimClock>().now = 1.;
        // The second attacker refreshes, paying elapsed burn to the original attacker.
        fire_at(w, b, target, true);
        assert_eq!(w.get::<Health>(target).unwrap().0, 294.);
        assert_eq!(w.get::<Shield>(target).unwrap().0, 68., "direct head damage is still 16");
        assert_eq!(w.query::<&Burn>().iter(w).count(), 1);
        assert_eq!(w.get::<PlayerScore>(a).unwrap().damage_dealt, 22.);
        w.entity_mut(b).insert(PlayerState::Dead); // Existing burns retain their shooter attribution.
        for now in [2., 3., 4., 5., 6.] {
            w.resource_mut::<SimClock>().now = now;
            tick_burns(w);
        }
        assert_eq!(w.get::<Health>(target).unwrap().0, 276., "6 + 18 burn, never two simultaneous burns");
        assert_eq!(w.get::<Shield>(target).unwrap().0, 68.);
        assert_eq!(w.get::<PlayerScore>(b).unwrap().damage_dealt, 34.);
        assert!(w.get::<Burn>(target).is_none());
        let records = w.resource::<DamageLedger>().recent(target, 6., esports::DAMAGE_CREDIT_WINDOW);
        assert_eq!(records.iter().filter(|r| r.attacker_client_id == 1).map(|r| r.amount).sum::<f32>(), 22.);
        assert_eq!(records.iter().filter(|r| r.attacker_client_id == 2).map(|r| r.amount).sum::<f32>(), 34.);
    }

    #[test]
    fn burn_down_finish_dead_friendly_fire_and_reset_use_common_pipeline() {
        let mut app = arena();
        let w = app.world_mut();
        live(w);
        let shooter = player(w, 1, 0, Vec3::ZERO);
        let target = player(w, 2, 1, Vec3::X * 10.);
        let _mate = player(w, 3, 1, Vec3::new(30., 0., 30.));
        let ally = player(w, 4, 0, Vec3::Z * 10.);
        equip(w, shooter, WeaponKind::IncendiaryHeavy);
        fire_at(w, shooter, ally, false);
        assert_eq!(w.get::<Health>(ally).unwrap().0, 300.);
        assert!(w.get::<Burn>(ally).is_none());
        w.resource_mut::<SimClock>().now = 1.;
        w.entity_mut(target).insert((Health(5.), Shield(100.)));
        fire_at(w, shooter, target, false);
        w.resource_mut::<SimClock>().now = 2.;
        tick_burns(w);
        assert_eq!(w.get::<PlayerState>(target), Some(&PlayerState::Downed));
        assert_eq!(w.get::<Kills>(shooter).unwrap().0, 0);
        assert_eq!(w.get::<PlayerScore>(shooter).unwrap().damage_dealt, 21.);
        w.get_mut::<Downed>(target).unwrap().hp = 5.;
        w.resource_mut::<SimClock>().now = 3.;
        tick_burns(w);
        assert_eq!(w.get::<PlayerState>(target), Some(&PlayerState::Dead));
        assert_eq!(w.get::<Kills>(shooter).unwrap().0, 1);
        assert_eq!(w.get::<PlayerScore>(shooter).unwrap().damage_dealt, 26.);
        assert_eq!(w.get::<PlayerScore>(shooter).unwrap().elimination_credit, 1.);
        assert!(w.get::<Burn>(target).is_none());
        // Stale/directly restored burn cannot damage a corpse or create a duplicate kill.
        w.entity_mut(target).insert(Burn { shooter, until: 10., last: 3. });
        w.resource_mut::<SimClock>().now = 4.;
        tick_burns(w);
        assert_eq!(w.get::<Kills>(shooter).unwrap().0, 1);
        assert_eq!(w.get::<PlayerScore>(shooter).unwrap().damage_dealt, 26.);
        ignite(w, ally, shooter);
        w.resource_mut::<SimClock>().now = 5.;
        tick_burns(w);
        assert_eq!(w.get::<Health>(ally).unwrap().0, 300., "burn ticks recheck friendly fire");
        clear(w);
        assert_eq!(w.query::<&Burn>().iter(w).count(), 0);
        w.resource_mut::<SimClock>().now = 20.;
        tick_burns(w);
        assert_eq!(w.get::<Health>(ally).unwrap().0, 300.);
    }

    #[test]
    fn elapsed_burn_kill_before_refresh_cannot_kill_or_credit_twice() {
        let mut app = arena();
        let w = app.world_mut();
        live(w);
        let a = player(w, 1, 0, Vec3::ZERO);
        let b = player(w, 2, 2, Vec3::Z * 3.);
        let target = player(w, 3, 1, Vec3::X * 10.);
        w.entity_mut(target).insert((Health(1.), Shield(100.)));
        equip(w, a, WeaponKind::IncendiaryHeavy);
        equip(w, b, WeaponKind::IncendiaryHeavy);
        fire_at(w, a, target, false);
        w.resource_mut::<SimClock>().now = 1.;
        fire_at(w, b, target, false);
        assert_eq!(w.get::<PlayerState>(target), Some(&PlayerState::Dead));
        assert_eq!(w.get::<Kills>(a).unwrap().0, 1);
        assert_eq!(w.get::<Kills>(b).unwrap().0, 0);
        assert_eq!(w.get::<PlayerScore>(a).unwrap().damage_dealt, 17.);
        assert_eq!(w.get::<PlayerScore>(b).unwrap().damage_dealt, 0.);
        assert!(w.get::<Burn>(target).is_none());
        tick_burns(w);
        assert_eq!(w.get::<Kills>(a).unwrap().0, 1);
    }

    #[test]
    fn crown_kit_medkit_bound_reload_and_nonlimited_drop() {
        for medkits in [0, 1, 2, u8::MAX] {
            let mut app = arena();
            let w = app.world_mut();
            let shooter = player(w, 1, 0, Vec3::ZERO);
            w.get_mut::<Loadout>(shooter).unwrap().medkits = medkits;
            let pad = w.spawn(PowerPad::new(WeaponKind::TacticalDmr, Vec3::ZERO)).id();
            advance_pads(w, 60.);
            let lo = w.get::<Loadout>(shooter).unwrap();
            assert_eq!(lo.active_weapon(), Some(WeaponKind::TacticalDmr));
            assert_eq!(lo.medkits, medkits.saturating_add(1).min(2));
            assert_eq!((lo.mags[0], lo.reserve), (8, 16));
            assert!(!WeaponKind::TacticalDmr.limited());
            assert_eq!(w.get::<PowerPad>(pad).unwrap().due, 150.);
            {
                let mut lo = w.get_mut::<Loadout>(shooter).unwrap();
                lo.mags[0] = 0;
                lo.reloading = true;
            }
            finish_reloads(w);
            w.resource_mut::<SimClock>().now = 3.;
            finish_reloads(w);
            let lo = w.get::<Loadout>(shooter).unwrap();
            assert_eq!((lo.mags[0], lo.reserve), (8, 8));
            let drop = w.spawn(LootItem { pos: Vec3::ZERO, kind: LootKind::Weapon(WeaponKind::TacticalDmr, 3) }).id();
            expire_drops(w, 60.);
            expire_drops(w, 100.);
            assert!(w.get::<LootItem>(drop).is_some(), "DMR is not a limited-ammo drop");
        }
    }

    #[test]
    fn real_lobby_reset_clears_burn_and_restarts_all_pad_deadlines() {
        let mut app = arena();
        let w = app.world_mut();
        w.init_resource::<MatchState>();
        live(w);
        let shooter = player(w, 1, 0, Vec3::ZERO);
        let target = player(w, 2, 1, Vec3::X * 10.);
        setup(w);
        ignite(w, target, shooter);
        launch(w, shooter, Vec3::Y, Vec3::X);
        reset_to_lobby(w);
        assert!(w.get::<Burn>(target).is_none());
        assert_eq!(w.query::<&PowerPad>().iter(w).count(), 0);
        assert_eq!(w.query::<&Flight>().iter(w).count(), 0);
        assert_eq!(w.get::<PlayerState>(target), Some(&PlayerState::Lobby));
        w.resource_mut::<SimClock>().now = 100.;
        tick_burns(w);
        assert_eq!(w.get::<Health>(target).unwrap().0, MAX_HP);
        setup(w);
        assert_eq!(w.query::<&PowerPad>().iter(w).count(), PAD_WEAPONS.len());
        for pad in w.query::<&PowerPad>().iter(w) {
            assert_eq!(pad.state, PadState::Waiting);
            assert_eq!(pad.due, pad.weapon.pad_schedule().unwrap().0);
        }
    }
    #[test]
    fn contested_pickup_preserves_remaining_rounds_and_expires_floor_loot() {
        let mut a = arena();
        let w = a.world_mut();
        let pad = w
            .spawn(PowerPad::new(WeaponKind::RailSniper, Vec3::ZERO))
            .id();
        let later = player(w, 2, 1, Vec3::ZERO);
        let first = player(w, 1, 0, Vec3::ZERO);
        advance_pads(w, 195.);
        assert_eq!(w.get::<PowerPad>(pad).unwrap().state, PadState::Announced);
        advance_pads(w, 210.);
        assert_eq!(
            w.get::<Loadout>(first).unwrap().active_weapon(),
            Some(WeaponKind::RailSniper)
        );
        assert_eq!(w.get::<Loadout>(later).unwrap().active_weapon(), None);
        assert_eq!(w.get::<PowerPad>(pad).unwrap().due, 390.);
        {
            let mut lo = w.get_mut::<Loadout>(first).unwrap();
            lo.slots[1] = Some(WeaponKind::Smg);
            lo.mags[0] = 1;
            lo.reserve = 80;
            lo.reloading = true;
        }
        finish_reloads(w);
        assert_eq!(w.get::<Loadout>(first).unwrap().mags[0], 1);
        w.spawn(PowerPad::new(WeaponKind::RocketLauncher, Vec3::ZERO));
        advance_pads(w, 300.);
        assert_eq!(
            w.get::<Loadout>(first).unwrap().active_weapon(),
            Some(WeaponKind::RocketLauncher)
        );
        expire_drops(w, 300.);
        let (e, l) = w.query::<(Entity, &LootItem)>().single(w).unwrap();
        assert_eq!(l.kind, LootKind::Weapon(WeaponKind::RailSniper, 1));
        expire_drops(w, 319.99);
        assert!(w.get::<LootItem>(e).is_some());
        expire_drops(w, 320.);
        assert!(w.get::<LootItem>(e).is_none());
        advance_pads(w, 999.);
        assert!(
            w.query::<&PowerPad>()
                .iter(w)
                .any(|p| p.weapon == WeaponKind::RocketLauncher && p.state == PadState::Spent)
        );
    }
    #[test]
    fn real_accepted_shots_respect_head_rules_and_magazine_budget() {
        for (weapon, damage) in [
            (WeaponKind::HeavyShotgun, 81.),
            (WeaponKind::RailSniper, 176.),
        ] {
            let mut app = arena();
            let w = app.world_mut();
            w.spawn(MatchInfo {
                phase: MatchPhase::InProgress,
                total: 2,
                alive: 2,
                seed: 3,
            });
            let shooter = player(w, 10, 0, Vec3::ZERO);
            let target = player(w, 20, 1, Vec3::X * 1.8);
            let client = ClientId::Client(w.get::<Sim>(shooter).unwrap().client_entity);
            let origin = Vec3::Y * MUZZLE_HEIGHT;
            let fire = Fire {
                origin,
                dir: Vec3::new(1.8, 0.16, 0.).normalize(),
            };
            let mut lo = w.get_mut::<Loadout>(shooter).unwrap();
            lo.slots[0] = Some(weapon);
            lo.mags[0] = 1;
            lo.reserve = 200;
            process_fire(w, client, fire);
            assert_eq!(
                w.get::<Health>(target).unwrap().0,
                300. - damage,
                "{weapon:?}"
            );
            w.resource_mut::<SimClock>().now = 10.;
            process_fire(w, client, fire);
            assert_eq!(w.get::<Health>(target).unwrap().0, 300. - damage);
            assert_eq!(w.get::<Loadout>(shooter).unwrap().mags[0], 0);
            assert_eq!(w.get::<PlayerScore>(shooter).unwrap().damage_dealt, damage);
        }
    }
    #[test]
    fn swept_rocket_hits_after_flight_and_self_splash_is_not_scored() {
        let mut a = arena();
        let w = a.world_mut();
        let shooter = player(w, 1, 0, Vec3::ZERO);
        let enemy = player(w, 2, 1, Vec3::X * 4.);
        let ally = player(w, 3, 0, Vec3::X * 2.);
        launch(w, shooter, Vec3::Y, Vec3::X);
        tick_flights(w);
        assert_eq!(w.get::<Health>(enemy).unwrap().0, 300.);
        for _ in 0..12 {
            tick_flights(w);
        }
        assert_eq!(w.get::<Health>(enemy).unwrap().0, 100.);
        assert_eq!(w.get::<Health>(ally).unwrap().0, 300.);
        assert!(w.get::<Health>(shooter).unwrap().0 < 300.);
        assert_eq!(w.get::<PlayerScore>(shooter).unwrap().damage_dealt, 200.);
        assert_eq!(w.query::<&Flight>().iter(w).count(), 0);
    }
    #[test]
    fn rocket_lethal_uses_dbno_and_only_credits_effective_damage() {
        let mut app = arena();
        let w = app.world_mut();
        let shooter = player(w, 1, 0, Vec3::ZERO);
        let target = player(w, 2, 1, Vec3::X * 8.);
        let _teammate = player(w, 3, 1, Vec3::Z * 12.);
        w.entity_mut(target).insert((Health(100.), Shield(50.)));
        w.entity_mut(target).insert(Loadout {
            slots: [Some(WeaponKind::RailSniper), None],
            mags: [2, 0],
            ..default()
        });
        launch(w, shooter, Vec3::Y, Vec3::X);
        for _ in 0..10 {
            tick_flights(w);
        }
        assert_eq!(w.get::<PlayerState>(target), Some(&PlayerState::Downed));
        assert_eq!(w.get::<Downed>(target).unwrap().hp, DOWNED_HP);
        assert_eq!(w.get::<PlayerScore>(shooter).unwrap().damage_dealt, 150.);
        assert_eq!(
            w.get::<PlayerScore>(shooter).unwrap().elimination_credit,
            0.
        );
        assert!(
            w.query::<&LootItem>().iter(w).next().is_none(),
            "down is not a death drop"
        );
        launch(w, shooter, Vec3::Y, Vec3::X);
        for _ in 0..10 {
            tick_flights(w);
        }
        assert_eq!(w.get::<PlayerState>(target), Some(&PlayerState::Dead));
        assert_eq!(w.get::<Kills>(shooter).unwrap().0, 1);
        assert_eq!(
            w.get::<PlayerScore>(shooter).unwrap().damage_dealt,
            150. + DOWNED_HP
        );
        assert_eq!(
            w.get::<PlayerScore>(shooter).unwrap().elimination_credit,
            1.
        );
        assert_eq!(
            w.query::<&LootItem>().single(w).unwrap().kind,
            LootKind::Weapon(WeaponKind::RailSniper, 2)
        );
    }
    #[test]
    fn pads_on_generated_maps_are_open_and_repeatable() {
        for seed in [7, 42, 12345] {
            let mut w = World::new();
            w.insert_resource(WorldMap::generate(seed));
            setup(&mut w);
            let pads: Vec<_> = w.query::<&PowerPad>().iter(&w).copied().collect();
            assert_eq!(pads.len(), PAD_WEAPONS.len());
            for p in &pads {
                assert!(w.resource::<WorldMap>().is_open_spot(p.pos.xz(), 1.5));
            }
            setup(&mut w);
            assert!(w.query::<&PowerPad>().iter(&w).all(|p| pads.contains(p)));
        }
    }
}
