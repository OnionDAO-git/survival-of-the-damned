#!/usr/bin/env bash
# Open the broadcaster/caster view for the local Tailscale preview.
# Usage: scripts/watch.sh [port]   (default 3510, matching the project preview)
set -euo pipefail
port="${1:-3510}"
ts="$(command -v tailscale || echo /Applications/Tailscale.app/Contents/MacOS/Tailscale)"
host="$("$ts" status --json 2>/dev/null | python3 -c 'import json,sys; print(json.load(sys.stdin).get("Self",{}).get("DNSName","").rstrip("."))' 2>/dev/null || true)"
if [[ -z "$host" ]]; then
    host="ultralight-gym.tail5dda0c.ts.net"
fi
url="https://$host:$port/?broadcast=1"
echo "broadcast caster view: $url"
if command -v open >/dev/null 2>&1; then
    open "$url"
fi
