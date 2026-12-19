# Crownfall Circuit — match desk guide

## Open the right match

**Private player room:** open `/?menu=1`, choose **Host Crownfall Circuit**, and share the six-character code (`/?room=CODE`) privately with entrants. This selects `esports`, target **48**, auto-start off. The host initially occupies a competitor seat. Verify the names, trio slots and bot count, then start; optionally enable the five-second auto-start at target. Use add/remove/fill bots for rehearsals, not to fill official seats without a ruling. The game launches through ticketed `/ws/play/<ticket>` routes; do not share tickets or seat claims.

**Private caster desks:** 48 competitors (16 trios) **plus up to four approved watch-only seats**. Use **Invite caster** to send an official a private request link, or have them choose **Request caster** when entering the code. Verify their identity, select their name and **Approve caster desk**, then **Assign / swap** before launch. A request is not approval. Unseated requesters do not get a match ticket. Watchers do not fill the start threshold and cannot pick gates. Use the room's assigned connection; `/?broadcast=1` alone watches the site's default game, **not** a private worker selected by room code. If the organizer has configured a caster credential, watch-only seats need that too.

**Dedicated event with live officials:** run an access-controlled esports instance behind a same-origin HTTPS/WSS proxy (`/ws` to that match). For a tailnet rehearsal, `scripts/esports.sh` selects esports with a default 48-player minimum. Keep the game backend on loopback; do not expose a second public live endpoint. Set a fresh `SOTD_CASTER_TOKEN` (32 random hex characters) in the server environment before launch. Officials open `/?broadcast=1&caster=1` on that HTTPS origin and enter the secret in the prompt, **not in the URL**. Without a token the watch role is unlocked. The token gates watch-only admission, not competitor access; restrict the event origin/network as well. Test the officials' view and refusal without the token before admitting teams.

## Play and adjudication (implemented)

| At the desk | What happens in the game |
| --- | --- |
| Seat the teams | The host assigns private trio slots before launch; those reservations determine the squad, not connection races. In a standalone game without a room manifest, consecutive competitor joins form trios. Verify the roster and keep it locked for the series. |
| Tribute Gate draft | Players and casters see the **final arena** above the pick clock before any squad locks a gate. First game: seeded pick order. Subsequent games: reverse standings. The connected member with the lowest client ID at draft start is captain. On turn use **←/→**, then **Enter** to lock an unclaimed gate. Default draft deadline 60 s; a timed-out pick gets the lowest free gate. |
| Player controls | Click to capture mouse, **Esc** to release. **WASD** move, **Shift** sprint, **Space** jump, **C** or **Ctrl** slide, mouse look, **RMB** aim, **LMB** fire, **R** reload, **1/2** weapon, **Q** shoulder, **H** medkit, **F** inspect weapon. **E** picks up, starts a nearby relay interaction, or inspects a highlighted target; stay in range and avoid damage during a channel. |
| Survival | Start with 25 shield; maximum 50. Five contractions lead toward the seeded final arena. Inactivity pressure begins at 3:00; the scent ladder can escalate to a hunt and approximate exposure pings. Eclipse warning at 8:00, night at 9:00. These are game mechanics, not findings of misconduct. |
| Relays and beacon | Four relay cores unlock at 2:00 at normal settings. Extract from a vault (5 s, **+1**), receive a teammate's core (2 s), or deposit at a Crown port (4 s, **+3**, **+1** more for a stolen deposit). Pickup and handoff reveal the core's position, then it pings publicly every 5 s. If the carrier is visible to you, the crystal and map marker follow them; otherwise both show the last ping. Drops reveal the exact ground location immediately. In the final zone phase, accumulate 20 s of uncontested beacon control for **+2 squad points**. |
| Eliminations | One credited elimination is **1 point**, not one full point per attacker: 30% to the eliminator, 70% by eligible damage share in the 12 s window. Zone and predator deaths require a player attacker within the 5 s grace window to award credit; PvE itself creates no damage credit. |
| Placement | The last surviving squad wins the match. Places 1–8 award **12 / 9 / 7 / 5 / 4 / 3 / 2 / 1**; later places award zero. At 12:20 a live objective contest can extend play, never past 13:20. At a clock ruling rank remaining squads by survivors, then combined HP + shield, then pre-placement score, then lower squad index. See [precise endgame rulings](design/CROWNFALL_ENDGAME.md). |
| Results | A player's death does **not** settle squad placement. Stay connected. When the server settles the squad, every connected member sees its placement and **squad match score**, plus **their own** elimination credit and objective points. Personal figures are contributions, not extra points to add to that score. The beacon award belongs to the squad. The series standings are a separate cumulative table. |

