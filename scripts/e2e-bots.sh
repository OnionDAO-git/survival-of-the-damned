#!/usr/bin/env bash
# Fast bot-only end-to-end match. Starts a server tuned for speed plus 6 bots, waits up to
# E2E_TIMEOUT seconds (default 90) and succeeds only if the server log shows a match start and
# a winner. Server log: /tmp/sotd-e2e-server.log, bot log: /tmp/sotd-e2e-bots.log.
#   scripts/e2e-bots.sh
#   E2E_BOTS=8 E2E_TIMEOUT=120 E2E_PORT=5101 scripts/e2e-bots.sh
set -euo pipefail
source "$(dirname "$0")/lib.sh"

PORT="${E2E_PORT:-5101}"
BOTS="${E2E_BOTS:-6}"
TIMEOUT="${E2E_TIMEOUT:-90}"
SERVER_LOG="${E2E_SERVER_LOG:-/tmp/sotd-e2e-server.log}"
BOT_LOG="${E2E_BOT_LOG:-/tmp/sotd-e2e-bots.log}"

# Server log lines (crates/server/src/main.rs):
#   "match 1 started with 6 players"     (match start)
#   "match ended, winner: Some(\"...\")"   (winner; `None` means everyone died -> not a pass)
START_RE='match [0-9]+ started with [0-9]+ players'
WINNER_RE='match ended, winner: Some\('

if port_in_use "$PORT"; then echo "error: port $PORT already in use (set E2E_PORT)" >&2; exit 1; fi

echo "==> building sotd-server + sotd-bot"
build_native

SERVER_PID="" BOTS_PID=""
cleanup() {
    trap - EXIT INT TERM
    [[ -n "$BOTS_PID" ]] && kill_tree "$BOTS_PID" TERM
    [[ -n "$SERVER_PID" ]] && kill_tree "$SERVER_PID" TERM
    wait 2>/dev/null || true
}
trap cleanup EXIT
trap 'cleanup; exit 130' INT TERM

echo "==> server on :$PORT (log: $SERVER_LOG)"
NO_COLOR=1 RUST_LOG="${RUST_LOG:-info}" SOTD_PORT="$PORT" SOTD_MIN_PLAYERS=4 SOTD_LOBBY_COUNTDOWN=3 SOTD_ZONE_SPEED=10 \
    SOTD_SEED="${SOTD_SEED:-12345}" "$SERVER_BIN" >"$SERVER_LOG" 2>&1 &
SERVER_PID=$!
if ! wait_port "$PORT" "$SERVER_PID" 30; then
    echo "FAIL: server did not start listening on :$PORT" >&2
    tail -n 40 "$SERVER_LOG" >&2
    exit 1
fi

echo "==> $BOTS bots (log: $BOT_LOG)"
NO_COLOR=1 "$BOT_BIN" --count "$BOTS" --server "ws://127.0.0.1:$PORT" >"$BOT_LOG" 2>&1 &
BOTS_PID=$!

result=timeout
for ((t = 0; t < TIMEOUT; t++)); do
    if grep -Eq "$WINNER_RE" "$SERVER_LOG"; then result=winner; break; fi
    if ! kill -0 "$SERVER_PID" 2>/dev/null; then result=server-died; break; fi
    sleep 1
done

echo "==> server log highlights:"
grep -E "connected|$START_RE|match ended|kill:|countdown" "$SERVER_LOG" | tail -n 30 || true

if grep -Eq "$START_RE" "$SERVER_LOG" && grep -Eq "$WINNER_RE" "$SERVER_LOG"; then
    echo "PASS: match started and a winner was declared (${t}s)"
    exit 0
fi
echo "FAIL: $result after ${t}s (start: $(grep -Ec "$START_RE" "$SERVER_LOG" || true), winner: $(grep -Ec "$WINNER_RE" "$SERVER_LOG" || true))" >&2
tail -n 40 "$SERVER_LOG" >&2
exit 1
