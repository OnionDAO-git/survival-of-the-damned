//! Single owner of room state and match processes, off the async socket workers.
use std::{
    collections::{HashMap, hash_map::Entry},
    sync::{Arc, RwLock},
    thread,
    time::{Duration, Instant},
};

use serde_json::{Value, json};
use tokio::sync::mpsc::{self, Sender, error::TryRecvError};

use crate::{instances::Instances, rooms::Rooms};

pub(crate) type Tickets = Arc<RwLock<HashMap<String, u16>>>;

pub(crate) enum Event {
    Connect(u64, Sender<String>),
    Message(u64, String),
    Disconnect(u64),
}

struct Peer {
    out: Sender<String>,
    snapshot: Option<String>,
}

#[derive(Default)]
struct Lobby {
    rooms: Rooms,
    peers: HashMap<u64, Peer>,
}

pub(crate) fn start(tickets: Tickets) -> Sender<Event> {
    let (tx, mut rx) = mpsc::channel(1024);
    thread::spawn(move || {
        let mut lobby = Lobby::default();
        let mut instances = Instances::default();
        let mut next_tick = Instant::now();
        loop {
            // Limit each batch so a busy socket cannot starve the countdown.
            let mut changed = false;
            for _ in 0..256 {
                match rx.try_recv() {
                    Ok(event) => {
                        lobby.handle(event);
                        changed = true;
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => return,
                }
            }
            let now = Instant::now();
            if now >= next_tick {
                next_tick = now + Duration::from_millis(150);
                lobby.tick(now, &mut instances, &tickets);
                changed = true;
            }
            if changed {
                lobby.publish();
            }
            thread::sleep(Duration::from_millis(25));
        }
    });
    tx
}

impl Lobby {
    fn disconnect(&mut self, id: u64) {
        if self.peers.remove(&id).is_some() {
            self.rooms.disconnect(id);
        }
    }

    fn send(&mut self, id: u64, message: Value) {
        if let Some(peer) = self.peers.get(&id)
            && peer.out.try_send(message.to_string()).is_err()
        {
            self.disconnect(id);
        }
    }

    fn handle(&mut self, event: Event) {
        match event {
            Event::Connect(id, out) => {
                if !out.is_closed() {
                    self.peers.entry(id).or_insert(Peer {
                        out,
                        snapshot: None,
                    });
                }
            }
            Event::Disconnect(id) => self.disconnect(id),
            Event::Message(id, text) => {
                let Some(peer) = self.peers.get_mut(&id) else {
                    return;
                };
                if peer.out.is_closed() {
                    self.disconnect(id);
                    return;
                }
                match self.rooms.command(id, &text) {
                    Err(message) => self.send(id, json!({"type":"error", "message":message})),
                    Ok(()) => {
                        if let Ok(cmd) = serde_json::from_str::<Value>(&text)
                            && cmd["type"] == "leave"
                        {
                            peer.snapshot = None;
                            self.send(id, json!({"type":"left"}));
                        }
                    }
                }
            }
        }
    }

    fn publish(&mut self) {
        self.peers.retain(|&id, peer| {
            let snapshot = self.rooms.snapshot(id);
            if snapshot != peer.snapshot {
                let text = snapshot.clone().unwrap_or_else(|| json!({"type":"closed"}).to_string());
                if peer.out.try_send(text).is_err()
                {
                    self.rooms.disconnect(id);
                    return false;
                }
                peer.snapshot = snapshot;
            }
            true
        });
    }

    fn tick(&mut self, now: Instant, instances: &mut Instances, tickets: &Tickets) {
        self.peers.retain(|&id, peer| {
            if peer.out.is_closed() {
                self.rooms.disconnect(id);
                return false;
            }
            true
        });

        // Invalidate old routes before the allocator can reuse a port.
        let finished = instances.reap();
        if !finished.is_empty() {
            tickets.write().unwrap().retain(|_, port| !finished.contains(port));
        }
        for launch in self.rooms.tick(now) {
            let result = instances.launch(&launch);
            self.rooms.finish(&launch.code, result.is_ok());
            for id in launch.humans {
                match &result {
                    Err(message) => self.send(id, json!({"type":"error", "message":message})),
                    Ok(port) => {
                        let Some(peer) = self.peers.get_mut(&id) else {
                            continue;
                        };
                        let Ok(permit) = peer.out.clone().try_reserve_owned() else {
                            self.disconnect(id);
                            continue;
                        };
                        let ticket = issue_ticket(tickets, *port);
                        peer.snapshot = None;
                        let seat = launch.manifest.as_ref().and_then(|m| m.for_member(&id.to_string()));
                        let watch = seat.is_some_and(|(_,slot)| slot >= crate::room_seats::PLAYERS);
                        permit.send(
                            json!({
                                "type":"play", "ticket":ticket,
                                "claim":seat.map(|(key,_)| key), "watch":watch,
                                "casterAuth":watch && std::env::var_os("SOTD_CASTER_TOKEN").is_some(),
                                "mode":launch.mode, "code":launch.code
                            })
                            .to_string(),
                        );
                    }
                }
            }
        }
    }
}

// A route belongs to the running match, not the lifetime of the lobby socket.
fn issue_ticket(tickets: &Tickets, port: u16) -> String {
    loop {
        let ticket = format!("{:032x}", rand::random::<u128>());
        if let Entry::Vacant(entry) = tickets.write().unwrap().entry(ticket.clone()) {
            entry.insert(port);
            return ticket;
        }
    }
}
