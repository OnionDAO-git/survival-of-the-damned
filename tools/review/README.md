# Official offline match review

Set `SOTD_GAME_MODE=esports` and set **`SOTD_MATCH_REPLAY_DIR` to a private server directory** before starting the worker. One `review-*.jsonl` per round. Unset/empty disables it; classic/blitz/snipers do not record. Use a writable persistent volume, restrict directory access to officials, monitor free space, and apply your own retention policy. New directories/files on Unix request modes `0700`/`0600`; existing directory ACLs are the operator’s responsibility. Never point this at `assets`, `dist`, previews, a web root, or a shared download folder. No route, live stream, replication, or public copying is provided. Disk failure stops recording, not the match.

After the match, an authorized official opens **`tools/review/index.html` directly from disk** (keep `review.js` beside it), then chooses the private file. The viewer works offline. Scrub or play at 1×/2×; the map, roster, zone, relay cores/ports, beacon and scores change at the recorded frame boundaries. Filter the event list, page through it, and click an entry to seek to its tick. Squad **S1** is server squad **0**. `end` confirms the file was closed normally, not its authenticity. Preserve the original on access-controlled storage. An absent or torn ending is not a final scoreboard.

**This is frame playback, not input-only re-simulation.** It displays the latest authoritative sample at or before the cursor, not every intermediate position, individual shot trajectory or original rendered scene. No map generation, current game binary, prediction, or RNG is needed. Movement rows and combat facts are review evidence, not sufficient to reconstruct the simulation. Keep using `SOTD_MATCH_AUDIT_DIR` separately for the existing adjudication JSONL (including standings and roster). Neither file replaces sign-off.

### Recording v1

Each JSON line is `{tick,kind,data}`. The match-relative fixed clock starts at 0 (30 ticks/s). File order breaks ties. Events handled between fixed updates carry the last simulation tick; a frame covers only changes already applied at its capture. Times in the viewer are elapsed fixed-tick seconds; accelerated zone/objective time appears separately. IDs and 64-bit seeds/protocol IDs are decimal strings to avoid JavaScript rounding. No join packets, claims, credentials or player display names are recorded.

| Kind | Meaning |
|---|---|
| `header` | Format/version, protocol, package version, map/match seeds, arena, generated landmark coordinates, timing/config |
| `moves` | One batch per nonempty tick: `[player_id, PlayerInput]`, sorted by numeric player ID. Only the newest accepted sequence per entrant; no rejected/stale inputs or synthesized idle steps. Input values are before carrier/utility movement modifiers. |
| `action`, `event` | Accepted discrete interactions (these have no client sequence in the protocol), validated fire with shot ordinal, effective enemy damage, deaths, and objective transitions |
| `frame` | Initial, every 15 ticks (0.5 s), and final sample: connected entrants, positions/state, health/shields, individual score, squad board, zone, beacon, relay state/positions/carrier/channel, ports |
| `flag` | Private review prompt only. No effect on points, placement, eligibility, players or broadcasts. |
| `end` | Final winner squad, or null |

**Flag interpretation:** Every fixed tick, compare opposing living players’ 3D positions. If *any* members of the same two enemy squads stay within 30 units for **more than 60 continuous simulation seconds** without effective PvP damage between the squads, flag once for that interval. Separation, death of the last nearby member, or damage in either direction resets the interval. Independently count confirmed weapon kills for each squad pair in the round. Once both directions are represented, each subsequent exchange (including the first reciprocal kill) records the directional counts in ascending squad-ID order. Review the surrounding events and frames; these conditions alone do not establish intent. They never award or penalize.

**Performance bounds:** The recorder buffers file writes and flushes per frame. At most 48 entrants yield 1,128 proximity comparisons per tick. The viewer reads 256 KiB chunks and discards movement batches after parsing. It rejects files over 512 MiB, rows over 128 Ki characters, more than 6,000 frames / 64 Mi characters of frame JSON, or over 100,000 events. Seeking uses binary search; the event list renders at most 50 entries per page. Oversize files are rejected rather than silently shown as complete.

Verification: `cargo test -p sotd-server replay::tests` and `node tools/e2e/replay-review.mjs` (existing `tools/e2e` Playwright dependencies/browser). The latter uses a synthetic local file, not a live match or a shared recording.
