use super::*;
use sotd_shared::caster::CasterCredential;
use subtle::ConstantTimeEq;

#[derive(Resource, Default)]
pub(super) struct CasterPolicy(Option<CasterCredential>);

impl CasterPolicy {
    pub(super) fn load(mode: GameMode) -> Self {
        if !mode.esports() { return Self(None); }
        match std::env::var("SOTD_CASTER_TOKEN") {
            Ok(value) => Self(Some(CasterCredential::parse(&value)
                .expect("SOTD_CASTER_TOKEN must be exactly 32 ASCII hex characters"))),
            Err(std::env::VarError::NotPresent) => {
                warn!("esports watch-only feed is OPEN (no caster credential configured)");
                Self(None)
            }
            Err(_) => panic!("invalid SOTD_CASTER_TOKEN encoding"),
        }
    }

    pub(super) fn allows(&self, mode: GameMode, join: &JoinLobby) -> bool {
        !mode.esports() || !join.watch_only || self.0.as_ref().is_none_or(|expected| {
            join.caster.as_ref().is_some_and(|input| bool::from(expected.0.ct_eq(&input.0)))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn watch_role_requires_correct_credential_only_in_locked_esports() {
        let key = CasterCredential([b'a'; 32]);
        let locked = CasterPolicy(Some(key.clone()));
        let mut join = JoinLobby { name: String::new(), is_bot: true, watch_only: true, caster: None, room_claim: None };
        assert!(CasterPolicy::default().allows(GameMode::Esports, &join));
        assert!(locked.allows(GameMode::Classic, &join));
        assert!(!locked.allows(GameMode::Esports, &join));
        join.caster = Some(CasterCredential([b'b'; 32]));
        assert!(!locked.allows(GameMode::Esports, &join));
        join.caster = Some(key);
        assert!(locked.allows(GameMode::Esports, &join));
        join.watch_only = false;
        join.caster = None;
        assert!(locked.allows(GameMode::Esports, &join));
    }

    #[test]
    fn join_rejects_uncredentialed_watcher_before_committing_role() {
        let mut w = World::new();
        w.insert_resource(ServerCfg { port: 0, min_players: 2, lobby_countdown: 0., zone_speed: 1.,
            relay_unlock_at: 0., seed: 0, mode: GameMode::Esports, private: false });
        let key = CasterCredential([b'c'; 32]);
        w.insert_resource(CasterPolicy(Some(key.clone())));
        w.init_resource::<Messages<DisconnectRequest>>();
        w.init_resource::<JoinCounter>();
        w.add_observer(on_join);
        for (credential, admitted) in [(None, false), (Some(key), true)] {
            let client = w.spawn_empty().id();
            let player = w.spawn((PlayerState::Spectating, Watcher, Sim::pending(client),
                Player { client_id: client.to_bits(), name: "pending".into(), is_bot: false })).id();
            w.trigger(FromClient { client_id: ClientId::Client(client),
                message: JoinLobby { name: "caster".into(), is_bot: false, watch_only: true, caster: credential, room_claim: None } });
            w.flush();
            let sim = w.get::<Sim>(player).unwrap();
            assert_eq!((sim.joined, sim.join_refused), (admitted, !admitted));
            assert!(sim.join_index.is_none());
            assert_eq!(w.resource_mut::<Messages<DisconnectRequest>>().drain().next().map(|r| r.client), (!admitted).then_some(client));
        }
    }
}
