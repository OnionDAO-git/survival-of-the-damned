# Survival of the Damned — agent notes

## Parallel work

For every task, use as many SWE 2.1 subagents as there are independent workstreams.
Launch them concurrently with disjoint file ownership, then integrate and verify
their results. Prefer SWE 2.1 wherever model selection is available; otherwise use
the available parallel agent profiles. Keep dependent steps sequential.

Multiplayer top-down battle royale. Rust 2024 + Bevy 0.20.1, networking via bevy_replicon +
renet2 netcode over **WebSockets**. Toolchain: stable Rust 1.97 (`wasm32-unknown-unknown`
target installed), trunk 0.22.

## Workspace layout

| Path | Crate | What |
|---|---|---|
| `.` (`src/`, `index.html`, `Trunk.toml`) | `survival-of-the-damned` | Game client. Primary target is the browser (wasm32 + WebGPU via trunk); also runs natively for dev. |
| `crates/server` | `sotd-server` | Headless authoritative server; listens on `ws://$SOTD_BIND_IP:$SOTD_PORT` (bind default 127.0.0.1, port default 5001). |
| `crates/bot` | `sotd-bot` | Headless bot clients for load/e2e testing. |
| `crates/shared` | `sotd-shared` | Protocol, map gen, movement/combat/zone rules shared by all of the above. |
| `deploy/` | — | `Caddyfile` for the web image, `railway/` deployment notes + IaC draft. |
| `scripts/` | — | Dev helpers (below). |
| `tools/e2e/` | — | Browser (node) smoke tests; see `tools/e2e/run.sh`. |
| `Dockerfile.server`, `Dockerfile.web` | — | Production images. |

## Build / test / verify

```sh
cargo test -p sotd-shared                          # unit tests for shared game rules
cargo check --target wasm32-unknown-unknown        # client compiles for the browser
cargo build -p sotd-server -p sotd-bot             # native headless binaries
scripts/e2e-bots.sh                                # fast bot-only match; PASS needs match start + winner
```

Never build the root crate natively without need: it pulls in the full Bevy desktop stack.
When several agents share the checkout, use a private target dir to avoid cargo lock
contention, e.g. `CARGO_TARGET_DIR=/tmp/<you>-target cargo build ...` (the scripts honor it).

## Run

```sh
scripts/dev.sh              # sotd-server (SOTD_MIN_PLAYERS=1) + `trunk serve` on http://localhost:3500; Ctrl-C stops both
scripts/bots.sh 4           # 4 bots -> ws://127.0.0.1:5001 (2nd arg / $SOTD_SERVER overrides the URL)
scripts/e2e-bots.sh         # server on :5101 (E2E_PORT), 6 bots, ≤90 s; logs: /tmp/sotd-e2e-server.log, /tmp/sotd-e2e-bots.log
cargo run -p sotd-server    # server alone
trunk serve                 # client alone (http://0.0.0.0:3500)
```

`trunk serve` proxies `ws://<page host>:3500/ws` → `ws://127.0.0.1:5001/` (see `Trunk.toml`), so
the browser can always use the same-origin URL `ws(s)://<page host>/ws`. In production the
web container's Caddy does the same (`/ws*` → `$GAME_SERVER_URL`).

## Preview rule: Tailscale-only, always

The live spectator preview is ALWAYS bound to the machine's Tailscale IPv4 — never wildcard
or LAN. `scripts/dev.sh` resolves the IP with the tailscale CLI and **fails closed** if it
can't; the game server backend binds loopback only (`SOTD_BIND_IP=127.0.0.1`) and is reached
exclusively through caddy's same-origin `/ws` proxy (containers set `SOTD_BIND_IP=0.0.0.0` via
`Dockerfile.server`). TLS is terminated by **caddy** (`deploy/Caddyfile.preview`) with the tailnet
cert — trunk 0.22 can't read the tailnet EC key, so caddy serves the `trunk watch`-built dist and
proxies `/ws` to the backend — making the preview a secure context everywhere on the tailnet.
Because browsers then connect with `wss://`, the wasm netcode client encrypts its packets and the
server runs with `SOTD_TLS_PROXY=1` (set by `scripts/dev.sh`) so it expects them; native bots must
likewise use the `wss://` preview URL rather than direct loopback `ws://`.

