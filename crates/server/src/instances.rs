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
const MAX_LIFETIME: Duration = Duration::from_secs(90 * 60);
const START_TIMEOUT: Duration = Duration::from_secs(2);
const POLL_INTERVAL: Duration = Duration::from_millis(25);

#[derive(Default)]
pub(crate) struct Instances {
    active: Vec<Instance>,
}

struct Instance {
    port: u16,
    started: Instant,
    worker: Child,
    bots: Option<Child>,
    bot_count: usize,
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
            if instance.started.elapsed() >= MAX_LIFETIME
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
