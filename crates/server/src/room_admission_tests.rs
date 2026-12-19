use crate::*;
use serde_json::{Value, json};
use sotd_shared::room_claim::RoomClaim;

fn cmd(rooms: &mut rooms::Rooms, id: u64, value: Value) -> Result<(), String> {
    rooms.command(id, &value.to_string())
}

fn create(rooms: &mut rooms::Rooms, mode: &str) -> String {
    cmd(rooms, 1, json!({"type":"create", "mode":mode,"target":2,"auto":true})).unwrap();
    let state: Value = serde_json::from_str(&rooms.snapshot(1).unwrap()).unwrap();
    state["code"].as_str().unwrap().into()
}

#[test]
fn host_approves_requests_and_swaps_slots_without_changing_threshold() {
    let mut rooms = rooms::Rooms::default();
    let code = create(&mut rooms, "esports");
    let watch = json!({"type":"join","code":code,"watch":true});
    cmd(&mut rooms, 2, watch.clone()).unwrap();
    let approve = json!({"type":"assign","member":"2","slot":null});
    assert!(cmd(&mut rooms, 2, approve.clone()).is_err());
    cmd(&mut rooms, 1, approve).unwrap();
    assert!(rooms.tick(std::time::Instant::now()).is_empty());
    let state: Value = serde_json::from_str(&rooms.snapshot(1).unwrap()).unwrap();
    assert_eq!(state["competitors"], 1);
    assert!(state["countdown"].is_null());
    for id in 3..=6 {
        cmd(&mut rooms, id, watch.clone()).unwrap();
        let result = cmd(
            &mut rooms,
            1,
            json!({"type":"assign","member":id.to_string(),"slot":null}),
        );
        assert_eq!(result.is_ok(), id <= 5);
    }
    cmd(&mut rooms, 1, json!({"type":"bots","count":47})).unwrap();
    assert!(cmd(&mut rooms, 7, json!({"type":"join","code":code})).is_err());
    assert!(cmd(&mut rooms, 2, json!({"type":"assign","member":"1","slot":42})).is_err());
    cmd(&mut rooms, 1, json!({"type":"assign","member":"1","slot":42})).unwrap();
    cmd(&mut rooms, 1, json!({"type":"start"})).unwrap();
    let launch = rooms.tick(std::time::Instant::now()).pop().unwrap();
    assert_eq!((launch.competitors, launch.bots), (48, 47));
    assert_eq!(launch.humans, [1, 2, 3, 4, 5]); // request 6 gets no route
    let m = launch.manifest.unwrap();
    assert_eq!(m.for_member("1").unwrap().1, 42);
    assert_eq!(m.for_member("bot-42").unwrap().1, 0);
    assert_eq!(m.for_member("6"), None);
    for member in ["1", "2", "bot-42"] {
        assert!(!rooms.snapshot(2).unwrap().contains(m.for_member(member).unwrap().0));
    }
    let reservations: Vec<_> = (1..=47)
        .rev()
        .map(|n| format!("bot-{n}"))
        .chain((1..=5).rev().map(|id| id.to_string()))
        .map(|id| {
            let (key, slot) = m.for_member(&id).unwrap();
            (key.to_owned(), slot, id.starts_with("bot-"))
        })
        .collect();
    let mut w = worker(m);
    for (key, slot, bot) in reservations {
        let entity = register(&mut w, Some(&key), slot >= 48, bot, true);
        assert_eq!(w.get::<Sim>(entity).unwrap().private_slot, Some(slot));
    }
    assert_eq!(
        w.query::<&PlayerState>()
            .iter(&w)
            .filter(|s| **s == PlayerState::Lobby)
            .count(),
        48
    );
    assert_eq!(w.query::<&Watcher>().iter(&w).count(), 4);
}

#[test]
fn pending_request_cannot_inherit_host_or_enter_classic() {
    let mut rooms = rooms::Rooms::default();
    let code = create(&mut rooms, "classic");
    assert!(cmd(&mut rooms, 2, json!({"type":"join","code":code,"watch":true})).is_err());
    assert!(cmd(&mut rooms, 1, json!({"type":"assign","member":"1","slot":4})).is_err());
    cmd(&mut rooms, 1, json!({"type":"start"})).unwrap();
    let launch = rooms.tick(std::time::Instant::now()).pop().unwrap();
    assert!(launch.manifest.is_none());
    assert_eq!(launch.competitors, 1);
    rooms.finish(&code, true);
    let code = create(&mut rooms, "esports");
    cmd(&mut rooms, 2, json!({"type":"join","code":code,"watch":true})).unwrap();
    rooms.disconnect(1);
    assert!(rooms.snapshot(2).is_none());
    assert!(cmd(&mut rooms, 2, json!({"type":"start"})).is_err());
}

