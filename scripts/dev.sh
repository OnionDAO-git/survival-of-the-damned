#!/usr/bin/env bash
# Run the game server + `trunk serve` together; Ctrl-C stops both.
#   scripts/dev.sh                    # server on :5001 (SOTD_MIN_PLAYERS=1), client on http://localhost:3500
#   SOTD_MIN_PLAYERS=4 scripts/dev.sh # any SOTD_* env var is passed through to the server
#   scripts/dev.sh --release          # extra args go to `trunk watch`
#   TRUNK_PORT=3600 scripts/dev.sh    # serve the client (caddy TLS) on another port
# The browser reaches the server same-origin via the caddy /ws proxy: https://<ts-host>:PORT/ws -> 127.0.0.1:5001.
set -euo pipefail
source "$(dirname "$0")/lib.sh"

# Preview rule: the frontend is always served on the Tailscale IP only (never wildcard/LAN),
# with TLS so secure-context features (WebGPU, pointer lock) work tailnet-wide.
ts="$(command -v tailscale || echo /Applications/Tailscale.app/Contents/MacOS/Tailscale)"
if [[ ! -x "$ts" ]] && ! command -v tailscale >/dev/null 2>&1; then
    echo "error: tailscale CLI not found; refusing to serve on anything but the tailnet" >&2
    exit 1
fi
TS_IP="$("$ts" ip -4 2>/dev/null | head -1)"
if [[ -z "$TS_IP" ]]; then
    echo "error: could not resolve Tailscale IPv4; refusing to serve" >&2
    exit 1
fi
TLS_CERT="${TRUNK_TLS_CERT:-/tmp/trunk-tls/cert.pem}"
TLS_KEY="${TRUNK_TLS_KEY:-/tmp/trunk-tls/key-pkcs8.pem}"
for f in "$TLS_CERT" "$TLS_KEY"; do
    [[ -r "$f" ]] || { echo "error: TLS file $f missing (override with TRUNK_TLS_CERT/TRUNK_TLS_KEY)" >&2; exit 1; }
done

export SOTD_MIN_PLAYERS="${SOTD_MIN_PLAYERS:-1}"
export SOTD_PORT="${SOTD_PORT:-5001}"
# The game server backend is private: loopback only in dev, reached through the /ws proxy.
export SOTD_BIND_IP="${SOTD_BIND_IP:-127.0.0.1}"
# caddy terminates TLS in front of the backend, so browsers speak wss and the wasm netcode
# client encrypts packets; the server must expect that.
export SOTD_TLS_PROXY="${SOTD_TLS_PROXY:-1}"
TRUNK_PORT="${TRUNK_PORT:-3500}"
if port_in_use "$SOTD_PORT"; then echo "error: port $SOTD_PORT already in use" >&2; exit 1; fi
if (exec 3<>"/dev/tcp/$TS_IP/$TRUNK_PORT") 2>/dev/null; then echo "error: port $TRUNK_PORT on $TS_IP already in use (set TRUNK_PORT)" >&2; exit 1; fi

echo "==> building sotd-server and its sibling sotd-bot worker"
(cd "$ROOT" && cargo build -p sotd-server -p sotd-bot)

SERVER_PID="" TRUNK_PID="" CADDY_PID=""
cleanup() {
    trap - EXIT INT TERM
    echo; echo "==> stopping"
    [[ -n "$CADDY_PID" ]] && kill_tree "$CADDY_PID" TERM
    [[ -n "$TRUNK_PID" ]] && kill_tree "$TRUNK_PID" TERM
    [[ -n "$SERVER_PID" ]] && kill_tree "$SERVER_PID" TERM
    wait 2>/dev/null || true
}
trap cleanup EXIT
trap 'cleanup; exit 130' INT TERM

echo "==> sotd-server on :$SOTD_PORT (SOTD_MIN_PLAYERS=$SOTD_MIN_PLAYERS)"
"$SERVER_BIN" &
SERVER_PID=$!

# trunk 0.22 can't load the tailnet EC key, so Caddy terminates TLS on the tailscale IP and
# serves the trunk-built dist; `trunk watch` rebuilds the client on changes (no serving).
CADDY="$(command -v caddy || true)"
if [[ -z "$CADDY" ]]; then
    echo "error: caddy not found (brew install caddy); trunk can't use the tailnet EC key" >&2
    exit 1
fi
SITE_ROOT="/tmp/sotd-playable-dist"
# extract --dist value if provided; otherwise append the default so watch output matches the caddy root
prev=""
for a in "$@"; do
    if [[ "$prev" == "--dist" ]]; then SITE_ROOT="$a"; fi
    prev="$a"
done
trunk_args=()
prev=""
for a in "$@"; do
    if [[ "$prev" == "--dist" ]]; then prev=""; continue; fi
    if [[ "$a" == "--dist" ]]; then prev="$a"; continue; fi
    trunk_args+=("$a")
    prev=""
done
echo "==> trunk watch (client build) + caddy https://$TS_IP:$TRUNK_PORT (tailscale-only, TLS)"
(cd "$ROOT" && exec trunk watch --dist "$SITE_ROOT" ${trunk_args[@]+"${trunk_args[@]}"}) &
TRUNK_PID=$!

CADDY_PID=""
PREVIEW_HOST="$TS_IP" TRUNK_PORT="$TRUNK_PORT" TLS_CERT="$TLS_CERT" TLS_KEY="$TLS_KEY" SITE_ROOT="$SITE_ROOT" GAME_SERVER_URL="http://127.0.0.1:$SOTD_PORT" \
    "$CADDY" run --config "$ROOT/deploy/Caddyfile.preview" --adapter caddyfile &
CADDY_PID=$!

# Exit (and clean up the other one) as soon as either process dies.
while kill -0 "$SERVER_PID" 2>/dev/null && kill -0 "$TRUNK_PID" 2>/dev/null && kill -0 "$CADDY_PID" 2>/dev/null; do
    sleep 1
done
echo "==> a process exited" >&2
exit 1
