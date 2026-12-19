# Lobbies

Open `/` for the menu. In a client built with `SOTD_PREVIEW=1`, `/` opens the
spectator view instead; use `/?menu=1` for the menu. Choose **Quick Play** to
join the public game or **Spectate** to watch it.

## Play a private match

Create a lobby and share its six-character invite code. Friends can enter the
code in the menu or open `/?room=CODE` with `CODE` replaced by the invite code.

The leader chooses a mode and a target of **1–32 players**, including bots.
With auto-start enabled, reaching the target starts a **5-second countdown**.
The target is a start threshold, not a cap: more players can join during the countdown. The leader
can also force a start with the current roster, even solo. If the leader
disconnects, another player takes over.

| Mode | Rules |
| --- | --- |
| Classic | Start with a pistol. The zone shrinks at normal speed. |
| Blitz | Start with a carbine. The zone shrinks at 3× speed. |
| Snipers Only | Only sniper rifles are available. |

Each lobby runs one match, isolated from public play and other lobbies.
After the match, players return to the menu.

## Run and deploy

Build the browser client, server, and bot from the same revision. Keep
`sotd-bot` beside `sotd-server` so the server can launch bots. For a manual
build, run `cargo build -p sotd-server -p sotd-bot` and `trunk build`.
Avoid a bare `cargo build` at the root: it builds the native desktop client.
In a shared checkout, export a private absolute `CARGO_TARGET_DIR` before
building and running scripts; native debug binaries then live in
`$CARGO_TARGET_DIR/debug`, not `target/debug`.

For development, `scripts/dev.sh` builds both native binaries and watches the
browser client. It requires Tailscale, Caddy, and a tailnet TLS certificate
and key. Caddy serves HTTPS on the Tailscale IP only (default port 3500);
the backend stays on loopback.

Use **one server instance** and one public port. Proxy WebSocket upgrades
with the full path and query string intact:

| Path | Purpose |
| --- | --- |
| `/ws` | Public Quick Play and spectating |
| `/ws/rooms` | Lobby control |
| `/ws/play/<ticket>` | Connection to the assigned private match |

Private match workers listen on loopback only. The server supports up to
8 concurrent private matches and 64 bots total. Lobby state lives in memory;
restarting the server clears it.
