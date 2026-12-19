#!/usr/bin/env bash
# Run a local Crownfall Circuit esports server plus the Tailscale-only web preview.
# Usage: scripts/esports.sh [trunk args]
# Useful overrides:
#   SOTD_MIN_PLAYERS=12 scripts/esports.sh   # smaller scrim while testing
#   SOTD_ZONE_SPEED=4 scripts/esports.sh     # accelerated objective/zone validation
set -euo pipefail
export SOTD_GAME_MODE=esports
export SOTD_MIN_PLAYERS="${SOTD_MIN_PLAYERS:-48}"
export SOTD_LOBBY_COUNTDOWN="${SOTD_LOBBY_COUNTDOWN:-20}"
exec "$(dirname "$0")/dev.sh" "$@"
