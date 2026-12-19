//! Control-socket lobby state. Only the actor's ticks advance the countdown.
use std::collections::HashMap;
use std::time::Instant;

use rand::Rng;
use serde::Deserialize;
use serde_json::json;
use sotd_shared::draft_series::{FINALS_MIN_GAMES, FINALS_MAX_GAMES};
use crate::room_seats::{Seats, Manifest, PLAYERS};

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
    pub difficulty: Difficulty,
    pub series: Option<RoomSeries>,
    pub humans: Vec<u64>,
    pub bots: usize,
    pub competitors: usize,
    pub manifest: Option<Manifest>,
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
        #[serde(default)]
        watch: bool,
    },
    Assign { member: String, slot: Option<u8> },
    Dismiss { member: String },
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

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Difficulty {
    Easy,
    #[default]
    Medium,
    Hard,
    Mixed,
}

impl Difficulty {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Easy => "easy",
            Self::Medium => "medium",
            Self::Hard => "hard",
            Self::Mixed => "mixed",
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct RoomSeries {
    pub games: u32,
    pub finals: bool,
}

impl RoomSeries {
    // Match series::start for legacy rooms without overriding their worker environment.
    pub fn inherited() -> Self {
        let finals = crate::env_var("SOTD_SERIES_FINALS", 0u8) == 1;
        let requested = crate::env_var("SOTD_SERIES_LENGTH", 1u32);
        let games = if finals {
            requested.clamp(FINALS_MIN_GAMES, FINALS_MAX_GAMES)
        } else {
            requested.max(1)
        };
        Self { games, finals }
    }

    fn validate(self) -> Result<(), String> {
        if self.finals && !(FINALS_MIN_GAMES..=FINALS_MAX_GAMES).contains(&self.games) {
            return Err("Choose a finals cap from 6 to 10 games".into());
        }
        if !(1..=10).contains(&self.games) {
            return Err("Choose 1 game for single or 2–10 games for a series".into());
        }
        Ok(())
    }
}

#[derive(Deserialize)]
struct Settings {
    mode: String,
    target: usize,
    #[serde(default)]
    difficulty: Difficulty,
    #[serde(default)]
    auto: bool,
    series: Option<RoomSeries>,
}

impl Settings {
    fn capacity(&self) -> usize {
        if self.mode == "esports" { PLAYERS.into() } else { 32 }
    }

