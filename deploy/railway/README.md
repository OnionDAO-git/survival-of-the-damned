# Railway deployment (prepared, not applied)

Two services from this repo, both built from Dockerfiles at the repo root:

| Service | Dockerfile | Networking | Key variables |
|---|---|---|---|
| `sotd-server` | `Dockerfile.server` | private only (no public domain needed) | `RAILWAY_DOCKERFILE_PATH=Dockerfile.server`, `PORT=5001`, `SOTD_MIN_PLAYERS=2` (+ optional `SOTD_SEED`, `SOTD_LOBBY_COUNTDOWN`, `SOTD_ZONE_SPEED`, `RUST_LOG`) |
| `sotd-web` | `Dockerfile.web` | public domain (HTTPS at Railway's edge) | `RAILWAY_DOCKERFILE_PATH=Dockerfile.web`, `GAME_SERVER_URL=http://${{sotd-server.RAILWAY_PRIVATE_DOMAIN}}:${{sotd-server.PORT}}` |

Traffic: browser → `https://<web domain>/` (static wasm client) and
`wss://<web domain>/ws?creq=…` → Caddy in `sotd-web` → `ws://sotd-server.railway.internal:5001/ws?creq=…`
over the private network. The game server is never exposed publicly, and the browser always
uses the same-origin URL, so no CORS/mixed-content/cert issues.

Notes
- `sotd-server` must run as **one replica**: each process is one authoritative match.
- Health check for `sotd-web`: `GET /healthz` (200 `ok`). `sotd-server` has no HTTP endpoint, so
  don't configure an HTTP health check for it.
- Private networking: Railway environments created before Oct 2025 have an IPv6-only private
  network. `sotd-server` currently binds `0.0.0.0` (IPv4). If `/ws` gets 502s on such an
  environment, the server must bind `[::]` (dual-stack) instead.
- `railway.json` / `railway.toml` (legacy Config as Code) are deprecated (stop being read
  2026-12-01), so none are provided. `railway.ts` here is a draft of the newer IaC
  (`.railway/railway.ts`); to use it: copy it to `.railway/railway.ts`, `npm install railway`,
  set the GitHub repo, then `railway config plan` (review) and only then `railway config apply`.
  Alternatively create the two services in the dashboard with the variables above.