### Launch a private tournament series

Choose **Host Crownfall Circuit**, then **Tournament format**. Only the host can change it. Everyone can read the format and game cap before launch. **Server default** inherits `SOTD_SERIES_LENGTH` and `SOTD_SERIES_FINALS`; with neither set, that is one game. Choosing a different preset overrides both values for this worker only. Switching out of Circuit clears the selection.

| Format | When the worker finishes |
| --- | --- |
| Single game | After one game in a seed-selected arena; no cumulative table. |
| Regular series | After the selected 2–10 games (preset: 3), ranked by cumulative standings. |
| Crown Point finals | From game six onward, win a game having reached **at least 60 points before that game** to clinch. Otherwise standings decide after the selected cap of 6–10 games (preset: 10). |

At the cap, standings use total points, wins, best game score, elimination credit, objective points, then lower squad index. A six-game series visits the Loop twice and each outer arena once. An eight-game series adds two distinct seeded arenas, with no back-to-back repeats.

Budget from **worker launch**, not from first pick. For a 2–10 game series the hard limit is five minutes of total slack (admission, countdown and results), plus the configured draft (1–60 s) and 13:20 of play per game (including overtime), plus 16 s between games. A ten-game final with full drafts gets **2 h 30 m 44 s**. Have entrants ready before starting: a late check-in uses up slack. Normal completion or no-human expiry can stop a worker earlier. Single games, other modes and legacy operator-configured regular series outside this supported range retain the 90-minute ceiling. Use a dedicated instance for a longer block. Series state is not a durable tournament database.

### Floor loot card (esports only)

All 16 gates stock the same trio kit, even if undrafted. Measure from the **middle seat**: “out” is away from Crown Spire; “across” is the tangent toward the next numbered gate (wrapping after the last).

| Location | Fixed ordinary supplies |
| --- | --- |
| Each gate, 1 m out | At +3 / +6 / +9 m across: pistol / SMG / rifle. |
| Each gate, 4 m out | At +3 / +6 / +9 m across: ammo / ammo / medkit. |
| Each outer settlement | From its main cross-street junction (124 m out on the cardinal avenue), use the same tangent convention. At −15 / −5 / +5 / +15 m: shotgun / sniper / ammo / medkit. |
| Loop | One shared kit on the east (+X) avenue, 29 / 32 / 35 m from the Spire: rifle / ammo / medkit. |

Each weapon has a full competitive magazine; each ammo stack holds 30 rounds. Four gate kits plus one cross-street cache per outer biome, and just three central pickups: **115 ordinary items** in all. No power or utility items are rolled into these supplies. If terrain blocks a mark or puts two pickups too close, look within 8 m of the mark in the same biome. The repair uses the map alone: on the same map the exact floor layout repeats every round. Other game modes retain their normal loot rolls.

### Fixed weapon pads

Separate from ordinary floor loot: **Crown Spire Tactical DMR kit at 1:00 / 1:30 after collection** (8 rounds, 16 reserve, one medkit up to the carry cap of two); **Ranger Lookout Compound Bow at 2:00 / 2:00** (6 arrows); **Sector-4 bunker Incendiary Heavy at 4:30 / 3:30** (18 rounds). The existing Temple Heavy Shotgun (2:00 / 2:30), Radome Rail Sniper (3:30 / 3:00) and one-time Ground Zero Rocket Launcher (5:00) are unchanged. Warnings start 15 seconds early. Walk within pickup range to claim; nearest player wins, then lower client ID.

The DMR is a normal reloading weapon despite its fixed-pad source: 34 damage, 1.75× head, 0.38 s interval, falloff from 100–170 m to an 80% floor. The bow is deterministic immediate hitscan, 45 damage / 2× head, with no firearm noise or tracer. Incendiary hits deal 16 immediately plus one refreshable, nonstacking 6 HP/s burn for three seconds; burn ignores shields but obeys the common down/finish and damage-credit rules. All pad weapons except the DMR have sealed magazines and 20-second dropped-weapon expiry. See [full power rules and verification](design/CROWNFALL_POWER_WEAPONS.md).

