# Competitive replication and the caster desk

**Organizer setup.** Set `SOTD_GAME_MODE=esports` for a standalone competitive game. Set
`SOTD_CASTER_TOKEN` in the server/room host's injected secret environment to a **random,
case-sensitive 32-character hex string** (128 random bits). Distribute it privately to
casters. Never use it as a player name, URL parameter, game-server URL, room code or CLI
argument. Keep application-payload capture/debugging off. A malformed or empty configured
value stops the esports worker; it does not enable open access. Rotate by restarting the
affected servers with a new secret.

**Caster entry.** Serve the client over HTTPS with the same-origin WSS proxy. On a
standalone esports endpoint open `/?broadcast=1&caster=1` on the game origin and enter
the secret in the masked dialog. Those flags are not credentials. The secret is held in
page memory for reconnect and sent inside `JoinLobby` only to the same-origin WSS game
endpoint, not in the WebSocket handshake. Reloading requires re-entry. A private-room
caster uses the host's caster-request room invitation; the host approves a caster
desk before launch. The room launch opens broadcast mode and, for a configured host,
the same masked dialog. Room tickets and seat claims are independent of the caster
credential. Browser entry is supported; the room host removes the caster secret from
the environment of its bot child, and bot registration does not submit a caster secret.

**Open practice/smoke mode is not tournament access control.** If `SOTD_CASTER_TOKEN`
is **unset**, an admitted watch-only client gets the full feed without a credential.
This preserves the existing `?spectate=1` / `?broadcast=1` smoke and preview flow.
Participants still get scoped replication in esports. Use a configured secret and
trusted, non-playing casters for competitions. One shared bearer value is not individual
identity, revocation, a spectator delay, or protection against a caster restreaming.
Classic, Blitz and Snipers retain their existing replication and watch-only behavior.

**What participants receive.** Before each server send, Replicon filters entire player
entities per connection. A pending or refused client gets only its own player. Competitors
see their own entity and, during the match, actual round teammates; an enemy is visible
if any living or dropping teammate can see its eye point within **180 world units**
through the authoritative collision map. This is a 360° eye-to-eye ray, not a rendered
pixel, foliage, camera-FOV or audibility check. Dead teammates contribute no sight; they
do not become casters. Waiting mid-match entrants cannot use their future squad slot to
scout. Post-match positions stay scoped until players actually return to the lobby.
Joined competitors see lobby participants again at lobby positions. Grants are rebuilt
from current round membership, not carried into a later round.

Precise `ShotFired` events need an allowed shooter, visible impact and visible hit targets;
otherwise the whole effect is withheld for that squad. The shooter's non-positional hit
confirmation remains. **Disappearing from view is not elimination:** the client removes
the remote entity and snaps it in on reacquisition. Match counts, squad standings, kill
feed and the local death overlay use authoritative components/events, not the number of
currently replicated players.

**Limits.** This scopes player entities and precise shot effects, not all information
about the world. Public scores, kill feed, draft choices, zone, objectives and coarse
gameplay cues remain public as designed. `RelayCore.pos` reveals the carrier on pickup or
handoff and every five seconds thereafter, not on intervening movement ticks. A visible
carrier's replicated transform drives the crystal and minimap locally; losing sight
switches both back to the last public ping. Drop, relocation, vault reset and deposit
positions are public immediately. Clients can also remember positions legitimately seen
before LOS was lost. Rebuild server, browser and bots together (protocol ID changed).
