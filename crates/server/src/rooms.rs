//! Control-socket lobby state. Only the actor's ticks advance the countdown.
use std::collections::HashMap;
use std::time::Instant;

use rand::Rng;
use serde::Deserialize;
use serde_json::json;

const COUNTDOWN: u64 = 5;
const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

#[derive(Default)]
pub(crate) struct Rooms {
    rooms: HashMap<String, Room>,
    membership: HashMap<u64, String>,
}

pub struct Launch {
    pub code: String,
    pub mode: String,
    pub humans: Vec<u64>,
    pub bots: usize,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum Command {
    Create {
        #[serde(default)]
        name: String,
        #[serde(flatten)]
        settings: Settings,
    },
    Join {
        #[serde(default)]
        name: String,
        code: String,
    },
    Settings {
        #[serde(flatten)]
        settings: Settings,
    },
    Bots {
        count: usize,
    },
    Start,
    Leave,
}

#[derive(Deserialize)]
struct Settings {
    mode: String,
    target: usize,
    #[serde(default)]
    auto: bool,
}

impl Settings {
    fn capacity(&self) -> usize {
        if self.mode == "esports" { 48 } else { 32 }
    }

    fn validate(&self) -> Result<(), String> {
        if !matches!(self.mode.as_str(), "classic" | "blitz" | "snipers" | "esports") {
            return Err("Unknown game mode".into());
        }
        let max = self.capacity();
        if !(1..=max).contains(&self.target) {
            return Err(format!("Target must be between 1 and {max}"));
        }
        Ok(())
    }
}

struct Room {
    settings: Settings,
    // Always nonempty; the earliest remaining player is the host.
    humans: Vec<(u64, String)>,
    bots: usize,
    phase: Phase,
}

#[derive(Clone, Copy)]
enum Phase {
    Waiting,
    Countdown { since: Instant, seconds: u64 },
    Requested,
    Launching,
}

impl Room {
    fn starting(&self) -> bool {
        matches!(self.phase, Phase::Requested | Phase::Launching)
    }

    fn eligible(&self) -> bool {
        self.settings.auto && self.humans.len() + self.bots >= self.settings.target
    }

    // Cancel even if the room falls below target and refills between ticks.
    fn check_countdown(&mut self) {
        if matches!(self.phase, Phase::Countdown { .. }) && !self.eligible() {
            self.phase = Phase::Waiting;
        }
    }
}

fn player_name(raw: &str) -> String {
    let name: String = raw
        .chars()
        .filter(|c| !c.is_control())
        .skip_while(|c| c.is_whitespace())
        .take(24)
        .collect();
    let name = name.trim_end();
    if name.is_empty() { "Survivor" } else { name }.to_owned()
}

impl Rooms {
    fn new_code(&self) -> String {
        let mut rng = rand::rng();
        loop {
            let code: String = (0..6)
                .map(|_| ALPHABET[rng.random_range(0..ALPHABET.len())] as char)
                .collect();
            if !self.rooms.contains_key(&code) {
                return code;
            }
        }
    }

    fn hosted(&mut self, id: u64) -> Result<&mut Room, String> {
        let code = self.membership.get(&id).ok_or("Not in a room")?;
        let room = self.rooms.get_mut(code).expect("membership has a room");
        if room.humans[0].0 != id {
            return Err("Only the host can do that".into());
        }
        if room.starting() {
            return Err("Match is starting".into());
        }
        Ok(room)
    }

    pub fn command(&mut self, id: u64, text: &str) -> Result<(), String> {
        let cmd: Command = serde_json::from_str(text).map_err(|_| "Invalid room command")?;
        match cmd {
            Command::Create { .. } | Command::Join { .. } if self.membership.contains_key(&id) => {
                return Err("Leave your current room first".into());
            }
            Command::Create { name, settings } => {
                settings.validate()?;
                let code = self.new_code();
                let room = Room {
                    settings,
                    humans: vec![(id, player_name(&name))],
                    bots: 0,
                    phase: Phase::Waiting,
                };
                self.rooms.insert(code.clone(), room);
                self.membership.insert(id, code);
            }
            Command::Join { name, code } => {
                let code = code.trim().to_ascii_uppercase();
                let room = self.rooms.get_mut(&code).ok_or("Room not found")?;
                if room.starting() {
                    return Err("Match is starting".into());
                }
                if room.humans.len() + room.bots >= room.settings.capacity() {
                    return Err("Room is full".into());
                }
                room.humans.push((id, player_name(&name)));
                self.membership.insert(id, code);
            }
            Command::Settings { settings } => {
                let room = self.hosted(id)?;
                settings.validate()?;
                if room.humans.len() + room.bots > settings.capacity() {
                    return Err("Too many players for this mode".into());
                }
                room.settings = settings;
                room.check_countdown();
            }
            Command::Bots { count } => {
                let room = self.hosted(id)?;
                if count > room.settings.capacity().saturating_sub(room.humans.len()) {
                    return Err("Too many bots for this room".into());
                }
                room.bots = count;
                room.check_countdown();
            }
            Command::Start => self.hosted(id)?.phase = Phase::Requested,
            Command::Leave => self.disconnect(id),
        }
        Ok(())
    }

