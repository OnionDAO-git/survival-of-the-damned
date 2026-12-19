# Tribute Gate draft and series operations

These settings affect `SOTD_GAME_MODE=esports` only. Private workers inherit them.

| Setting | Default | Effect |
| --- | --- | --- |
| `SOTD_DRAFT_SECONDS` | `60` | Overall draft budget in seconds (1–60); each captain gets one quarter of the budget. Independent of zone acceleration. |
| `SOTD_SERIES_LENGTH` | `1` | Maximum number of matches. At 1, the match ends normally with no cumulative table. |
| `SOTD_SERIES_FINALS` | `0` | Set to `1` for a multi-match **finals** series with Crown Point. Leave off for ordinary points series. |

At the end of countdown the server freezes consecutive join-order trios (private
room reservations keep their assigned squad and member slots). The lowest
connected client ID in each trio at draft opening is its captain. Left/right selects
a free gate on the ring; **Enter** locks it. Everyone sees the order and assignments.
An absent captain gets the lowest free gate after 15 seconds. At 60 seconds all
remaining picks resolve in order in the same tick. All squads launch together.

The first draft is shuffled using the match seed. Later drafts run from last place to
first. Rosters do not compact across rounds: a disconnected member's slot stays
empty, and a late joiner waits until the next series. If an entire squad leaves,
its accumulated points remain in standings but it no longer drafts. If no original
participants remain, the server releases the lobby rather than running empty matches.

Series matches have a 16-second intermission. The standings table appears at
intermission and series end; broadcast viewers can toggle it with **J** during play.
Rank by total score, wins, best match score, total fractional elimination credit,
then objective points. Squad ID breaks a complete tie. A finals squad on at least
60 points **before** the match clinches by winning it; crossing 60 in a winning
match does not retroactively qualify it. At the scheduled limit, highest standing
wins if no squad clinched. State and round history are in memory, not durable across
server restarts.

Check a two-match series locally:

```sh
SOTD_GAME_MODE=esports SOTD_SERIES_LENGTH=2 scripts/e2e-bots.sh
```
