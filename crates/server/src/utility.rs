//! One contextual G action: collect at a ready pad if empty, otherwise use the
//! held item. Resolve requests once per simulation tick, in stable player order.
use super::*;
use sotd_shared::{map::ObstacleKind, movement::look_dir, utility::*};

const CLOAK_LIFE: f32 = 8.;
const DECOY_LIFE: f32 = 15.;
const GRAPPLE_REACH: f32 = 24.;

#[derive(Component)]
struct Request;
#[derive(Component)]
struct ReadyAt(f32);
#[derive(Component)]
struct Cryo(f32);
#[derive(Component)]
pub(super) struct Cloaked(pub(super) f32);
#[derive(Component)]
struct SnareUntil(f32);
#[derive(Component)]
struct Trap {
    pos: Vec3,
    squad: Option<u8>,
    owner: Entity,
    until: f32,
}

pub(super) fn plugin(mode: GameMode) -> impl Plugin {
    move |app: &mut App| {
        if mode.esports() {
            app.add_observer(on_action);
        }
    }
}

fn on_action(event: On<FromClient<TacticalAction>>, players: Query<(Entity, &Sim, &PlayerState)>, mut commands: Commands) {
    let ClientId::Client(client) = event.client_id else { return };
    if let Some((entity, _, _)) = players
        .iter()
        .find(|(_, sim, state)| sim.client_entity == client && eligible(sim, **state))
    {
        commands.entity(entity).insert(Request);
    }
}

fn eligible(sim: &Sim, state: PlayerState) -> bool {
    sim.joined && !sim.join_refused && sim.in_match && sim.join_index.is_some() && state == PlayerState::Alive
}

fn placement(map: &WorldMap, kind: Utility) -> Option<Vec2> {
    let landmark = |name| map.landmarks.iter().find(|l| l.name == name).map(|l| l.pos);
    // Use accessible foot-of-structure pads. The map has ground-level walking,
    // not walkable pyramid steps or a separately tagged skybridge perch.
    let near = match kind {
        Utility::Grapple => landmark("Crown Spire")? + Vec2::new(3., -(RIVER_INNER - 3.)),
        Utility::Trap => landmark("Ranger Lookout Tower")? + Vec2::new(0., 4.),
        Utility::Thumper => landmark("Great Pyramid")? + Vec2::new(0., -23.),
        Utility::Smoke => landmark("Guardian Sphinx")? + Vec2::new(5., 3.),
        Utility::Cryo => {
            let array = landmark("Arctic Radome Array")?;
            map.obstacles
                .iter()
                .filter(|o| o.kind == ObstacleKind::Dome)
                .map(|o| {
                    let (lo, hi) = o.shape.footprint_aabb();
                    Vec2::new((lo.x + hi.x) * 0.5, hi.y + 2.)
                })
                .min_by(|a, b| a.distance_squared(array).total_cmp(&b.distance_squared(array)))
                .unwrap_or(array + Vec2::Y * 28.)
        }
    };
    let p = open_spot_near(map, near, 12., |_| true);
    is_position_free(map, p, 0.).then_some(p)
}

pub(super) fn begin(world: &mut World) {
    reset(world);
    for kind in Utility::ALL {
        if let Some(pos) = placement(world.resource::<WorldMap>(), kind) {
            world.spawn((TacticalPad { pos, kind, ready: false }, ReadyAt(kind.timing().0)));
        }
    }
}

fn finish_cryo(world: &mut World, e: Entity) {
    if world.get::<Cryo>(e).is_some() {
        if let Some(mut shield) = world.get_mut::<Shield>(e) {
            shield.0 = shield.0.min(ESPORTS_MAX_SHIELD);
        }
        world.entity_mut(e).remove::<Cryo>();
    }
}

fn clear_player(world: &mut World, e: Entity) {
    finish_cryo(world, e);
    world.entity_mut(e).remove::<(UtilitySlot, Request, Cloaked, Snared, SnareUntil)>();
}

fn reset(world: &mut World) {
    for e in world
        .query_filtered::<Entity, Or<(With<TacticalPad>, With<Trap>)>>()
        .iter(world)
        .collect::<Vec<_>>()
    {
        world.despawn(e);
    }
    for e in world
        .query_filtered::<Entity, Or<(With<Cryo>, With<Snared>, With<Cloaked>, With<UtilitySlot>, With<Request>)>>()
        .iter(world)
        .collect::<Vec<_>>()
    {
        clear_player(world, e);
    }
}

