//! Precisely positioned player entities are either replicated in full or absent.
//! Decisions come only from the simulation and admission state, never client camera intent.
use super::*;
use bevy_replicon::server::server_tick::ServerTick;

const SIGHT_RANGE: f32 = 180.;
type Mask = u16;
const _: () = assert!(esports::SQUAD_COUNT <= Mask::BITS as usize);

pub(super) fn plugin(mode: GameMode) -> impl Plugin {
    move |app: &mut App| {
        if !mode.esports() { return; }
        // Fail closed even if a player spawns without complete simulation state.
        app.register_required_components::<Player, Audience>()
            .add_visibility_filter::<Audience>()
            .add_systems(PostUpdate, refresh.after(ServerSystems::IncrementTick).before(ServerSystems::Send)
                .run_if(resource_changed::<ServerTick>));
    }
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
#[component(immutable)]
enum Seat {
    Pending,
    Competitor(Mask),
    Caster,
}

impl Seat {
    fn for_player(sim: &Sim, squad: Option<&Squad>) -> Self {
        if !sim.joined || sim.join_refused {
            Self::Pending
        } else if sim.join_index.is_none() {
            // on_join authenticated this watch-only registration before committing it.
            Self::Caster
        } else {
            // Mid-match joiners may have a *future* squad; they cannot scout for it yet.
            Self::Competitor(if sim.in_match { bit(squad.map(|s| s.0)) } else { 0 })
        }
    }
}

#[derive(Component, PartialEq, Eq)]
#[component(immutable)]
struct Audience {
    owner: Entity,
    lobby: bool,
    squads: Mask,
}

impl Default for Audience {
    fn default() -> Self {
        Self { owner: Entity::PLACEHOLDER, lobby: false, squads: 0 }
    }
}

impl VisibilityFilter for Audience {
    type ClientComponent = Seat;
    type Scope = Entity;

    fn is_visible(&self, client: Entity, seat: Option<&Seat>) -> bool {
        self.owner == client || match seat {
            Some(Seat::Caster) => true,
            Some(Seat::Competitor(mask)) => self.lobby || self.squads & mask != 0,
            _ => false,
        }
    }
}

fn bit(squad: Option<u8>) -> Mask {
    squad.and_then(|s| 1u16.checked_shl(s.into())).unwrap_or(0)
}

fn sight_mask(map: &WorldMap, eyes: &[(Mask, Vec3)], at: Vec3, mut visible: Mask) -> Mask {
    for &(team, eye) in eyes {
        if team & visible != 0 { continue; }
        let d = at - eye;
        let len = d.length();
        if len <= SIGHT_RANGE && (len <= f32::EPSILON || raycast_world(map, eye, d / len, len).is_none()) {
            visible |= team;
        }
    }
    visible
}

fn eye(sim: &Sim, state: PlayerState, squad: Option<&Squad>, pos: Vec3) -> Option<(Mask, Vec3)> {
    let Seat::Competitor(team) = Seat::for_player(sim, squad) else { return None };
    (team != 0 && matches!(state, PlayerState::Alive | PlayerState::Dropping))
        .then_some((team, pos + Vec3::Y * EYE_HEIGHT))
}

fn refresh(
    map: Res<WorldMap>,
    info: Query<&MatchInfo>,
    players: Query<(Entity, &Sim, &PlayerState, &NetTransform, Option<&Squad>, Option<&Audience>)>,
    seats: Query<Option<&Seat>, With<ConnectedClient>>,
    mut commands: Commands,
) {
    let lobby = info.single().is_ok_and(|m| matches!(m.phase, MatchPhase::Lobby { .. } | MatchPhase::Drafting));
    let eyes: Vec<_> = players.iter().filter_map(|(_, sim, state, net, squad, _)| eye(sim, *state, squad, net.pos)).collect();
    for (entity, sim, state, net, squad, prev) in &players {
        let seat = Seat::for_player(sim, squad);
        if let Ok(old) = seats.get(sim.client_entity) && old != Some(&seat) {
            commands.entity(sim.client_entity).insert(seat);
        }
        let squads = if sim.in_match && !lobby {
            sight_mask(&map, &eyes, net.pos + Vec3::Y * EYE_HEIGHT, bit(squad.map(|s| s.0)))
        } else { 0 };
        let audience = Audience { owner: sim.client_entity, lobby: lobby && !sim.in_match && *state == PlayerState::Lobby, squads };
        if prev != Some(&audience) {
            commands.entity(entity).insert(audience);
        }
    }
}

/// Unreliable events are independent of entity replication. Check both ends at shot time:
/// even a friendly muzzle must not disclose a precise distant/hidden impact.
pub(super) fn send_shot(world: &mut World, shooter_squad: Option<u8>, hits: &[(Entity, bool, f32)], shot: ShotFired) {
    if !world.resource::<ServerCfg>().mode.esports() {
        world.commands().server_trigger(ToClients { targets: SendTargets::All, message: shot });
        return;
    }
    let mut eyes = Vec::new();
    let mut clients = Vec::new();
    let mut players = world.query::<(&Sim, &PlayerState, Option<&Squad>, &NetTransform)>();
    for (sim, state, squad, net) in players.iter(world) {
        eyes.extend(eye(sim, *state, squad, net.pos));
        clients.push((sim.client_entity, Seat::for_player(sim, squad)));
    }
    let map = world.resource::<WorldMap>();
    let origin = shot.from + Vec3::Y * (EYE_HEIGHT - MUZZLE_HEIGHT);
    let mut squads = sight_mask(map, &eyes, origin, bit(shooter_squad)) & sight_mask(map, &eyes, shot.to, 0);
    // Don't disclose a hidden hit via the end of a penetrating/multi-pellet shot.
    for &(target, _, _) in hits {
        if let Some(net) = world.get::<NetTransform>(target) {
            squads &= sight_mask(map, &eyes, net.pos + Vec3::Y * EYE_HEIGHT, bit(world.get::<Squad>(target).map(|s| s.0)));
        } else {
            squads = 0;
        }
    }
    for (client, seat) in clients {
        if seat == Seat::Caster || matches!(seat, Seat::Competitor(team) if team & squads != 0) {
            world.commands().server_trigger(ToClients { targets: SendTargets::Single(ClientId::Client(client)), message: shot });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_replicon::test_app::{ServerTestAppExt, TestClientEntity};
    use sotd_shared::map::{Biome, Obstacle, ObstacleKind, Shape};

    fn base() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin,
            RepliconPlugins.set(ServerPlugin::new(PostUpdate)), ProtocolPlugin));
        app
    }

    fn spawn(w: &mut World, client: Entity, id: u64, team: Option<u8>, x: f32, z: f32) -> Entity {
        let mut sim = Sim::pending(client);
        sim.joined = true;
        sim.in_match = team.is_some();
        sim.join_index = team.map(usize::from);
        let mut player = w.spawn((sim, Player { client_id: id, name: id.to_string(), is_bot: false },
            if team.is_some() { PlayerState::Alive } else { PlayerState::Spectating },
            NetTransform { pos: Vec3::new(x, 0., z), ..default() }, Health(MAX_HP), Loadout::default()));
        if let Some(s) = team { player.insert(Squad(s)); }
        player.id()
    }

    #[derive(Resource, Default)]
    struct Shots(u32);

    fn receive(server: &mut App, client: &mut App) -> Vec<u64> {
        server.update();
        server.exchange_with_client(client);
        client.update();
        let w = client.world_mut();
        let mut ids: Vec<_> = w.query::<(&Player, &NetTransform)>().iter(w).map(|(p, _)| p.client_id).collect();
        ids.sort_unstable();
        ids
    }

    #[test]
    fn real_replication_despawns_hidden_enemies_and_rechecks_roles_each_round() {
        let mut server = base();
        server.add_plugins(plugin(GameMode::Esports))
            .init_resource::<EsportsRuntime>().init_resource::<DamageLedger>().init_resource::<MatchState>()
            .insert_resource(ServerCfg { port: 0, mode: GameMode::Esports, min_players: 2,
                private: false, seed: 0, lobby_countdown: 0., zone_speed: 1., relay_unlock_at: 0. })
            .insert_resource(WorldMap::from_obstacles(0, vec![Obstacle {
                shape: Shape::Box { center: Vec3::new(5., 2., 0.), half: Vec3::new(1., 2., 2.) },
                kind: ObstacleKind::Crate, biome: Biome::Loop,
            }], vec![]));
        let info = server.world_mut().spawn(MatchInfo { phase: MatchPhase::InProgress, alive: 3, total: 3, seed: 0 }).id();
        let mut client = base();
        client.init_resource::<Shots>().add_observer(|_: On<ShotFired>, mut shots: ResMut<Shots>| shots.0 += 1);
        server.finish();
        client.finish();
        server.connect_client(&mut client);
        let owner = **client.world().resource::<TestClientEntity>();
        let w = server.world_mut();
        let me = spawn(w, owner, 1, Some(0), 0., 0.);
        let other = w.spawn_empty().id();
        let mate = spawn(w, other, 2, Some(0), -200., 0.);
        let other = w.spawn_empty().id();
        let enemy = spawn(w, other, 3, Some(1), 10., 0.);
        let incomplete = w.spawn((Player { client_id: 4, name: "incomplete".into(), is_bot: false }, NetTransform::default())).id();
        assert_eq!(receive(&mut server, &mut client), [1, 2]); // blocked for me, out of range for mate
        server.world_mut().despawn(incomplete);
        server.world_mut().get_mut::<NetTransform>(mate).unwrap().pos = Vec3::new(10., 0., 5.);
        assert_eq!(receive(&mut server, &mut client), [1, 2, 3]); // seen by my teammate
        server.world_mut().entity_mut(mate).insert(PlayerState::Dead);
        assert_eq!(receive(&mut server, &mut client), [1, 2]);
        // Disappearing from replication was not death: authoritative match/squad aggregates
        // (which the participant HUD uses) aren't computed from visible client entities.
        assert_eq!(client.world_mut().query::<&MatchInfo>().single(client.world()).unwrap().alive, 3);
        assert_eq!(server.world().get::<PlayerState>(enemy), Some(&PlayerState::Alive));
        let shot = ShotFired { shooter_client_id: 1, weapon: WeaponKind::Pistol,
            from: Vec3::Y * MUZZLE_HEIGHT, to: Vec3::new(10., 1., 0.), hit: true };
        send_shot(server.world_mut(), Some(0), &[], shot);
        receive(&mut server, &mut client);
        assert_eq!(client.world().resource::<Shots>().0, 0);
        send_shot(server.world_mut(), Some(0), &[], ShotFired { to: Vec3::new(0., 1., 1.), ..shot });
        receive(&mut server, &mut client);
        assert_eq!(client.world().resource::<Shots>().0, 1); // visible friendly tracer
        server.world_mut().get_mut::<Sim>(me).unwrap().in_match = false;
        assert_eq!(receive(&mut server, &mut client), [1]); // future squad isn't entitled
        server.world_mut().get_mut::<Sim>(me).unwrap().join_index = None;
        assert_eq!(receive(&mut server, &mut client), [1, 2, 3]); // admitted watch-only
        send_shot(server.world_mut(), Some(0), &[], shot);
        receive(&mut server, &mut client);
        assert_eq!(client.world().resource::<Shots>().0, 2);
        server.world_mut().get_mut::<Sim>(me).unwrap().joined = false;
        assert_eq!(receive(&mut server, &mut client), [1]); // unregistered is never a caster
        {
            let w = server.world_mut();
            w.get_mut::<Sim>(me).unwrap().joined = true;
            w.get_mut::<Sim>(me).unwrap().join_index = Some(0);
            w.get_mut::<Sim>(me).unwrap().in_match = true;
            w.get_mut::<MatchInfo>(info).unwrap().phase = MatchPhase::Intermission { winner: None, restart_in: 5. };
        }
        assert_eq!(receive(&mut server, &mut client), [1, 2]); // retained world is not a lobby
        reset_to_lobby(server.world_mut());
        assert_eq!(receive(&mut server, &mut client), [1, 2, 3]);
        {
            let w = server.world_mut();
            for e in [me, mate, enemy] {
                w.entity_mut(e).insert(PlayerState::Alive);
                w.get_mut::<Sim>(e).unwrap().in_match = true;
            }
            w.get_mut::<NetTransform>(enemy).unwrap().pos = Vec3::X * 250.;
            w.get_mut::<MatchInfo>(info).unwrap().phase = MatchPhase::InProgress;
        }
        assert_eq!(receive(&mut server, &mut client), [1, 2]); // no stale lobby/old-round grants
    }
}
