//! Control-actor reservations and immutable worker admission manifest.
//! Slots 0..48 are trio positions, 48..52 are caster desks. Pending requests
//! never receive credentials. Member IDs and slots are not credentials.
use bevy::prelude::Resource;
use serde::{Deserialize, Serialize};
use sotd_shared::protocol::JoinLobby;
use std::collections::{BTreeMap, HashSet};

pub const PLAYERS: u8 = sotd_shared::esports::ESPORTS_PLAYERS as u8;
pub const TOTAL: u8 = PLAYERS + crate::ESPORTS_OBSERVER_SEATS as u8;

#[derive(Default)]
pub struct Seats(BTreeMap<String, Option<u8>>);

impl Seats {
    pub fn slot(&self, member: &str) -> Option<u8> {
        self.0.get(member).copied().flatten()
    }

    pub fn competitors(&self) -> usize {
        self.0.values().flatten().filter(|&&slot| slot < PLAYERS).count()
    }

    pub fn add(&mut self, member: String, request_cast: bool) -> Result<(), String> {
        let slot = if request_cast {
            if self.0.values().filter(|s| s.is_none()).count() >= 8 {
                return Err("Caster request list is full".into());
            }
            None
        } else {
            Some(self.free(0..PLAYERS).ok_or("Competitor seats full")?)
        };
        self.0.insert(member, slot);
        Ok(())
    }

    fn free(&self, range: std::ops::Range<u8>) -> Option<u8> {
        range.into_iter().find(|i| !self.0.values().any(|s| *s == Some(*i)))
    }

    pub fn remove(&mut self, member: &str) {
        self.0.remove(member);
    }

    /// A host can swap competitors, including bots. A caster request never
    /// displaces an admitted competitor; it needs an empty slot.
    pub fn assign(&mut self, member: &str, slot: Option<u8>) -> Result<(), String> {
        let old = *self.0.get(member).ok_or("Unknown member")?;
        let dest = match slot {
            Some(i) if i < PLAYERS => i,
            Some(_) => return Err("Invalid trio slot".into()),
            None if member.starts_with("bot-") => return Err("Bots cannot cast".into()),
            None if old.is_some_and(|s| s >= PLAYERS) => return Ok(()),
            None => self.free(PLAYERS..TOTAL).ok_or("All caster desks are occupied")?,
        };
        if old == Some(dest) {
            return Ok(());
        }
        if let Some((_, other)) = self.0.iter_mut().find(|(_, s)| **s == Some(dest)) {
            if !old.is_some_and(|s| s < PLAYERS) {
                return Err("Choose an empty trio slot".into());
            }
            *other = old;
        }
        self.0.insert(member.to_owned(), Some(dest));
        Ok(())
    }

    pub fn issue(&self, name: impl Fn(&str) -> String) -> Manifest {
        let mut manifest = Manifest::default();
        for (member, slot) in &self.0 {
            if let Some(slot) = slot {
                let mut key = format!("{:032x}", rand::random::<u128>());
                while manifest.0.contains_key(&key) {
                    key = format!("{:032x}", rand::random::<u128>());
                }
                manifest.0.insert(
                    key,
                    Reservation {
                        member: member.clone(),
                        name: name(member),
                        slot: *slot,
                    },
                );
            }
        }
        manifest
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Reservation {
    pub member: String,
    pub name: String,
    pub slot: u8,
}

#[derive(Resource, Default, Serialize, Deserialize)]
pub struct Manifest(BTreeMap<String, Reservation>);

impl Manifest {
    pub fn load() -> Self {
        let raw = std::env::var("SOTD_ROOM_MANIFEST").expect("private esports worker needs roster");
        let manifest: Self = serde_json::from_str(&raw).expect("invalid private roster");
        let mut slots = HashSet::new();
        let mut members = HashSet::new();
        assert!(
            manifest
                .0
                .iter()
                .all(|(key, r)| sotd_shared::room_claim::RoomClaim::parse(key).is_some()
                    && r.slot < TOTAL
                    && slots.insert(r.slot)
                    && members.insert(&r.member)
                    && (r.slot < PLAYERS || !r.member.starts_with("bot-"))),
            "invalid seat reservations"
        );
        manifest
    }

    pub fn for_member(&self, member: &str) -> Option<(&str, u8)> {
        self.0
            .iter()
            .find(|(_, r)| r.member == member)
            .map(|(k, r)| (k.as_str(), r.slot))
    }

    pub fn authorize(&self, join: &JoinLobby) -> Option<&Reservation> {
        let r = self.0.get(&format!("{:032x}", join.room_claim?.0))?;
        ((r.slot >= PLAYERS) == join.watch_only && r.member.starts_with("bot-") == join.is_bot).then_some(r)
    }
}

#[cfg(test)]
#[path = "room_admission_tests.rs"]
mod tests;
