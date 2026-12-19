#!/usr/bin/env bash
# Fast bot-only end-to-end match. Starts a server tuned for speed plus 6 bots, waits up to
# E2E_TIMEOUT seconds (default 90) and succeeds only if the server log shows a match start and
# a winner. Server log: /tmp/sotd-e2e-server.log, bot log: /tmp/sotd-e2e-bots.log.
#   scripts/e2e-bots.sh
#   E2E_BOTS=8 E2E_TIMEOUT=120 E2E_PORT=5101 scripts/e2e-bots.sh
# Esports variant (bots become squad-aware; everything else identical):
#   SOTD_GAME_MODE=esports scripts/e2e-bots.sh
#   SOTD_GAME_MODE=esports E2E_BOTS=48 E2E_TIMEOUT=300 scripts/e2e-bots.sh   # full lobby
#   E2E_SPECTATE=1 ...                                        # +1 watch-only bot process
set -euo pipefail
source "$(dirname "$0")/lib.sh"

PORT="${E2E_PORT:-5101}"
BOTS="${E2E_BOTS:-6}"
GAME_MODE="${SOTD_GAME_MODE:-}"
SERIES=1
if [[ "$GAME_MODE" == "esports" ]]; then
    SERIES="${SOTD_SERIES_LENGTH:-1}"
    if ! [[ "$SERIES" =~ ^[1-9][0-9]{0,8}$ ]]; then
        echo "error: SOTD_SERIES_LENGTH must be a positive match count" >&2
        exit 1
    fi
fi
if [[ -z "${E2E_TIMEOUT:-}" && "$GAME_MODE" == "esports" ]]; then
    # Relay extraction is impossible before the 120s unlock, so esports matches need longer.
    TIMEOUT=$((180 * SERIES))
else
    TIMEOUT="${E2E_TIMEOUT:-90}"
fi
SERVER_LOG="${E2E_SERVER_LOG:-/tmp/sotd-e2e-server.log}"
BOT_LOG="${E2E_BOT_LOG:-/tmp/sotd-e2e-bots.log}"
SPECTATE_LOG="${E2E_SPECTATE_LOG:-/tmp/sotd-e2e-spectate.log}"

# Server log lines (crates/server/src/main.rs):
#   "match 1 started with 6 players"     (match start)
#   "match ended, winner: Some(\"...\")"   (winner; `None` means everyone died -> not a pass)
START_RE='match [0-9]+ started with [0-9]+ players'
WINNER_RE='match ended, winner: Some\('

if port_in_use "$PORT"; then echo "error: port $PORT already in use (set E2E_PORT)" >&2; exit 1; fi

echo "==> building sotd-server + sotd-bot"
build_native

SERVER_PID="" BOTS_PID="" SPEC_PID=""
cleanup() {
    trap - EXIT INT TERM
    [[ -n "$SPEC_PID" ]] && kill_tree "$SPEC_PID" TERM
    [[ -n "$BOTS_PID" ]] && kill_tree "$BOTS_PID" TERM
    [[ -n "$SERVER_PID" ]] && kill_tree "$SERVER_PID" TERM
    wait 2>/dev/null || true
}
trap cleanup EXIT
trap 'cleanup; exit 130' INT TERM

echo "==> server on :$PORT (log: $SERVER_LOG)"
NO_COLOR=1 RUST_LOG="${RUST_LOG:-info}" SOTD_PORT="$PORT" SOTD_MIN_PLAYERS=4 SOTD_LOBBY_COUNTDOWN=3 SOTD_ZONE_SPEED="${SOTD_ZONE_SPEED:-10}" \
    SOTD_GAME_MODE="$GAME_MODE" SOTD_RELAY_UNLOCK_AT="${SOTD_RELAY_UNLOCK_AT:-8}" \
    SOTD_SEED="${SOTD_SEED:-12345}" "$SERVER_BIN" >"$SERVER_LOG" 2>&1 &
SERVER_PID=$!
if ! wait_port "$PORT" "$SERVER_PID" 30; then
    echo "FAIL: server did not start listening on :$PORT" >&2
    tail -n 40 "$SERVER_LOG" >&2
    exit 1
fi

# Esports bots must be squad-aware; classic/blitz/snipers keep the default free-for-all
# behavior byte-for-byte. Bot count stays at the (fast) default unless E2E_BOTS is set —
# pass E2E_BOTS=48 explicitly for a full Crownfall lobby.
BOT_ARGS=(--count "$BOTS" --server "ws://127.0.0.1:$PORT")
if [[ "$GAME_MODE" == "esports" ]]; then
    BOT_ARGS+=(--squads 16)
fi

echo "==> $BOTS bots (log: $BOT_LOG)"
NO_COLOR=1 "$BOT_BIN" "${BOT_ARGS[@]}" >"$BOT_LOG" 2>&1 &
BOTS_PID=$!

# Optional watch-only bot: joins as a spectator, never counts toward min_players, and stays
# connected so broadcast/spectator replication is exercised for the whole match.
if [[ "${E2E_SPECTATE:-0}" == "1" ]]; then
    echo "==> 1 spectator bot (log: $SPECTATE_LOG)"
    NO_COLOR=1 "$BOT_BIN" --count 1 --server "ws://127.0.0.1:$PORT" --spectate >"$SPECTATE_LOG" 2>&1 &
    SPEC_PID=$!
fi

result=timeout
finished() {
    if [[ "$GAME_MODE" == esports ]]; then
        grep -Eq 'draft pick: .* \(captain\)' "$SERVER_LOG" || return 1
        if (( SERIES > 1 )); then
            grep -q 'series champion:' "$SERVER_LOG" || return 1
            if [[ "${SOTD_SERIES_FINALS:-0}" != 1 ]]; then
                grep -q "series standings after match $SERIES:" "$SERVER_LOG" || return 1
            fi
        fi
    else
        ! grep -q 'draft pick:' "$SERVER_LOG" || return 1
    fi
    grep -Eq "$WINNER_RE" "$SERVER_LOG"
}
for ((t = 0; t < TIMEOUT; t++)); do
    if finished; then result=winner; break; fi
    if ! kill -0 "$SERVER_PID" 2>/dev/null; then result=server-died; break; fi
    sleep 1
done

echo "==> server log highlights:"
grep -E "connected|$START_RE|match ended|kill:|countdown|draft pick|series standings|series champion" "$SERVER_LOG" | tail -n 30 || true

if grep -Eq "$START_RE" "$SERVER_LOG" && finished; then
    echo "PASS: match started and a winner was declared (${t}s)"
    exit 0
fi
echo "FAIL: $result after ${t}s (start: $(grep -Ec "$START_RE" "$SERVER_LOG" || true), winner: $(grep -Ec "$WINNER_RE" "$SERVER_LOG" || true))" >&2
tail -n 40 "$SERVER_LOG" >&2
exit 1