#[test]
fn retried_launch_cannot_reuse_a_previous_workers_claim() {
    let mut rooms = rooms::Rooms::default();
    let code = create(&mut rooms, "esports");
    cmd(&mut rooms, 1, json!({"type":"start"})).unwrap();
    let first = rooms.tick(std::time::Instant::now()).pop().unwrap().manifest.unwrap();
    rooms.finish(&code, false);
    cmd(&mut rooms, 1, json!({"type":"start"})).unwrap();
    let second = rooms.tick(std::time::Instant::now()).pop().unwrap().manifest.unwrap();
    let join = JoinLobby {
        name: "Survivor".into(),
        is_bot: false,
        watch_only: false,
        caster: None,
        room_claim: RoomClaim::parse(first.for_member("1").unwrap().0),
    };
    assert!(first.authorize(&join).is_some());
    assert!(second.authorize(&join).is_none());
}

fn register(w: &mut World, key: Option<&str>, watch: bool, bot: bool, accepted: bool) -> Entity {
    let client = w.spawn_empty().id();
    let entity = w
        .spawn((
            Sim::pending(client),
            Watcher,
            PlayerState::Spectating,
            Player {
                name: String::new(),
                is_bot: false,
                client_id: client.to_bits(),
            },
        ))
        .id();
    w.trigger(FromClient {
        client_id: ClientId::Client(client),
        message: JoinLobby {
            name: "entrant".into(),
            caster: None,
            room_claim: key.and_then(RoomClaim::parse),
            watch_only: watch,
            is_bot: bot,
        },
    });
    w.flush();
    assert_eq!(w.get::<Sim>(entity).unwrap().joined, accepted);
    assert_eq!(w.get::<Watcher>(entity).is_some(), watch || !accepted);
    assert_eq!(
        w.resource_mut::<Messages<DisconnectRequest>>().drain().count(),
        usize::from(!accepted)
    );
    entity
}

#[test]
fn worker_enforces_role_bot_identity_duplicate_and_bot_first_draft_position() {
    let mut seats = super::Seats::default();
    seats.add("host".into(), false).unwrap();
    seats.assign("host", Some(47)).unwrap(); // deliberately sparse
    seats.add("bot-1".into(), false).unwrap();
    seats.assign("bot-1", Some(5)).unwrap();
    seats.add("cast".into(), true).unwrap();
    seats.assign("cast", None).unwrap();
    let m = seats.issue(str::to_owned);
    let key = |id| m.for_member(id).unwrap().0.to_owned();
    let (host, bot, caster) = (key("host"), key("bot-1"), key("cast"));
    let mut w = worker(m);
    register(&mut w, None, false, false, false);
    register(&mut w, Some(&host), true, false, false);
    register(&mut w, Some(&caster), false, false, false);
    register(&mut w, Some(&bot), false, false, false);
    let b = register(&mut w, Some(&bot), false, true, true);
    register(&mut w, Some(&bot), false, true, false);
    register(&mut w, Some(&caster), true, false, true);
    let mut time = Time::<Real>::default();
    time.advance_by(std::time::Duration::from_secs(60));
    w.insert_resource(time);
    lobby_tick(&mut w, None, 2);
    assert!(matches!(
        w.query::<&MatchInfo>().single(&w).unwrap().phase,
        MatchPhase::Lobby {
            countdown: None,
            min_players: 2
        }
    ));
    let h = register(&mut w, Some(&host), false, false, true);
    assert_eq!(w.get::<Player>(h).unwrap().name, "host"); // ignores JoinLobby's "entrant"
    lobby_tick(&mut w, None, 2);
    assert!(matches!(
        w.query::<&MatchInfo>().single(&w).unwrap().phase,
        MatchPhase::Lobby {
            countdown: Some(_),
            min_players: 2
        }
    ));
    assert_eq!(w.get::<Squad>(b).unwrap().0, 1);
    assert_eq!(w.get::<Squad>(h).unwrap().0, 15);
    draft::begin(&mut w);
    assert_eq!(
        w.resource::<series::Tournament>().roster,
        vec![(b, esports::squad_assignment(5)), (h, esports::squad_assignment(47))]
    );
}

fn worker(manifest: super::Manifest) -> World {
    let mut w = World::new();
    w.insert_resource(manifest);
    w.insert_resource(ServerCfg {
        port: 0,
        min_players: 2,
        lobby_countdown: 0.,
        zone_speed: 1.,
        relay_unlock_at: 0.,
        seed: 0,
        mode: GameMode::Esports,
        private: true,
    });
    w.init_resource::<MatchState>();
    w.init_resource::<series::Tournament>();
    w.init_resource::<caster::CasterPolicy>();
    w.init_resource::<JoinCounter>();
    w.init_resource::<Messages<DisconnectRequest>>();
    w.add_observer(on_join);
    w.spawn(MatchInfo {
        phase: MatchPhase::Lobby {
            countdown: None,
            min_players: 2,
        },
        seed: 0,
        total: 0,
        alive: 0,
    });
    w
}