    pub fn disconnect(&mut self, id: u64) {
        let Some(code) = self.membership.remove(&id) else {
            return;
        };
        let room = self.rooms.get_mut(&code).expect("membership has a room");
        room.humans.retain(|&(player, _)| player != id);
        if room.humans.is_empty() {
            self.rooms.remove(&code);
        } else {
            room.check_countdown();
        }
    }

    pub fn snapshot(&self, id: u64) -> Option<String> {
        let code = self.membership.get(&id)?;
        let room = self.rooms.get(code)?;
        let mut players: Vec<_> = room
            .humans
            .iter()
            .map(|(player, name)| json!({"id": player.to_string(), "name": name, "bot": false}))
            .collect();
        players.extend((1..=room.bots).map(
            |n| json!({"id": format!("bot-{n}"), "name": format!("Bot {n:02}"), "bot": true}),
        ));
        let countdown = match room.phase {
            Phase::Countdown { seconds, .. } => Some(seconds),
            _ => None,
        };
        Some(
            json!({
                "type": "room", "code": code, "host": room.humans[0].0.to_string(),
                "you": id.to_string(), "mode": room.settings.mode, "target": room.settings.target,
                "auto": room.settings.auto, "countdown": countdown, "starting": room.starting(),
                "players": players,
            })
            .to_string(),
        )
    }

    pub fn tick(&mut self, now: Instant) -> Vec<Launch> {
        let mut launches = Vec::new();
        for (code, room) in &mut self.rooms {
            match room.phase {
                Phase::Waiting if room.eligible() => {
                    room.phase = Phase::Countdown {
                        since: now,
                        seconds: COUNTDOWN,
                    };
                    continue;
                }
                Phase::Countdown { since, .. } if (now - since).as_secs() < COUNTDOWN => {
                    room.phase = Phase::Countdown {
                        since,
                        seconds: COUNTDOWN - (now - since).as_secs(),
                    };
                    continue;
                }
                Phase::Requested | Phase::Countdown { .. } => {}
                Phase::Waiting | Phase::Launching => continue,
            }
            room.phase = Phase::Launching;
            launches.push(Launch {
                code: code.clone(),
                mode: room.settings.mode.clone(),
                humans: room.humans.iter().map(|&(id, _)| id).collect(),
                bots: room.bots,
            });
        }
        launches
    }

