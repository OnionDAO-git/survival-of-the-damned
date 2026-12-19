#!/usr/bin/env bash
# Survival of the Damned - browser smoke test orchestrator.
#
# Usage (from anywhere):
#   tools/e2e/run.sh              # offline sandbox run (?offline=1)
#   tools/e2e/run.sh --online     # + sotd-server and 3 bots, client joins ws://127.0.0.1:5001
#   tools/e2e/run.sh --both       # offline then online
#   Extra args after `--` go to smoke.mjs, e.g. `tools/e2e/run.sh -- --headed --settle 20`.
#
# Env:
#   E2E_WEB_PORT   web port (default 3500). If something already listens there it is REUSED
#                  as-is (http or https auto-detected) - beware it may serve a stale build.
#                  Use e.g. E2E_WEB_PORT=3510 to force a fresh `trunk serve` of the current tree.
#   E2E_SERVER_PORT  game server port (default 5001; reused if already listening).
#   E2E_BOTS       number of bots for --online (default 3).
#   E2E_BUILD_TIMEOUT  seconds to wait for trunk's first build (default 1800; Bevy wasm is slow
#                  and the shared cargo target dir is often locked by other builds).
#
# First-time setup: (cd tools/e2e && npm install && npx playwright install chromium)
# Outputs: tools/e2e/out/{console-offline.log,offline.png,offline-2.png,console-online.log,
#          online.png,trunk.log,server.log,bots.log}
# WebGPU: smoke.mjs launches Playwright Chromium headless with
#   --enable-unsafe-webgpu --use-angle=metal   (hardware Apple metal-3 adapter on macOS).
#   Headless never gets pointer lock (the run still passes, with warnings); pass `-- --headed`
#   for the full mouse-look/fire interaction (opens a visible Chromium window).
# Every process this script starts is killed on exit (process-group kill).
set -euo pipefail
set -m # background jobs get their own process group so we can kill whole trees

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
OUT="$HERE/out"
mkdir -p "$OUT"

WEB_PORT="${E2E_WEB_PORT:-3500}"
SERVER_PORT="${E2E_SERVER_PORT:-5001}"
BOTS="${E2E_BOTS:-3}"
BUILD_TIMEOUT="${E2E_BUILD_TIMEOUT:-1800}"

MODES=(offline)
SMOKE_ARGS=()
while [[ $# -gt 0 ]]; do
  case "$1" in
    --online) MODES=(online) ;;
    --both) MODES=(offline online) ;;
    --) shift; SMOKE_ARGS=("$@"); break ;;
    -h|--help) sed -n '2,24p' "$0"; exit 0 ;;
    *) echo "unknown arg: $1" >&2; exit 2 ;;
  esac
  shift
done

