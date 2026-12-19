//! Exercise real Pickup observers and fixed-tick channel validation, without starting a socket.
use super::*;

#[derive(Resource, Default)]
struct EventsSeen(Vec<(EsportsEventKind, u8)>);

struct Arena {
    app: App,
    core: Entity,
    home: Vec3,
    port: Vec3,
}

impl Arena {
    fn new() -> Self {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin, RepliconPlugins))
            .add_server_event::<EsportsEvent>(Channel::Ordered)
            .init_resource::<EventsSeen>()
            .add_observer(|e: On<EsportsEvent>, mut events: ResMut<EventsSeen>| {
                if e.relay == Some(0) {
                    events.0.push((e.kind, e.squad.unwrap()));
                }
            })
            .add_observer(on_pickup)
            .insert_resource(ServerCfg {
                port: 0, min_players: 2, lobby_countdown: 0.0, zone_speed: 1.0,
                relay_unlock_at: 0.0, seed: 7, mode: GameMode::Esports, private: false,
            })
            .insert_resource(EsportsRuntime { relays_unlocked: true, ..default() })
            .init_resource::<SimClock>()
            .insert_resource(WorldMap::generate(7));
        app.finish();
        app.cleanup();
        let w = app.world_mut();
        spawn_esports_entities(w, esports::FinalArena::Forest, Vec2::ZERO);
        let (core, home) = w.query::<(Entity, &RelayCore)>().iter(w)
            .find(|(_, c)| c.id == 0).map(|(e, c)| (e, c.home_pos)).unwrap();
        let port = w.query::<&RelayPort>().iter(w).find(|p| p.id == 0).unwrap().pos;
        Self { app, core, home, port }
    }

    fn player(&mut self, squad: u8, pos: Vec3) -> Entity {
        let w = self.app.world_mut();
        let client = w.spawn_empty().id();
        w.spawn((
            Sim { in_match: true, ..Sim::pending(client) },
            Player { client_id: client.to_bits(), name: "test".into(), is_bot: false },
            PlayerState::Alive, Squad(squad), NetTransform { pos, ..default() },
            Loadout::default(), Shield(0.0), PlayerScore::default(),
        )).id()
    }

    fn interact(&mut self, p: Entity) {
        let w = self.app.world_mut();
        let client = w.get::<Sim>(p).unwrap().client_entity;
        w.trigger(FromClient { client_id: ClientId::Client(client), message: Pickup });
        w.flush();
    }

    fn ticks(&mut self, n: usize) {
        let w = self.app.world_mut();
        for _ in 0..n {
            w.resource_mut::<SimClock>().now += TICK_DT;
            update_carried_and_dropped_cores(w);
            update_relay_channels(w);
            w.flush();
        }
    }

    fn complete(&mut self, p: Entity, seconds: f32) {
        self.interact(p);
        let channel = &self.app.world().resource::<EsportsRuntime>().channels[0];
        assert_eq!((channel.player, channel.total, channel.progress), (p, seconds, 0.0));
        self.ticks((seconds / TICK_DT).round() as usize - 1);
        assert!(self.relay().channel > 0.0 && self.relay().channel < seconds);
        self.ticks(1);
        assert_eq!(self.relay().channel_total, 0.0);
    }

    fn set_pos(&mut self, p: Entity, pos: Vec3) {
        self.app.world_mut().get_mut::<NetTransform>(p).unwrap().pos = pos;
    }

    fn relay(&self) -> RelayCore { *self.app.world().get(self.core).unwrap() }
    fn carrying(&self, p: Entity) -> bool { self.app.world().get::<CarryingCore>(p) == Some(&CarryingCore(0)) }
    fn points(&self, p: Entity) -> f32 { self.app.world().get::<PlayerScore>(p).unwrap().objective_points }
    fn scores(&mut self) -> Vec<f32> {
        let w = self.app.world_mut();
        w.query::<&EsportsInfo>().single(w).unwrap().squad_scores.clone()
    }

    fn expect_events(&mut self, expected: &[(EsportsEventKind, u8)]) {
        self.app.update(); // local delivery via the same Replicon server-event dispatch
        self.app.update();
        assert_eq!(&self.app.world().resource::<EventsSeen>().0, expected);
    }
}