### Revives, healing and utility controls

With a living teammate, lethal damage puts a competitor down with a 100-point downed pool and a 20-second bleed-out clock. Downed players crawl and cannot fire or claim objectives. When no living teammate remains, the squad wipes. A teammate holds **E** nearby to revive: four seconds initially, plus one second for every prior revive of the recipient. The recipient returns with 30 HP and no shield. **H** spends a medkit to heal up to 50 HP over three seconds; damage, firing or sprinting cancels it. Carry at most two medkits.

**G** collects a ready tactical pickup when your utility slot is empty; otherwise it uses the held item. These share one slot, separate from your two weapons:

| Pickup | First / respawn after collection | Effect |
| --- | --- | --- |
| Grapple, north Loop bridge approach | 1:00 / 2:00 | Pull toward a reachable surface within 24 m; cannot cross solids or the river. |
| Bear trap, Ranger Lookout | 2:00 / 2:00 | Place a trap that slows an enemy for four seconds. |
| Cryo, habitat approach near Radome | 2:30 / 2:30 | Add up to 25 shield, permitting a 75-shield maximum for 60 seconds; surplus expires. |
| Thumper, pyramid foot | 3:00 / 2:30 | Two charges; each redirects an active predator for 15 seconds. |
| Smoke cloak, Sphinx | 3:00 / 2:30 | Eight seconds hidden from opposing player replication; accepted gunfire breaks it. Teammates and casters can still see you. |

Relay carriers cannot grapple or cloak. Failed actions keep their charge; a thumper without an active predator does not consume one. The pads use reachable ground near the landmarks because the generated map has no walkable pyramid apex or separately tagged skybridge.

## Organizer procedures (not automated)

1. **Publish the format before check-in.** For example: seed qualifier heats of up to 16 trios, play three cumulative-score games per heat, advance the announced cut to a 16-trio final; run a fresh capped finals series with Crown Point enabled. Publish games per heat, advancement, finals cap, ties, no-show and restart/protest rules. Heat allocation, cross-room advancement and resetting scores for a fresh stage are desk duties.
2. **Check in and lock rosters.** Record three starters, captain contact and approved substitutes per squad. Confirm player identities on a private channel. Coaches may brief teams and substitutions may be approved **between rounds only**; neither may advise from a live feed or join in progress. No in-series seat-swap control is provided. If a substitution requires a new lobby/series, record the roster change and carry standings/eligibility in the official sheet under the published rules; a fresh worker will not import them.
3. **Separate live officials from the public program.** Officials' undelayed view, comms and screen shares must be private. Exclude competitors, coaches and substitutes. Caster controls: **[ / ]** cycle living targets, **1–9** select by live roster order, **F** free/follow, **O** overview/follow. In free camera: **WASD**, **Space/Ctrl** up/down, **Shift** faster, **RMB** drag to look. Route only the caster's program output to the audience. Configure **3–10 minutes of delay in streaming software** (e.g. OBS), **not in the client HUD**. Verify the public output against a timed slate before game one and after any encoder reconnect. Keep the delay through the final result; do not leak it via secondary streams, score posts or open voice channels.
4. **Sign off each game.** Configure `SOTD_MATCH_AUDIT_DIR` to a writable, persistent directory before launch. Save the build revision, event settings, roster-to-squad mapping, server JSONL and private official VOD. Confirm the closing `result`; a truncated log is not a final scoreboard. Reconcile placements and squad totals, mark Crown eligibility *before* the next game, and publish the approved sheet on the delayed schedule. The log is an adjudication record, not a replay.
5. **Review, don't auto-penalize.** Log suspicious repeated trades, coordinated non-engagement or information leaks with timestamps, squads and corroborating evidence. Have officials review the log/VOD and hear the teams under the published protest process. A pattern, ping or referral is **review only**, never an automatic collusion penalty. Record the ruling, reason and any manual standings adjustment separately from the server result.

For a private map timeline alongside the audit, configure `SOTD_MATCH_REPLAY_DIR` before launch. Open the resulting round file locally in the [offline organizer viewer](tools/review/README.md). It plays authoritative frames, not an input-only reconstruction, and keeps proximity and mutual-kill flags off the network. Never place the recordings in the web bundle or public downloads.
