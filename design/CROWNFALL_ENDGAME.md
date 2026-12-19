# Crownfall Circuit — endgame ruling and tournament record

The last surviving squad wins immediately, including on a deadline tick. The
server settles damage, objectives, and eliminated squads' placements before
checking the clock. Existing elimination placements are never reopened.

The five waiting/contraction phases last **740 match seconds (12:20)**. With
more than one squad left, play continues only while an objective is actively
contested. This means either two opposing live squads in the active, unclaimed
beacon's 8 m control area, or a valid relay interaction in progress with a
live opponent in range of the same core (or deposit port). Carrying a core,
an unopposed channel, or merely standing near a claimed beacon is not enough.
The server checks every tick. Clearing the contest ends overtime immediately;
changing objectives does not reset the timer. At **800 match seconds (13:20)**
there are no extensions. The clock counts fixed simulation ticks scaled by
`SOTD_ZONE_SPEED`, not wall time. At 5× speed, for example, the maximum overtime
is 12 seconds of simulation at normal speed.

Whenever the clock decides the match, rank **all still-surviving squads** by:

1. More surviving competitors (the same alive/dropping count as the scoreboard).
2. Greater sum of the survivors' current HP plus shield.
3. Higher squad score at the ruling, **before** any new placement points.
4. Lower stable squad index.

Assign placements 1 through the number of surviving squads in that order.
Award normal placement points and publish normal squad results. A completely
simultaneous wipe retains the existing elimination placements and no surviving
champion; it is not an overtime tiebreak.

## Recording a tournament

Set `SOTD_MATCH_AUDIT_DIR` on the server to a writable directory on persistent
storage. Each esports match creates a new `.jsonl` file without overwriting
older rounds. With no directory configured, no record is written. A write
failure is reported in the server log; it does not change the match outcome.

Each line is one server event in emission order, with the match-relative fixed
tick and scaled match seconds. The start line identifies the schema, server
package and protocol versions, match number, map seed and derived match seed.
The file includes the starting roster, objective and death events, disconnects,
elimination credit, squad score mutations, placements, overtime entry, and the
decision with its pre-award ranking. The closing `result` contains the winner
and final scoreboard arrays by zero-based squad index (placement 0 = did not
participate). A missing `result` means the record is incomplete. Store this
artifact alongside the deployed build identifier and event's series sheet.

This is a **server adjudication log**, not a deterministic replay, packet
capture, or tamper-proof attestation. It does not record every movement/input
or implement playback.