PIDS=()
log() { echo "[run.sh $(date +%H:%M:%S)] $*"; }
cleanup() {
  local code=$?
  for pid in "${PIDS[@]:-}"; do
    [[ -z "$pid" ]] && continue
    kill -TERM -- "-$pid" 2>/dev/null || kill -TERM "$pid" 2>/dev/null || true
  done
  sleep 1
  for pid in "${PIDS[@]:-}"; do
    [[ -z "$pid" ]] && continue
    kill -KILL -- "-$pid" 2>/dev/null || true
  done
  [[ ${#PIDS[@]} -gt 0 ]] && log "cleaned up pids: ${PIDS[*]}"
  exit $code
}
trap cleanup EXIT
trap 'exit 130' INT TERM

listening() { lsof -nP -iTCP:"$1" -sTCP:LISTEN >/dev/null 2>&1; }

# wait_port PORT TIMEOUT_S PID LOGFILE NAME
wait_port() {
  local port=$1 timeout=$2 pid=$3 logf=$4 name=$5 t=0
  log "waiting up to ${timeout}s for $name on :$port (log: $logf)"
  until listening "$port"; do
    if ! kill -0 "$pid" 2>/dev/null; then
      log "ERROR: $name exited before listening. Last log lines:"; tail -30 "$logf" >&2; return 1
    fi
    if (( t >= timeout )); then
      log "ERROR: timed out waiting for $name. Last log lines:"; tail -30 "$logf" >&2; return 1
    fi
    sleep 5; t=$((t + 5))
    (( t % 60 == 0 )) && log "  ...still waiting for $name (${t}s): $(tail -1 "$logf" | cut -c1-160)"
  done
  log "$name is up on :$port"
}

# ---- deps ---------------------------------------------------------------------------------
if [[ ! -d "$HERE/node_modules/playwright" ]]; then
  log "installing playwright (tools/e2e/node_modules)"
  (cd "$HERE" && npm install --no-audit --no-fund && npx playwright install chromium)
fi

# ---- web client ---------------------------------------------------------------------------
if listening "$WEB_PORT"; then
  log "reusing existing web server on :$WEB_PORT (may be a stale build!)"
else
  log "starting trunk serve on :$WEB_PORT (dist -> tools/e2e/out/dist, no watch/autoreload)"
  # Separate dist so we don't clobber dist/ used by other tools; only watch index.html so
  # concurrent edits to src/ by other developers don't trigger rebuilds/reloads mid-test.
  (cd "$ROOT" && exec trunk serve --address 127.0.0.1 --port "$WEB_PORT" \
      --dist "$OUT/dist" --no-autoreload --watch index.html) >"$OUT/trunk.log" 2>&1 &
  PIDS+=($!)
  wait_port "$WEB_PORT" "$BUILD_TIMEOUT" "$!" "$OUT/trunk.log" "trunk serve"
fi
BASE="" t=0
while [[ -z "$BASE" ]]; do  # trunk may listen before the first build has produced index.html
  if curl -fsS "http://localhost:$WEB_PORT/" 2>/dev/null | grep -q '_bg.wasm'; then
    BASE="http://localhost:$WEB_PORT"
  elif curl -kfsS "https://localhost:$WEB_PORT/" 2>/dev/null | grep -q '_bg.wasm'; then
    BASE="https://localhost:$WEB_PORT"
  elif (( t >= BUILD_TIMEOUT )); then
    log "ERROR: :$WEB_PORT never served a built index.html (http or https)"; exit 2
  else
    sleep 5; t=$((t + 5))
  fi
done
log "web base: $BASE"

# ---- game server + bots (online only) -----------------------------------------------------
start_online() {
  if listening "$SERVER_PORT"; then
    log "reusing existing game server on :$SERVER_PORT"
  else
    log "building sotd-server + sotd-bot (cargo lock waits are normal)"
    (cd "$ROOT" && cargo build -p sotd-server -p sotd-bot) >"$OUT/cargo-build.log" 2>&1 || {
      log "ERROR: cargo build failed:"; tail -40 "$OUT/cargo-build.log" >&2; exit 2; }
    log "starting sotd-server"
    (cd "$ROOT" && SOTD_PORT="$SERVER_PORT" SOTD_MIN_PLAYERS=2 SOTD_LOBBY_COUNTDOWN=5 \
        exec cargo run -q -p sotd-server) >"$OUT/server.log" 2>&1 &
    PIDS+=($!)
    wait_port "$SERVER_PORT" 600 "$!" "$OUT/server.log" "sotd-server"
  fi
  if (( BOTS > 0 )); then
    log "starting $BOTS bots"
    (cd "$ROOT" && exec cargo run -q -p sotd-bot -- --count "$BOTS" --server "ws://127.0.0.1:$SERVER_PORT") \
        >"$OUT/bots.log" 2>&1 &
    PIDS+=($!)
    sleep 3
  fi
}

# ---- run ----------------------------------------------------------------------------------
FAILED=0
for mode in "${MODES[@]}"; do
  args=(--base "$BASE")
  if [[ $mode == online ]]; then
    start_online
    args+=(--online --server "ws://127.0.0.1:$SERVER_PORT")
  fi
  log "running smoke.mjs ($mode)"
  if node "$HERE/smoke.mjs" "${args[@]}" ${SMOKE_ARGS[@]+"${SMOKE_ARGS[@]}"}; then
    log "$mode: PASS"
  else
    log "$mode: FAIL (see $OUT/console-$mode.log)"; FAILED=1
  fi
done
exit $FAILED
