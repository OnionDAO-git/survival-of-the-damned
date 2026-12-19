# Tribute Gate draft and series operations

These settings affect `SOTD_GAME_MODE=esports` only. Private workers inherit them unless the host selects a [private tournament format](../CROWNFALL.md#launch-a-private-tournament-series), which overrides length and finals only.

| Setting | Default | Effect |
| --- | --- | --- |
| `SOTD_DRAFT_SECONDS` | `60` | Overall draft budget in seconds (1–60); each captain gets one quarter of the budget. Independent of zone acceleration. |
| `SOTD_SERIES_LENGTH` | `1` | Maximum number of matches. Outside finals, 1 means a standalone match with no cumulative table. |
| `SOTD_SERIES_FINALS` | `0` | Set to `1` for Crown Point finals. The requested length is clamped to 6–10, including when length is omitted. Leave off for ordinary points series of any length. |

At the end of countdown the server freezes consecutive join-order trios (private
room reservations keep their assigned squad and member slots). The lowest
connected client ID in each trio at draft opening is its captain. Players and casters see
the declared final arena on the board before the first pick. Left/right selects
a free gate on the ring; **Enter** locks it. Everyone sees the order and assignments.
An absent captain gets the lowest free gate after 15 seconds. At 60 seconds all
remaining picks resolve in order in the same tick. All squads launch together.

In standalone play the match seed selects the arena. In a series, games 1 and 4 end at
the Loop (Crown Spire); the other four of the first six visit the outer arenas in
seeded order. Games 7 and 8 draw distinct seeded extras, never repeating the previous
game's arena. Longer series continue through the same shuffled five-arena rotation.
A new series starts back at game 1, even on a continuously running server.

The first draft is shuffled using the match seed. Later drafts run from last place to
first. Rosters do not compact across rounds: a disconnected member's slot stays
empty, and a late joiner waits until the next series. If an entire squad leaves,
its accumulated points remain in standings but it no longer drafts. If no original
participants remain, the server releases the lobby rather than running empty matches.

Series matches have a 16-second intermission. The standings table appears at
intermission and series end; broadcast viewers can toggle it with **J** during play.
Rank by total score, wins, best match score, total fractional elimination credit,
then objective points. Squad ID breaks a complete tie. A finals squad on at least
60 points **before** the match clinches by winning game six or later; crossing 60 in a winning
match does not retroactively qualify it. At the scheduled limit, highest standing
wins if no squad clinched. State and round history are in memory, not durable across
server restarts.

Check a two-match series locally:

```sh
SOTD_GAME_MODE=esports SOTD_SERIES_LENGTH=2 scripts/e2e-bots.sh
```
