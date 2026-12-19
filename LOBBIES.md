# Lobbies

Open `/` for the menu. In a client built with `SOTD_PREVIEW=1`, `/` opens the
spectator view instead; use `/?menu=1` for the menu. Choose **Quick Play** to
join the public game or **Spectate** to watch it.

## Play a private match

Create a lobby and share its six-character invite code. Friends can enter the
code in the menu or open `/?room=CODE` with `CODE` replaced by the invite code.

For **Host Crownfall Circuit**, see the [match desk guide](CROWNFALL.md) for
the 48 competitor seats, four caster desks, and multi-match series settings.
For the standard modes below the leader chooses a target of **1–32 players**, including bots.
With auto-start enabled, reaching the target starts a **5-second countdown**.
The target is a start threshold, not a cap: more players can join during the countdown. The leader
can also force a start with the current roster, even solo. If the leader
disconnects, another player takes over.

Only the host can change **Bot difficulty** below the bot count. Everyone can
see the selection: **Easy**, **Medium** (default), **Hard**, or **Mixed**.
Mixed cycles by bot index: Easy, Medium, Hard, then Easy again.

| Mode | Rules |
| --- | --- |
| Classic | Start with a pistol. The zone shrinks at normal speed. |
| Blitz | Start with a carbine. The zone shrinks at 3× speed. |
| Snipers Only | Only sniper rifles are available. |
| Crownfall Circuit | Up to 48 competitors in 16 trios, plus four approved caster desks. |

**Private Crownfall:** choose **Host Crownfall Circuit**. Guests enter the code
in the main lobby and select **Play** or **Request caster**. **Invite caster**
copies a request link, not a credential. The host assigns members (including
bots) to trio positions; assigning an occupied position swaps two competitors.
Assign **Approve caster desk** to grant watch-only access. Pending requests
cannot inherit host, launch or cast. Only competitors count toward the target.
Once launched, the esports worker waits for the field that the host locked;
a missing competitor is not replaced by a caster or by a late player without
a reservation. Recreate the room if an entrant cannot join.

At launch the room sends each admitted browser its own route and seat claim
on the control socket; both stay in that tab's session storage. Copying the
game page URL doesn't transfer the seat. The loopback worker checks claims
against its launch manifest, uses the roster's name and trio position, and
allows one live connection per seat. If
`SOTD_CASTER_TOKEN` is set, even an approved caster must supply the separate
organizer credential on the same-origin HTTPS broadcast page. Use HTTPS/WSS
in production. Seat claims and routing tickets expire with the worker.

Each standard lobby runs one match, isolated from public play and other lobbies.
After the match, players return to the menu. For a multi-game event, see
[Launch a private tournament series](CROWNFALL.md#launch-a-private-tournament-series)
for the Crownfall Circuit host presets, game caps and private worker time limits.

## Run and deploy

Build the browser client, server, and bot from the same revision. Keep
`sotd-bot` beside `sotd-server` so the server can launch bots. For a manual
build, run `cargo build -p sotd-server -p sotd-bot` and `trunk build`.
Avoid a bare `cargo build` at the root: it builds the native desktop client.
In a shared checkout, export a private absolute `CARGO_TARGET_DIR` before
building and running scripts; native debug binaries then live in
`$CARGO_TARGET_DIR/debug`, not `target/debug`.

For standalone bots, pass `--difficulty easy|medium|hard|mixed` to `sotd-bot`
or supply the helper's optional third argument. Both default to `medium`:

```sh
scripts/bots.sh 6 ws://127.0.0.1:5001 mixed
sotd-bot --count 6 --server ws://127.0.0.1:5001 --difficulty mixed
```

For development, `scripts/dev.sh` builds both native binaries and watches the
browser client. It requires Tailscale, Caddy, and a tailnet TLS certificate
and key. Caddy serves HTTPS on the Tailscale IP only (default port 3500);
the backend stays on loopback.

Use **one server instance** and one public port. Proxy WebSocket upgrades
with the full path and query string intact:

| Path | Purpose |
| --- | --- |
| `/ws` | Public Quick Play and spectating |
| `/ws/rooms` | Lobby control |
| `/ws/play/<ticket>` | Connection to the assigned private match |

Private match workers listen on loopback only. The server supports up to
8 concurrent private matches and 64 bots total. Lobby state lives in memory;
restarting the server clears it.