pub(super) fn break_cloak(world: &mut World, shooter: Entity) {
    world.entity_mut(shooter).remove::<Cloaked>();
}

pub(super) fn tick(world: &mut World) {
    if !world
        .query::<&MatchInfo>()
        .single(world)
        .is_ok_and(|i| matches!(i.phase, MatchPhase::InProgress))
    {
        reset(world);
        return;
    }
    let now = world.resource::<EsportsRuntime>().match_time;
    // Pad spawns follow the published match clock. Action/effect lifetimes are
    // simulation seconds, so accelerating the zone doesn't accelerate a trap.
    let pad_time = world
        .get_resource::<endgame::Endgame>()
        .map_or(now, |clock| clock.seconds() as f32);
    for (mut pad, timer) in world.query::<(&mut TacticalPad, &ReadyAt)>().iter_mut(world) {
        if !pad.ready && pad_time >= timer.0 {
            pad.ready = true;
        }
    }
    let people = player_snapshots(world);
    for p in &people {
        let e = p.entity;
        if !eligible(world.get::<Sim>(e).unwrap(), p.state) {
            clear_player(world, e);
            continue;
        }
        if world.get::<Cryo>(e).is_some_and(|b| now >= b.0) {
            finish_cryo(world, e);
        }
        if world.get::<SnareUntil>(e).is_some_and(|s| now >= s.0) {
            world.entity_mut(e).remove::<(Snared, SnareUntil)>();
        }
        if world.get::<Cloaked>(e).is_some_and(|s| now >= s.0 || p.carrying.is_some()) {
            break_cloak(world, e);
        }
        if world.entity_mut(e).take::<Request>().is_some() {
            action(world, p, now, pad_time);
        }
    }
    // Use current authoritative positions (a grapple can move in the action above).
    let mut triggered = Vec::new();
    for (entity, trap) in world.query::<(Entity, &Trap)>().iter(world) {
        if now >= trap.until {
            triggered.push((entity, None));
        } else if let Some(p) = people.iter().find(|p| {
            p.entity != trap.owner
                && !(trap.squad.is_some() && trap.squad == p.squad)
                && eligible(world.get::<Sim>(p.entity).unwrap(), p.state)
                && world
                    .get::<NetTransform>(p.entity)
                    .is_some_and(|n| n.pos.distance(trap.pos) <= 1.8)
        }) {
            triggered.push((entity, Some(p.entity)));
        }
    }
    for (e, victim) in triggered {
        world.despawn(e);
        if let Some(v) = victim {
            world.entity_mut(v).insert((Snared, SnareUntil(now + 4.)));
        }
    }
}

fn action(world: &mut World, player: &PlayerSnap, now: f32, pad_time: f32) {
    let e = player.entity;
    let Some(slot) = world.get::<UtilitySlot>(e).copied() else {
        let nearest = world
            .query::<(Entity, &TacticalPad)>()
            .iter(world)
            .filter(|(_, p)| p.ready)
            .map(|(entity, p)| (entity, p.kind, player.pos.distance(Vec3::new(p.pos.x, 0., p.pos.y))))
            .filter(|(_, _, d)| *d <= PICKUP_RANGE)
            .min_by(|a, b| a.2.total_cmp(&b.2).then_with(|| (a.1 as u8).cmp(&(b.1 as u8))));
        if let Some((pad, kind, _)) = nearest {
            replay::event(
                world,
                || serde_json::json!({"type":"utility_pickup","id":player.client_id.to_string(),"utility":kind}),
            );
            world.get_mut::<TacticalPad>(pad).unwrap().ready = false;
            world.entity_mut(pad).insert(ReadyAt(pad_time + kind.timing().1));
            world.entity_mut(e).insert(UtilitySlot {
                kind,
                charges: if kind == Utility::Thumper { 2 } else { 1 },
            });
        }
        return;
    };
    if !slot.kind.usable(player.carrying.is_some()) {
        return;
    }
    match slot.kind {
        Utility::Grapple => {
            let net = *world.get::<NetTransform>(e).unwrap();
            let Some(end) = grapple(world.resource::<WorldMap>(), net) else {
                return;
            };
            world.entity_mut(e).insert(NetTransform {
                pos: end,
                grounded: end.y == 0.,
                vel_y: 0.,
                ..net
            });
        }
        Utility::Cryo => {
            if world.get::<Cryo>(e).is_some() {
                return;
            }
            let Some(mut shield) = world.get_mut::<Shield>(e) else {
                return;
            };
            shield.0 = (shield.0 + 25.).min(ESPORTS_MAX_SHIELD + 25.);
            world.entity_mut(e).insert(Cryo(now + 60.));
        }
        Utility::Thumper => {
            if !pressure::divert(world, player.pos.xz(), now + DECOY_LIFE) {
                return;
            }
        }
        Utility::Smoke => {
            world.entity_mut(e).insert(Cloaked(now + CLOAK_LIFE));
        }
        Utility::Trap => {
            world.spawn(Trap {
                pos: player.pos,
                squad: player.squad,
                owner: e,
                until: now + 90.,
            });
        }
    }
    replay::event(
        world,
        || serde_json::json!({"type":"utility_use","id":player.client_id.to_string(),"utility":slot.kind}),
    );
    if slot.charges > 1 {
        world.get_mut::<UtilitySlot>(e).unwrap().charges -= 1;
    } else {
        world.entity_mut(e).remove::<UtilitySlot>();
    }
}

