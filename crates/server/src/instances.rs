//! Private match processes, owned exclusively by the room launch actor.

use std::{
    env,
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    path::PathBuf,
    process::{Child, Command},
    thread,
    time::{Duration, Instant},
};

const MAX_MATCHES: usize = 8;
const MAX_BOTS: usize = 64;
const STANDARD_LIFETIME: Duration = Duration::from_secs(90 * 60);
// Private workers always run the competitive clock at 1x. Mirror endgame's
// 740s regulation + 60s overtime and series::intermission's 16s break.
const GAME_CAP_SECS: u64 = 740 + 60;
const INTERMISSION_SECS: u64 = 16;
const LAUNCH_BUFFER_SECS: u64 = 5 * 60; // admissions, countdown, final results and tick slack
const START_TIMEOUT: Duration = Duration::from_secs(2);
const POLL_INTERVAL: Duration = Duration::from_millis(25);

#[derive(Default)]
pub(crate) struct Instances {
    active: Vec<Instance>,
}

struct Instance {
    port: u16,
    started: Instant,
    lifetime: Duration,
    worker: Child,
    bots: Option<Child>,
    bot_count: usize,
}

fn worker_lifetime(games: u32, draft_secs: u8) -> Duration {
    // Single, non-Circuit and legacy out-of-range environment configurations
    // keep their existing limit. Never multiply by an unbounded env value.
    if !(2..=10).contains(&games) {
        return STANDARD_LIFETIME;
    }
    let n = u64::from(games);
    Duration::from_secs(LAUNCH_BUFFER_SECS + n * (GAME_CAP_SECS + u64::from(draft_secs.clamp(1, 60)))
        + (n - 1) * INTERMISSION_SECS)
}

fn configure_series(command: &mut Command, mode: &str, series: Option<crate::rooms::RoomSeries>) -> Duration {
    if mode != "esports" {
        return STANDARD_LIFETIME;
    }
    if let Some(series) = series {
        command.env("SOTD_SERIES_LENGTH", series.games.to_string())
            .env("SOTD_SERIES_FINALS", if series.finals { "1" } else { "0" });
    }
    let plan = series.unwrap_or_else(crate::rooms::RoomSeries::inherited);
    worker_lifetime(plan.games, crate::env_var("SOTD_DRAFT_SECONDS", 60u8))
}

impl Instances {
    pub fn launch(&mut self, launch: &crate::rooms::Launch) -> Result<u16, String> {
        if self.active.len() >= MAX_MATCHES {
            return Err("Private match limit reached".into());
        }
        let used: usize = self.active.iter().map(|i| i.bot_count).sum();
        if launch.bots > MAX_BOTS - used {
            return Err("Private bot limit reached".into());
        }

        let exe = env::current_exe().map_err(|e| format!("Cannot locate server: {e}"))?;
        let reservation = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .map_err(|e| format!("Cannot reserve private port: {e}"))?;
        let addr = reservation
            .local_addr()
            .map_err(|e| format!("Cannot determine private port: {e}"))?;
        let port = addr.port();
        // Don't reuse an exited worker's port until reap has reported it for revocation.
        if self.active.iter().any(|i| i.port == port) {
            return Err("Private port pending cleanup; retry launch".into());
        }

        // Inherit SOTD_TLS_PROXY: the public proxy terminates TLS for private games too.
        let mut command = Command::new(&exe);
        let lifetime = configure_series(&mut command, &launch.mode, launch.series);
        command
            .env_remove("SOTD_ROOM_MANIFEST")
            .env_remove("SOTD_BOT_ROOM_CLAIMS")
            .env("SOTD_WORKER", "1")
            .env("SOTD_PRIVATE", "1")
            .env("SOTD_GAME_MODE", &launch.mode)
            .env("SOTD_PORT", port.to_string())
            .env("SOTD_BIND_IP", "127.0.0.1")
            .env("SOTD_MIN_PLAYERS", launch.competitors.to_string())
            .env("SOTD_LOBBY_COUNTDOWN", "4")
            .env("SOTD_ZONE_SPEED", "1")
            .env("TOKIO_WORKER_THREADS", "1");
        if let Some(manifest) = &launch.manifest {
            command.env("SOTD_ROOM_MANIFEST", serde_json::to_string(manifest).expect("serialize roster"));
        }
        drop(reservation);
        let worker = command.spawn().map_err(|e| format!("Cannot start worker: {e}"))?;
        // Install cleanup before any further fallible operation.
        let mut instance = Instance {
            port,
            started: Instant::now(),
            lifetime,
            worker,
            bots: None,
            bot_count: launch.bots,
        };
        instance.wait_for_bind(addr)?;

        if launch.bots > 0 {
            let bin = env::var_os("SOTD_BOT_BIN")
                .map(PathBuf::from)
                .unwrap_or_else(|| exe.with_file_name(format!("sotd-bot{}", env::consts::EXE_SUFFIX)));
            let tls = env::var_os("SOTD_TLS_PROXY").unwrap_or_else(|| "0".into());
            let mut bot_command = Command::new(bin);
            bot_command
                .env_remove("SOTD_ROOM_MANIFEST")
                .env_remove("SOTD_BOT_ROOM_CLAIMS")
                .env_remove("SOTD_CASTER_TOKEN") // Seat-specific bots must not inherit the organizer credential.
                .arg("--count")
                .arg(launch.bots.to_string())
                .arg("--difficulty")
                .arg(launch.difficulty.as_str())
                .arg("--server")
                .arg(format!("ws://{addr}"))
                .env("SOTD_BOT_TLS_PROXY", tls)
                .env("TOKIO_WORKER_THREADS", "1");
            if launch.mode == "esports" {
                bot_command.arg("--squads").arg("16");
                let manifest = launch.manifest.as_ref().ok_or("Missing private roster")?;
                let keys: Vec<_> = (1..=launch.bots).map(|n| manifest.for_member(&format!("bot-{n}"))
                    .map(|(key,_)| key).ok_or("Missing bot reservation")).collect::<Result<_,_>>()?;
                bot_command.env("SOTD_BOT_ROOM_CLAIMS", keys.join(","));
            }
            let bots = bot_command.spawn().map_err(|e| format!("Cannot start bots: {e}"))?;
            instance.bots = Some(bots);
        }
        self.active.push(instance);
        Ok(port)
    }