    pub fn finish(&mut self, code: &str, success: bool) {
        let Some(room) = self.rooms.get_mut(code) else {
            return;
        };
        if !matches!(room.phase, Phase::Launching) {
            return;
        }
        if success {
            for (id, _) in &room.humans {
                self.membership.remove(id);
            }
            self.rooms.remove(code);
        } else {
            room.settings.auto = false;
            room.phase = Phase::Waiting;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;
    use std::time::Duration;

    const CREATE: &str = r#"{"type":"create","name":" Host ","mode":"classic","target":1}"#;
    const AUTO: &str = r#"{"type":"settings","mode":"blitz","target":2,"auto":true}"#;
    const START: &str = r#"{"type":"start"}"#;
    const BOT: &str = r#"{"type":"bots","count":1}"#;

    fn view(rooms: &Rooms, id: u64) -> Value {
        serde_json::from_str(&rooms.snapshot(id).unwrap()).unwrap()
    }

    fn create(rooms: &mut Rooms, id: u64) -> String {
        rooms.command(id, CREATE).unwrap();
        view(rooms, id)["code"].as_str().unwrap().to_owned()
    }

    fn join(code: &str) -> String {
        json!({"type":"join","code":code,"name":" \n\t"}).to_string()
    }

    #[test]
    fn rooms_are_distinct_and_membership_is_exclusive() {
        let mut r = Rooms::default();
        let a = create(&mut r, 1);
        let b = create(&mut r, 2);
        assert_ne!(a, b);
        assert_eq!(a.len(), 6);
        assert!(a.bytes().all(|c| ALPHABET.contains(&c)));
        assert!(r.command(1, CREATE).is_err());
        assert!(r.command(1, &join(&a)).is_err());
        assert!(r.command(1, &join(&b)).is_err());
        assert!(r.command(3, &join("missing")).is_err());
        assert!(r.snapshot(3).is_none());
        r.command(1, BOT).unwrap();
        assert_eq!(view(&r, 1)["players"][1]["name"], "Bot 01");
        assert_eq!(view(&r, 2)["players"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn capacity_counts_bots_but_target_is_not_a_cap() {
        let mut r = Rooms::default();
        let code = create(&mut r, 1);
        let fill = r#"{"type":"bots","count":31}"#;
        r.command(1, fill).unwrap();
        assert!(r.command(2, &join(&code)).is_err());
        r.command(1, BOT).unwrap();
        r.command(2, &join(&code)).unwrap();
        assert!(r.command(1, fill).is_err());
        assert_eq!(view(&r, 1)["players"].as_array().unwrap().len(), 3);
    }

    #[test]
    fn host_permissions_and_transfer_follow_join_order() {
        let mut r = Rooms::default();
        let code = create(&mut r, 1);
        r.command(9, &join(&code)).unwrap();
        r.command(2, &join(&code)).unwrap();
        for cmd in [AUTO, BOT, START] {
            assert!(r.command(9, cmd).is_err());
            assert!(r.command(3, cmd).is_err());
        }
        let state = view(&r, 9);
        assert_eq!(state["you"], "9");
        assert_eq!(state["players"][0]["name"], "Host");
        assert_eq!(state["players"][1]["name"], "Survivor");
        r.disconnect(1);
        assert_eq!(view(&r, 2)["host"], "9");
        r.command(9, BOT).unwrap();
        r.command(9, r#"{"type":"leave"}"#).unwrap();
        assert_eq!(view(&r, 2)["host"], "2");
        r.disconnect(2);
        assert!(r.command(1, &join(&code)).is_err());
    }

    #[test]
    fn auto_countdown_cancels_and_restarts_from_five() {
        let mut r = Rooms::default();
        let code = create(&mut r, 1);
        r.command(1, AUTO).unwrap();
        r.command(2, &join(&code)).unwrap();
        let now = Instant::now();
        let at = |s| now + Duration::from_secs(s);
        assert!(r.tick(now).is_empty());
        assert_eq!(view(&r, 1)["countdown"], 5);
        assert!(r.tick(at(4)).is_empty());
        assert_eq!(view(&r, 1)["countdown"], 1);
        r.disconnect(2);
        assert!(view(&r, 1)["countdown"].is_null());
        r.command(1, BOT).unwrap();
        assert!(r.tick(at(5)).is_empty());
        assert!(r.tick(at(9)).is_empty());
        let launches = r.tick(at(10));
        assert_eq!(launches.len(), 1);
        assert_eq!(launches[0].mode, "blitz");
        assert_eq!(launches[0].bots, 1);
        assert!(r.tick(at(11)).is_empty());
    }

    #[test]
    fn force_start_freezes_and_launches_once_even_solo() {
        let mut r = Rooms::default();
        let code = create(&mut r, 1);
        r.command(1, AUTO).unwrap();
        r.command(1, START).unwrap();
        assert!(r.command(2, &join(&code)).is_err());
        let now = Instant::now();
        let launches = r.tick(now);
        assert_eq!(launches.len(), 1);
        assert_eq!(launches[0].code, code);
        assert_eq!(launches[0].humans, vec![1]);
        assert_eq!(view(&r, 1)["starting"], true);
        for cmd in [START, AUTO, BOT] {
            assert!(r.command(1, cmd).is_err());
        }
        assert!(r.command(2, &join(&code)).is_err());
        assert!(r.tick(now).is_empty());
        r.finish(&code, true);
        assert!(r.snapshot(1).is_none());
        assert!(r.command(2, &join(&code)).is_err());
        create(&mut r, 1);
    }

    #[test]
    fn failed_launch_restores_manual_room() {
        let mut r = Rooms::default();
        let code = create(&mut r, 1);
        r.command(1, AUTO).unwrap();
        r.command(1, BOT).unwrap();
        r.command(1, START).unwrap();
        let now = Instant::now();
        assert_eq!(r.tick(now).len(), 1);
        r.finish(&code, false);
        assert!(r.tick(now).is_empty());
        let state = view(&r, 1);
        assert_eq!(state["starting"], false);
        assert_eq!(state["auto"], false);
        assert!(state["countdown"].is_null());
        assert_eq!(state["players"].as_array().unwrap().len(), 2);
        r.command(2, &join(&code)).unwrap();
        r.command(1, START).unwrap();
        assert_eq!(r.tick(now)[0].humans, vec![1, 2]);
    }
}