    fn validate(&self) -> Result<(), String> {
        if !matches!(self.mode.as_str(), "classic" | "blitz" | "snipers" | "esports") {
            return Err("Unknown game mode".into());
        }
        let max = self.capacity();
        if !(1..=max).contains(&self.target) {
            return Err(format!("Target must be between 1 and {max}"));
        }
        if let Some(series) = self.series {
            if self.mode != "esports" {
                return Err("Series settings require Crownfall Circuit".into());
            }
            series.validate()?;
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
    seats: Option<Seats>,
}

#[derive(Clone, Copy)]
enum Phase {
    Waiting,
    Countdown { since: Instant, seconds: u64 },
    Requested,
    Launching,
}

impl Room {
    fn competitors(&self) -> usize {
        self.seats.as_ref().map_or(self.humans.len() + self.bots, Seats::competitors)
    }

    fn starting(&self) -> bool {
        matches!(self.phase, Phase::Requested | Phase::Launching)
    }

    fn eligible(&self) -> bool {
        self.settings.auto && self.competitors() >= self.settings.target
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
                let seats = if settings.mode == "esports" {
                    let mut seats = Seats::default();
                    seats.add(id.to_string(), false)?;
                    Some(seats)
                } else { None };
                let room = Room {
                    seats,
                    settings,
                    humans: vec![(id, player_name(&name))],
                    bots: 0,
                    phase: Phase::Waiting,
                };
                self.rooms.insert(code.clone(), room);
                self.membership.insert(id, code);
            }
            Command::Join { name, code, watch } => {
                let code = code.trim().to_ascii_uppercase();
                let room = self.rooms.get_mut(&code).ok_or("Room not found")?;
                if room.starting() {
                    return Err("Match is starting".into());
                }
                if let Some(seats) = &mut room.seats {
                    seats.add(id.to_string(), watch)?;
                } else if watch {
                    return Err("Private casting requires an esports room".into());
                } else if room.humans.len() + room.bots >= room.settings.capacity() {
                    return Err("Room is full".into());
                }
                room.humans.push((id, player_name(&name)));
                self.membership.insert(id, code);
            }
            Command::Settings { settings } => {
                let room = self.hosted(id)?;
                settings.validate()?;
                if settings.mode != "esports" && room.humans.len() + room.bots > settings.capacity() {
                    return Err("Too many players for this mode".into());
                }
                if settings.mode == "esports" && room.seats.is_none() {
                    let mut seats = Seats::default();
                    for (player, _) in &room.humans { seats.add(player.to_string(), false)?; }
                    for n in 1..=room.bots { seats.add(format!("bot-{n}"), false)?; }
                    room.seats = Some(seats);
                } else if settings.mode != "esports" && room.seats.is_some() {
                    if room.competitors() != room.humans.len() + room.bots {
                        return Err("Remove casters and watch requests before switching modes".into());
                    }
                    room.seats = None;
                }
                room.settings = settings;
                room.check_countdown();
            }
            Command::Bots { count } => {
                let room = self.hosted(id)?;
                if count > room.settings.capacity() - (room.competitors() - room.bots) {
                    return Err("Too many bots for this room".into());
                }
                if let Some(seats) = &mut room.seats {
                    for n in count+1..=room.bots { seats.remove(&format!("bot-{n}")); }
                    for n in room.bots+1..=count { seats.add(format!("bot-{n}"), false)?; }
                }
                room.bots = count;
                room.check_countdown();
            }
            Command::Assign { member, slot } => {
                let room = self.hosted(id)?;
                room.seats.as_mut().ok_or("Not an esports room")?.assign(&member, slot)?;
                room.check_countdown();
            }
            Command::Dismiss { member } => {
                let room = self.hosted(id)?;
                let seats = room.seats.as_ref().ok_or("Not an esports room")?;
                let member: u64 = member.parse().map_err(|_| "Choose a human caster or request")?;
                if id == member || !room.humans.iter().any(|(m,_)| *m == member)
                    || seats.slot(&member.to_string()).is_some_and(|s| s < PLAYERS) {
                    return Err("Choose another caster or request".into());
                }
                self.disconnect(member);
            }
            Command::Start => {
                let room = self.hosted(id)?;
                if room.competitors() == 0 { return Err("Add at least one competitor".into()); }
                room.phase = Phase::Requested;
            }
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
        if let Some(seats) = &mut room.seats {
            seats.remove(&id.to_string());
            // A pending caster request must never inherit host authority.
            if let Some(host) = room.humans.iter().position(|(id, _)| seats.slot(&id.to_string()).is_some()) {
                room.humans[..=host].rotate_right(1);
            } else {
                for (member,_) in room.humans.drain(..) { self.membership.remove(&member); }
            }
        }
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
        if let Some(seats) = &room.seats {
            for p in &mut players {
                let slot = seats.slot(p["id"].as_str().unwrap());
                p["slot"] = json!(slot);
                p["role"] = json!(match slot { Some(s) if s < PLAYERS => "competitor", Some(_) => "caster", None => "requested" });
            }
        }
        let countdown = match room.phase {
            Phase::Countdown { seconds, .. } => Some(seconds),
            _ => None,
        };
        Some(
            json!({
                "type": "room", "code": code, "host": room.humans[0].0.to_string(),
                "you": id.to_string(), "mode": room.settings.mode, "target": room.settings.target,
                "difficulty": room.settings.difficulty,
                "series": room.settings.series,
                "effectiveSeries": (room.settings.mode == "esports")
                    .then(|| room.settings.series.unwrap_or_else(RoomSeries::inherited)),
                "auto": room.settings.auto, "countdown": countdown, "starting": room.starting(),
                "players": players, "competitors": room.competitors(),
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
            if room.competitors() == 0 { room.phase = Phase::Waiting; continue; }
            room.phase = Phase::Launching;
            launches.push(Launch {
                code: code.clone(),
                mode: room.settings.mode.clone(),
                difficulty: room.settings.difficulty,
                series: room.settings.series,
                humans: room.humans.iter().map(|&(id, _)| id)
                    .filter(|id| room.seats.as_ref().is_none_or(|s| s.slot(&id.to_string()).is_some())).collect(),
                bots: room.bots,
                competitors: room.competitors(),
                manifest: room.seats.as_ref().map(|seats| seats.issue(|member| {
                    if let Some(n) = member.strip_prefix("bot-") {
                        return format!("Bot {:02}", n.parse::<usize>().expect("bot number"));
                    }
                    let id: u64 = member.parse().expect("control peer id");
                    room.humans.iter().find(|(m,_)| *m == id).expect("reserved human").1.clone()
                })),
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
    fn only_host_can_choose_series_and_each_launch_carries_its_own_plan() {
        for (games, finals) in [(1, false), (2, false), (10, false), (6, true), (10, true)] {
            let mut r = Rooms::default();
            let code = create(&mut r, 1);
            r.command(2, &join(&code)).unwrap();
            let plan = json!({"games":games, "finals":finals});
            let command = json!({"type":"settings","mode":"esports","target":2,"series":plan});
            assert_eq!(r.command(2, &command.to_string()).unwrap_err(), "Only the host can do that");
            assert!(view(&r, 2)["series"].is_null());
            r.command(1, &command.to_string()).unwrap();
            assert_eq!(view(&r, 2)["effectiveSeries"], plan);
            r.command(1, START).unwrap();
            assert_eq!(r.tick(Instant::now())[0].series, Some(RoomSeries { games, finals }));
        }
    }

    #[test]
    fn bad_plans_are_rejected_on_create_and_update_without_mutating_room() {
        let mut r = Rooms::default();
        create(&mut r, 1);
        let before = view(&r, 1);
        for (mode, plan) in [
            ("esports", json!({"games":0,"finals":false})),
            ("esports", json!({"games":11,"finals":false})),
            ("esports", json!({"games":5,"finals":true})),
            ("esports", json!({"games":11,"finals":true})),
            ("esports", json!({"games":2.5,"finals":false})),
            ("esports", json!({"games":3,"final":true})),
            ("classic", json!({"games":1,"finals":false})),
        ] {
            for (id, action) in [(2, "create"), (1, "settings")] {
                let cmd = json!({"type":action,"mode":mode,"target":1,"series":plan});
                assert!(r.command(id, &cmd.to_string()).is_err(), "{cmd}");
            }
            assert!(r.snapshot(2).is_none());
            assert_eq!(view(&r, 1), before);
        }
    }

    #[test]
    fn changing_mode_discards_tournament_settings() {
        let mut r = Rooms::default();
        r.command(1, r#"{"type":"create","mode":"esports","target":48,"series":{"games":8,"finals":true}}"#).unwrap();
        r.command(1, AUTO).unwrap();
        assert!(view(&r, 1)["series"].is_null());
        assert!(view(&r, 1)["effectiveSeries"].is_null());
        r.command(1, r#"{"type":"settings","mode":"esports","target":1}"#).unwrap();
        assert!(view(&r, 1)["series"].is_null());
        assert_eq!(view(&r, 1)["effectiveSeries"], json!(RoomSeries::inherited()));
        r.command(1, START).unwrap();
        assert_eq!(r.tick(Instant::now())[0].series, None);
    }

    #[test]
    fn omitted_difficulty_defaults_to_medium_and_invalid_values_are_rejected() {
        let mut r = Rooms::default();
        create(&mut r, 1);
        assert_eq!(view(&r, 1)["difficulty"], "medium");
        let invalid = r#"{"type":"settings","mode":"classic","target":1,"difficulty":"expert"}"#;
        assert!(r.command(1, invalid).is_err());
        r.command(1, START).unwrap();
        assert_eq!(r.tick(Instant::now())[0].difficulty, Difficulty::Medium);
    }

    #[test]
    fn only_host_can_set_difficulty_for_room_and_launch() {
        for difficulty in ["easy", "medium", "hard", "mixed"] {
            let mut r = Rooms::default();
            let code = create(&mut r, 1);
            r.command(2, &join(&code)).unwrap();
            let settings = json!({
                "type": "settings", "mode": "classic", "target": 3, "difficulty": difficulty
            }).to_string();
            assert_eq!(r.command(2, &settings).unwrap_err(), "Only the host can do that");
            assert_eq!(view(&r, 1)["difficulty"], "medium");
            r.command(1, &settings).unwrap();
            r.command(1, BOT).unwrap();
            assert_eq!(view(&r, 2)["difficulty"], difficulty);
            r.command(1, START).unwrap();
            assert_eq!(r.tick(Instant::now())[0].difficulty.as_str(), difficulty);
        }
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
