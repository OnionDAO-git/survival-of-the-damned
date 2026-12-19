# Shared helpers for scripts/*.sh (source, don't execute).
# shellcheck shell=bash

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/target}"
BIN_DIR="$TARGET_DIR/debug"
# Override to run prebuilt binaries (e.g. release builds).
SERVER_BIN="${SOTD_SERVER_BIN:-$BIN_DIR/sotd-server}"
BOT_BIN="${SOTD_BOT_BIN:-$BIN_DIR/sotd-bot}"

# Build the native headless binaries (dev profile; deps are opt-level 3 per Cargo.toml).
build_native() {
    (cd "$ROOT" && cargo build -p sotd-server -p sotd-bot "$@")
}

# Kill a process and all of its descendants (depth-first). Usage: kill_tree <pid> [signal]
kill_tree() {
    local pid="$1" sig="${2:-TERM}" child
    for child in $(pgrep -P "$pid" 2>/dev/null); do
        kill_tree "$child" "$sig"
    done
    kill "-$sig" "$pid" 2>/dev/null || true
}

# Wait until something listens on 127.0.0.1:<port> (or the given pid dies). Usage: wait_port <port> <pid> [secs]
wait_port() {
    local port="$1" pid="$2" secs="${3:-60}" i
    for ((i = 0; i < secs * 10; i++)); do
        if (exec 3<>"/dev/tcp/127.0.0.1/$port") 2>/dev/null; then return 0; fi
        kill -0 "$pid" 2>/dev/null || return 1
        sleep 0.1
    done
    return 1
}

port_in_use() {
    (exec 3<>"/dev/tcp/127.0.0.1/$1") 2>/dev/null
}