Preview URL: **https://ultralight-gym.tail5dda0c.ts.net:3510/** (spectator view of the
continuous bot matches).

Launch (leave running for the persistent preview):

```sh
SOTD_PREVIEW=1 TRUNK_PORT=3510 SOTD_MIN_PLAYERS=4 SOTD_LOBBY_COUNTDOWN=5 SOTD_ZONE_SPEED=5 \
    scripts/dev.sh --dist /tmp/sotd-playable-dist          # tailscale-only TLS trunk + game server
target/debug/sotd-bot --count 8 --server wss://ultralight-gym.tail5dda0c.ts.net:3510/ws  # 8 bots, continuous matches
```

`SOTD_PREVIEW=1` is a compile-time flag for the wasm client: it makes the root URL default to
spectator mode (`?spectate=1` behavior) so anyone opening the preview watches instead of joining.
Cert paths override with `TRUNK_TLS_CERT`/`TRUNK_TLS_KEY` (default `/tmp/trunk-tls/`).

## Configuration

Server env (`crates/server/src/main.rs`):
- `SOTD_PORT` (5001) — the Docker image maps Railway's `$PORT` onto it.
- `SOTD_MIN_PLAYERS` (2) — players needed to start the lobby countdown.
- `SOTD_LOBBY_COUNTDOWN` (20 s), `SOTD_ZONE_SPEED` (1.0 multiplier), `SOTD_SEED` (random) — map seed.
- `SOTD_CASTER_TOKEN` (unset = open practice feed) — esports watch-only credential.
  See [competitive visibility and private caster entry](design/COMPETITIVE_VISIBILITY.md) for format, setup, and relay limitations.
- `RUST_LOG` — standard Bevy/tracing filter.
- `SOTD_MATCH_AUDIT_DIR` — optional persistent directory for per-match esports JSONL records.
  See the [Crownfall endgame and audit rules](design/CROWNFALL_ENDGAME.md) for the 12:20
  regulation clock, contested-only overtime, 13:20 hard cap, and placement tiebreaks.

Client, web (URL query, `src/common.rs`): `?server=ws://host:5001` (game server URL),
`?name=Bob` (player name), `?offline=1` (local sandbox, no networking).

Client, native env: `SOTD_SERVER`, `SOTD_NAME`, `SOTD_OFFLINE=1`,
`SOTD_SCREENSHOT=/tmp/shot.png` (save a screenshot then exit) with `SOTD_SCREENSHOT_AFTER=6` (seconds).
Other `SOTD_*` dev aids (HUD demo, render debug camera, autoplay, sfx dump) are documented at
their use sites in `src/` (`rg 'SOTD_' src`).

Bot CLI: `sotd-bot --count N --server ws://127.0.0.1:5001`.

## Networking facts (renet2 WebSocket transport)

- The client opens a single `GET <url-path>?creq=<urlencoded netcode connection request>` with
  `Upgrade: websocket`; no separate HTTP token request. Proxies must keep the query string.
- The server ignores the path and Host header (tungstenite accepts any path), so `/ws` behind a
  proxy works. `ServerAuthentication::Unsecure` skips the netcode host-list check, so the
  address in the client's token doesn't have to match the server's bind address.
- After the upgrade, an idle socket is dropped after 5 s; proxies need long/no read timeouts.

## Preview server convention

- Host design/character/armory preview pages on port **3600** by default, bound to loopback:
  `python3 -m http.server 3600 --bind 127.0.0.1 --directory design/previews`.
- Use port 3600 for future preview servers in this project unless the user explicitly says otherwise.
- For Tailscale access, expose the loopback preview with
  `/Applications/Tailscale.app/Contents/MacOS/Tailscale serve --bg --yes --https=3600 3600`;
  the tailnet URL is `https://ultralight-gym.tail5dda0c.ts.net:3600/`.

## Deploy (prepared, not deployed)

- `docker build -f Dockerfile.server -t sotd-server .` — runs `sotd-server` (also contains
  `sotd-bot`), non-root, honors `$PORT`.
- `docker build -f Dockerfile.web -t sotd-web .` — trunk `--release --cargo-profile wasm-release`
  bundle served by Caddy on `$PORT` (default 8080); `GAME_SERVER_URL` = upstream game server.
- Railway: see `deploy/railway/README.md`.