    pub fn reap(&mut self) -> Vec<u16> {
        let mut finished = Vec::new();
        self.active.retain_mut(|instance| {
            if instance.started.elapsed() >= instance.lifetime
                || !matches!(instance.worker.try_wait(), Ok(None))
            {
                finished.push(instance.port);
                return false;
            }
            // A crashed bot client should not remain a zombie during a live game.
            if let Some(bots) = &mut instance.bots
                && matches!(bots.try_wait(), Ok(Some(_)))
            {
                instance.bots = None;
                instance.bot_count = 0;
            }
            true
        });
        finished
    }
}

impl Instance {
    fn wait_for_bind(&mut self, addr: SocketAddr) -> Result<(), String> {
        while self.started.elapsed() < START_TIMEOUT {
            let ready = TcpStream::connect_timeout(&addr, POLL_INTERVAL).is_ok();
            if let Some(status) = self.worker.try_wait().map_err(|e| format!("Worker status: {e}"))? {
                return Err(format!("Worker exited during startup: {status}"));
            }
            if ready {
                return Ok(());
            }
            thread::sleep(POLL_INTERVAL);
        }
        Err("Private worker startup timed out".into())
    }
}

// Covers launch rollback, reap and dropping the entire Instances collection.
impl Drop for Instance {
    fn drop(&mut self) {
        for child in self.bots.iter_mut().chain([&mut self.worker]) {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rooms::RoomSeries;

    #[test]
    fn worker_lifetime_covers_scheduled_rounds_but_is_always_bounded() {
        assert_eq!(worker_lifetime(2, 30).as_secs(), 300 + 2 * (30 + 800) + 16);
        assert_eq!(worker_lifetime(6, 60).as_secs(), 5540);
        assert_eq!(worker_lifetime(10, 255).as_secs(), 9044);
        for games in [0, 1, 11, u32::MAX] {
            assert_eq!(worker_lifetime(games, 60), STANDARD_LIFETIME);
        }
    }

    #[test]
    fn worker_overrides_both_series_vars_only_for_explicit_circuit_plan() {
        for (mode, plan) in [
            ("classic", None), ("esports", None),
            ("esports", Some(RoomSeries { games: 1, finals: false })),
            ("esports", Some(RoomSeries { games: 8, finals: true })),
        ] {
            let mut command = Command::new("unused");
            let lifetime = configure_series(&mut command, mode, plan);
            let vars: std::collections::HashMap<_,_> = command.get_envs()
                .map(|(k,v)| (k.to_str().unwrap(), v.unwrap().to_str().unwrap())).collect();
            if let Some(plan) = plan {
                assert_eq!(vars["SOTD_SERIES_LENGTH"], plan.games.to_string());
                assert_eq!(vars["SOTD_SERIES_FINALS"], if plan.finals { "1" } else { "0" });
            } else {
                assert!(vars.is_empty());
            }
            if mode != "esports" {
                assert_eq!(lifetime, STANDARD_LIFETIME);
            }
        }
    }
}