#[test]
fn relay_publishes_carrier_position_only_on_pickup_handoff_and_five_second_pings() {
    let mut a = Arena::new();
    let donor = a.player(0, a.home);
    let mate = a.player(0, a.home);
    a.complete(donor, 5.0);
    let pickup = a.app.world().resource::<SimClock>().now;
    let initial = RelayCore::attachment_pos(a.home);
    let handoff = a.home + Vec3::X * 10.0;
    a.set_pos(donor, handoff);
    a.set_pos(mate, handoff + Vec3::Z);
    a.ticks(30);
    assert_eq!(a.relay().pos, initial);
    a.complete(mate, 2.0);
    let transfer = a.app.world().resource::<SimClock>().now;
    let transferred = RelayCore::attachment_pos(handoff + Vec3::Z);
    assert_eq!(a.relay().pos, transferred);

    let visible_ping = handoff + Vec3::X * 20.0;
    let hidden = visible_ping + Vec3::new(-2.0, 1.0, 4.0);
    for (now, carrier_pos, expected_public) in [
        (pickup + 5.0, handoff, transferred), // previous carrier's deadline no longer applies
        (transfer + 4.99, visible_ping, transferred),
        (transfer + 5.0, visible_ping, RelayCore::attachment_pos(visible_ping)),
        (transfer + 9.99, hidden, RelayCore::attachment_pos(visible_ping)),
    ] {
        a.set_pos(mate, carrier_pos);
        let w = a.app.world_mut();
        w.resource_mut::<SimClock>().now = now;
        update_carried_and_dropped_cores(w);
        assert_eq!(a.relay().pos, expected_public);
    }
    // Disconnect removes the player entity, so only the server's private sample remains.
    a.app.world_mut().despawn(mate);
    a.ticks(1);
    assert_eq!((a.relay().state, a.relay().pos), (RelayCoreState::Dropped, Vec3::new(hidden.x, 0.0, hidden.z)));
}

#[test]
fn direct_relay_deposit_recharges_only_living_nearby_squad() {
    let mut a = Arena::new();
    let runner = a.player(0, a.home);
    let near = a.player(0, a.port + Vec3::X * 20.0);
    let far = a.player(0, a.port + Vec3::X * 20.1);
    let dead = a.player(0, a.port);
    let foe = a.player(1, a.port);
    a.app.world_mut().entity_mut(dead).insert(PlayerState::Dead);
    a.complete(runner, 5.0);
    assert!(a.carrying(runner));
    a.set_pos(runner, a.port);
    a.complete(runner, 4.0);
    assert_eq!((a.relay().state, a.relay().carrier_client_id, a.relay().pos), (RelayCoreState::Deposited, None, a.port));
    assert!(!a.carrying(runner));
    assert_eq!((a.points(runner), a.scores()[0]), (4.0, 4.0));
    for (p, shield) in [(runner, ESPORTS_MAX_SHIELD), (near, ESPORTS_MAX_SHIELD), (far, 0.0), (dead, 0.0), (foe, 0.0)] {
        assert_eq!(a.app.world().get::<Shield>(p).unwrap().0, shield);
    }
    a.expect_events(&[(EsportsEventKind::RelayExtracted, 0), (EsportsEventKind::RelayDeposited, 0)]);
}

#[test]
fn interrupted_relay_handoff_requires_two_continuously_valid_teammates() {
    let mut a = Arena::new();
    let runner = a.player(0, a.home);
    let mate = a.player(0, a.home);
    let enemy = a.player(1, a.home);
    a.complete(runner, 5.0);
    a.interact(enemy);
    assert!(a.app.world().resource::<EsportsRuntime>().channels.is_empty());
    for interruption in 0..4 {
        a.interact(mate);
        a.ticks(30);
        assert_eq!(a.relay().channel_total, 2.0);
        match interruption {
            0 => a.set_pos(runner, a.home + Vec3::Z * 4.0),
            1 | 2 => {
                let p = if interruption == 1 { runner } else { mate };
                let now = a.app.world().resource::<SimClock>().now;
                a.app.world_mut().get_mut::<Sim>(p).unwrap().last_damage_at = now;
            }
            _ => { a.app.world_mut().entity_mut(mate).insert(PlayerState::Dead); }
        }
        a.ticks(1);
        assert!(a.carrying(runner) && !a.carrying(mate));
        assert_eq!((a.relay().channel, a.relay().channel_squad), (0.0, None));
        a.set_pos(runner, a.home);
        a.app.world_mut().entity_mut(mate).insert(PlayerState::Alive);
    }
    // A donor's simultaneous deposit request must not start a second channel for this core.
    a.set_pos(runner, a.port);
    a.set_pos(mate, a.port);
    a.interact(mate);
    a.interact(runner);
    assert_eq!(a.app.world().resource::<EsportsRuntime>().channels.len(), 1);
    a.ticks(60);
    assert!(a.carrying(mate) && !a.carrying(runner));
    assert_eq!(a.relay().carrier_client_id, Some(a.app.world().get::<Player>(mate).unwrap().client_id));
    assert_eq!((a.points(runner), a.points(mate), a.scores()[0]), (1.0, 0.0, 1.0));
    a.complete(mate, 4.0);
    assert_eq!((a.points(mate), a.scores()[0]), (3.0, 4.0));
    a.expect_events(&[(EsportsEventKind::RelayExtracted, 0), (EsportsEventKind::RelayExtracted, 0),
                      (EsportsEventKind::RelayDeposited, 0)]);
}

