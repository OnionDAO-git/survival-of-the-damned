#!/usr/bin/env bash
# Run N headless bots against a server (default: 4 bots -> ws://127.0.0.1:5001).
#   scripts/bots.sh [N] [SERVER_URL] [easy|medium|hard|mixed]
#   SOTD_SERVER=ws://127.0.0.1:5001 scripts/bots.sh 8
set -euo pipefail
source "$(dirname "$0")/lib.sh"

COUNT="${1:-4}"
SERVER="${2:-${SOTD_SERVER:-ws://127.0.0.1:${SOTD_PORT:-5001}}}"
DIFFICULTY="${3:-medium}"

(cd "$ROOT" && cargo build -p sotd-bot)
exec "$BOT_BIN" --count "$COUNT" --server "$SERVER" --difficulty "$DIFFICULTY"