/// Pull toward a real surface along the last accepted look direction. Sweep the
/// player's footprint as well as the hook ray so the pull cannot cross solids/river.
fn grapple(map: &WorldMap, net: NetTransform) -> Option<Vec3> {
    let dir = look_dir(net.yaw, net.pitch);
    let hit = raycast_world(map, net.pos + Vec3::Y * EYE_HEIGHT, dir, GRAPPLE_REACH)?;
    let mut end = net.pos;
    for step in 1..=(hit.dist * 4.).floor() as usize {
        let mut next = net.pos + dir * (step as f32 * 0.25);
        // A hook planted in the ground pulls along it, not below it.
        next.y = next.y.max(0.);
        if !is_position_free(map, next.xz(), next.y) {
            break;
        }
        end = next;
    }
    (end.distance(net.pos) >= 1.).then_some(end)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> World {
        let mut w = World::new();
        w.insert_resource(WorldMap::generate(17));
        w.init_resource::<SimClock>();
        w.init_resource::<EsportsRuntime>();
        w.insert_resource(ServerCfg {
            port: 0,
            min_players: 2,
            lobby_countdown: 0.,
            zone_speed: 1.,
            relay_unlock_at: 120.,
            seed: 17,
            mode: GameMode::Esports,
            private: false,
        });
        w.spawn(MatchInfo {
            phase: MatchPhase::InProgress,
            alive: 2,
            total: 2,
            seed: 17,
        });
        begin(&mut w);
        w
    }
    fn player(w: &mut World, id: u64, team: u8) -> Entity {
        let client = w.spawn_empty().id();
        w.spawn((
            Sim {
                joined: true,
                join_index: Some(id as usize),
                in_match: true,
                ..Sim::pending(client)
            },
            Player {
                client_id: id,
                name: id.to_string(),
                is_bot: false,
            },
            PlayerState::Alive,
            Squad(team),
            NetTransform::default(),
            Shield(ESPORTS_MAX_SHIELD),
        ))
        .id()
    }
    fn pad(w: &mut World, kind: Utility) -> (Entity, TacticalPad) {
        w.query::<(Entity, &TacticalPad)>()
            .iter(w)
            .find(|(_, p)| p.kind == kind)
            .map(|(e, p)| (e, *p))
            .unwrap()
    }
    fn at(w: &mut World, t: f32) {
        w.resource_mut::<EsportsRuntime>().match_time = t;
        tick(w);
    }
    fn give(w: &mut World, e: Entity, kind: Utility) {
        w.entity_mut(e).insert((UtilitySlot { kind, charges: 1 }, Request));
    }
    #[test]
    fn input_is_competitor_only_and_never_installed_in_classic() {
        for mode in [GameMode::Classic, GameMode::Esports] {
            let mut app = App::new();
            app.add_plugins(plugin(mode));
            let w = app.world_mut();
            let a = player(w, 1, 0);
            let client_id = ClientId::Client(w.get::<Sim>(a).unwrap().client_entity);
            let request = |w: &mut World| {
                w.trigger(FromClient { client_id, message: TacticalAction });
                w.flush();
                w.entity_mut(a).take::<Request>().is_some()
            };
            assert_eq!(request(w), mode.esports());
            w.entity_mut(a).insert(PlayerState::Dropping);
            assert!(!request(w));
            w.entity_mut(a).insert(PlayerState::Alive);
            w.get_mut::<Sim>(a).unwrap().join_index = None; // watch-only
            assert!(!request(w));
            w.get_mut::<Sim>(a).unwrap().join_index = Some(0);
            w.get_mut::<Sim>(a).unwrap().in_match = false; // future seat
            assert!(!request(w));
        }
    }
    #[test]
    fn only_an_accepted_shot_breaks_smoke() {
        let mut w = fixture();
        w.init_resource::<pressure::Pressure>();
        w.insert_resource(ServerRng(SplitMix64::new(1)));
        let a = player(&mut w, 1, 0);
        let owner = ClientId::Client(w.get::<Sim>(a).unwrap().client_entity);
        let pos = Vec3::new(25., 0., 0.);
        w.get_mut::<NetTransform>(a).unwrap().pos = pos;
        w.entity_mut(a).insert(Loadout {
            slots: [Some(WeaponKind::Pistol), None],
            mags: [1, 0],
            ..default()
        });
        give(&mut w, a, Utility::Smoke);
        at(&mut w, 1.);
        let shot = Fire {
            origin: pos + Vec3::Y,
            dir: Vec3::Y,
        };
        process_fire(&mut w, owner, Fire { dir: Vec3::ZERO, ..shot });
        assert!(w.get::<Cloaked>(a).is_some());
        process_fire(&mut w, owner, shot);
        assert!(w.get::<Cloaked>(a).is_none());
        assert_eq!(w.get::<Loadout>(a).unwrap().mags[0], 0);
    }
    #[test]
    fn pads_follow_first_and_respawn_deadlines_reset_and_have_one_winner() {
        let mut w = fixture();
        let a = player(&mut w, 1, 0);
        let b = player(&mut w, 2, 1);
        for (kind, first, respawn, count) in [
            (Utility::Grapple, 60., 120., 1),
            (Utility::Cryo, 150., 150., 1),
            (Utility::Thumper, 180., 150., 2),
            (Utility::Trap, 120., 120., 1),
            (Utility::Smoke, 180., 150., 1),
        ] {
            let (e, p) = pad(&mut w, kind);
            let pos = Vec3::new(p.pos.x, 0., p.pos.y);
            for actor in [a, b] {
                w.get_mut::<NetTransform>(actor).unwrap().pos = pos;
            }
            at(&mut w, first - 0.01);
            assert!(!w.get::<TacticalPad>(e).unwrap().ready);
            for actor in [b, a] {
                w.entity_mut(actor).insert(Request);
            }
            at(&mut w, first);
            let held = w.get::<UtilitySlot>(a).unwrap();
            assert_eq!((held.kind, held.charges), (kind, count));
            assert!(w.get::<UtilitySlot>(b).is_none());
            at(&mut w, first + respawn - 0.01);
            assert!(!w.get::<TacticalPad>(e).unwrap().ready);
            at(&mut w, first + respawn);
            assert!(w.get::<TacticalPad>(e).unwrap().ready);
            begin(&mut w);
            assert!(w.get::<UtilitySlot>(a).is_none());
            let (_, next) = pad(&mut w, kind);
            assert_eq!(next.pos, p.pos);
            assert!(!next.ready);
        }
    }
    #[test]
    fn cryo_is_one_shot_and_only_surplus_expires() {
        let mut w = fixture();
        let a = player(&mut w, 1, 0);
        for (damaged, expected) in [(61., 50.), (30., 30.)] {
            w.get_mut::<Shield>(a).unwrap().0 = ESPORTS_MAX_SHIELD;
            give(&mut w, a, Utility::Cryo);
            at(&mut w, 10.);
            assert_eq!(w.get::<Shield>(a).unwrap().0, 75.);
            w.get_mut::<Shield>(a).unwrap().0 = damaged;
            at(&mut w, 69.99);
            assert_eq!(w.get::<Shield>(a).unwrap().0, damaged);
            if damaged > ESPORTS_MAX_SHIELD {
                tick_shields(&mut w);
                assert_eq!(w.get::<Shield>(a).unwrap().0, damaged);
            }
            at(&mut w, 70.);
            assert_eq!(w.get::<Shield>(a).unwrap().0, expected);
            assert!(w.get::<Cryo>(a).is_none());
        }
    }
    #[test]
    fn smoke_and_grapple_respect_core_and_do_not_burn_failed_charges() {
        let mut w = fixture();
        let a = player(&mut w, 1, 0);
        w.entity_mut(a).insert(CarryingCore(2));
        for kind in [Utility::Grapple, Utility::Smoke] {
            give(&mut w, a, kind);
            at(&mut w, 1.);
            assert_eq!(w.get::<UtilitySlot>(a).unwrap().kind, kind);
            assert!(w.get::<Cloaked>(a).is_none());
        }
        w.entity_mut(a).remove::<CarryingCore>().insert(Request);
        at(&mut w, 2.);
        assert!(w.get::<Cloaked>(a).is_some());
        assert!(w.get::<UtilitySlot>(a).is_none());
        at(&mut w, 2. + CLOAK_LIFE);
        assert!(w.get::<Cloaked>(a).is_none());
        give(&mut w, a, Utility::Thumper);
        at(&mut w, 20.);
        assert_eq!(w.get::<UtilitySlot>(a).unwrap().charges, 1, "no existing hunt");
    }
    #[test]
    fn grapple_sweeps_to_surface_and_cannot_cross_it() {
        use sotd_shared::map::{Biome, Obstacle, Shape};
        let mut w = fixture();
        w.insert_resource(WorldMap::from_obstacles(
            1,
            vec![Obstacle {
                shape: Shape::Box {
                    center: Vec3::new(0., 6., -10.),
                    half: Vec3::new(3., 6., 0.4),
                },
                kind: ObstacleKind::Crate,
                biome: Biome::Loop,
            }],
            vec![],
        ));
        let a = player(&mut w, 1, 0);
        w.get_mut::<NetTransform>(a).unwrap().pitch = 0.4;
        give(&mut w, a, Utility::Grapple);
        at(&mut w, 0.);
        let pos = w.get::<NetTransform>(a).unwrap().pos;
        assert!(pos.y > 2. && (-9.6..-6.).contains(&pos.z));
        assert!(is_position_free(w.resource::<WorldMap>(), pos.xz(), pos.y));
        assert!(w.get::<UtilitySlot>(a).is_none());
    }
    #[test]
    fn trap_consumed_by_one_living_enemy_only_then_slow_expires() {
        let mut w = fixture();
        let a = player(&mut w, 1, 0);
        let mate = player(&mut w, 2, 0);
        let spectator = player(&mut w, 3, 1);
        w.get_mut::<Sim>(spectator).unwrap().in_match = false;
        give(&mut w, a, Utility::Trap);
        at(&mut w, 1.);
        assert!(w.query::<&Trap>().single(&w).is_ok());
        let first = player(&mut w, 4, 1);
        let second = player(&mut w, 5, 1);
        at(&mut w, 2.);
        assert!(w.query::<&Trap>().iter(&w).next().is_none());
        for other in [a, mate, spectator, second] {
            assert!(w.get::<Snared>(other).is_none());
        }
        assert!(w.get::<Snared>(first).is_some());
        // Exercise the authoritative move path; oversized input cannot cancel the slow.
        w.insert_resource(WorldMap::from_obstacles(1, vec![], vec![]));
        w.init_resource::<InputInbox>();
        for actor in [first, second] {
            w.entity_mut(actor).insert((Loadout::default(), Kills(0), Health(100.)));
            // Compare capped walking momentum, not the first acceleration tick.
            let mut net = w.get_mut::<NetTransform>(actor).unwrap();
            net.grounded = true;
            net.vel_xz = Vec2::NEG_Y * WALK_SPEED;
            drop(net);
            let owner = w.get::<Sim>(actor).unwrap().client_entity;
            w.resource_mut::<InputInbox>().0.insert(
                owner,
                vec![PlayerInput {
                    seq: 1,
                    move_dir: Vec2::Y * 8.,
                    ..default()
                }],
            );
        }
        apply_inputs(&mut w);
        let distance = |e| w.get::<NetTransform>(e).unwrap().pos.xz().length();
        assert!(distance(second) > 0.);
        assert!((distance(first) / distance(second) - SNARE_SPEED).abs() < 0.001);
        at(&mut w, 6.);
        assert!(w.get::<Snared>(first).is_none());
        assert!(w.get::<SnareUntil>(first).is_none());
    }
}