#[test]
fn recovering_a_dropped_relay_awards_only_stolen_deposit_points() {
    let mut a = Arena::new();
    let runner = a.player(0, a.home);
    let rival = a.player(1, a.home);
    a.complete(runner, 5.0);
    a.app.world_mut().entity_mut(runner).insert(PlayerState::Dead);
    a.ticks(1);
    a.complete(rival, 2.0);
    assert!(a.carrying(rival) && !a.carrying(runner));
    assert_eq!((a.points(rival), a.scores()[1]), (0.0, 0.0));
    a.set_pos(rival, a.port);
    a.interact(rival);
    a.ticks(60);
    let now = a.app.world().resource::<SimClock>().now;
    a.app.world_mut().get_mut::<Sim>(rival).unwrap().last_damage_at = now;
    a.ticks(1);
    assert!(a.carrying(rival));
    assert_eq!((a.relay().channel_total, a.points(rival)), (0.0, 0.0));
    a.complete(rival, 4.0);
    assert_eq!(a.relay().extractor_squad, Some(0));
    assert_eq!((a.scores()[0], a.scores()[1], a.points(rival)), (1.0, 4.0, 4.0));
    assert!(!a.carrying(rival));
}

#[test]
fn dropped_relay_relocates_after_five_seconds_and_resets_on_original_deadline() {
    let mut a = Arena::new();
    let runner = a.player(0, a.home);
    let enemy = a.player(1, a.home);
    a.complete(runner, 5.0);
    let outside = Vec3::X * 35.0;
    let center = Vec2::new(-9.0, 0.0); // projected edge is blocked by the Crown Spire
    let radius = 10.0;
    a.set_pos(runner, outside);
    let w = a.app.world_mut();
    w.spawn(ZoneInfo { center, radius, ..default() });
    w.entity_mut(runner).insert(PlayerState::Dead);
    a.ticks(1);
    assert!(!a.carrying(runner));
    let dropped_at = a.app.world().resource::<EsportsRuntime>().dropped_at[0].unwrap();
    for (delay, state) in [(4.99, RelayCoreState::Dropped), (5.0, RelayCoreState::Dropped),
                           (44.99, RelayCoreState::Dropped), (45.0, RelayCoreState::Vault)] {
        let w = a.app.world_mut();
        w.resource_mut::<SimClock>().now = dropped_at + delay;
        update_carried_and_dropped_cores(w);
        let relay = a.relay();
        assert_eq!((relay.state, relay.extractor_squad), (state, Some(0)));
        if delay < 5.0 {
            assert_eq!(relay.pos, outside);
        } else if delay < 45.0 {
            assert_eq!(a.app.world().resource::<EsportsRuntime>().dropped_at[0], Some(dropped_at));
            assert_eq!(relay.pos.y, 0.0);
            assert!(relay.pos.xz().distance(center) <= radius);
            assert!(is_position_free(a.app.world().resource::<WorldMap>(), relay.pos.xz(), 0.0));
        } else {
            assert_eq!(relay.pos, a.home);
        }
    }
    a.complete(enemy, 5.0);
    assert!(a.carrying(enemy));
    assert_eq!(a.relay().extractor_squad, Some(0));
    assert_eq!((a.scores()[0], a.scores()[1], a.points(enemy)), (1.0, 0.0, 0.0));
    a.set_pos(enemy, a.port);
    a.complete(enemy, 4.0);
    assert!(!a.carrying(enemy));
    assert_eq!((a.scores()[1], a.points(enemy)), (4.0, 4.0));
    a.expect_events(&[(EsportsEventKind::RelayExtracted, 0), (EsportsEventKind::RelayDropped, 0),
                      (EsportsEventKind::RelayExtracted, 1), (EsportsEventKind::RelayStolen, 1)]);
}

#[test]
fn missing_relay_carrier_interrupts_deposit_and_dropped_recovery_cannot_cross_reset() {
    let mut a = Arena::new();
    let runner = a.player(0, a.home);
    a.complete(runner, 5.0);
    a.set_pos(runner, a.port);
    a.interact(runner);
    a.ticks(30);
    assert_eq!(a.relay().channel_total, 4.0);
    // Stale replicated carrier ID alone is never authority to finish a channel.
    a.set_pos(runner, a.home);
    a.app.world_mut().entity_mut(runner).remove::<CarryingCore>();
    a.ticks(1);
    assert_eq!((a.relay().state, a.relay().channel_total), (RelayCoreState::Dropped, 0.0));
    let dropped = a.app.world().resource::<EsportsRuntime>().dropped_at[0].unwrap();
    a.app.world_mut().resource_mut::<SimClock>().now = dropped + 44.0;
    a.interact(runner);
    a.ticks(15);
    assert_eq!(a.relay().channel_total, 2.0);
    a.ticks(20);
    assert_eq!((a.relay().state, a.relay().channel_total), (RelayCoreState::Vault, 0.0));
    a.complete(runner, 5.0);
    assert!(a.carrying(runner));
    assert_eq!((a.scores()[0], a.points(runner)), (1.0, 1.0));
}
