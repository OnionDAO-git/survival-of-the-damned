# Crownfall power pads

These are esports objectives, not entries in the floor loot table. Times are on the same **round clock** shown to the casters. A ready weapon stays until taken; a player walking within pickup range takes it, equips it, and starts its cooldown. If multiple players reach the pad on the same tick, nearest wins, then lowest client ID. The pad fills the first empty slot or replaces the active slot, dropping its previous contents.

| Landmark | Pickup | First | After collection |
|---|---|---:|---:|
| Sunken Doric Temple | Heavy Shotgun · 6 shells, 9 fixed rays per shell | 2:00 | 2:30 |
| Arctic Radome Array | Rail Sniper · 3 rounds | 3:30 | 3:00 |
| Ground Zero Crater | Rocket Launcher · 4 rockets | 5:00 | Spent for the round |
| Crown Spire plaza | Tactical DMR · 8 rounds + 16 reserve + one medkit (carry cap 2) | 1:00 | 1:30 |
| Ranger Lookout Tower | Compound Bow · 6 arrows | 2:00 | 2:00 |
| Sector-4 Fallout Bunker | Incendiary Heavy · 18 rounds | 4:30 | 3:30 |

Warnings occur 15 seconds before both the first spawn and subsequent spawns. A dim pad is unavailable, a pulsing amber pad is announced, and a lit pad displays the ready weapon. The match HUD and broadcast map show the same authoritative pad states. There is no point award for taking a pad.

The original three power weapons, Compound Bow and Incendiary Heavy have finite magazines. Generic ammo cannot top one up. A dropped limited weapon retains the rounds it actually has, can be recovered with the normal pickup action, and expires after 20 round-clock seconds on the floor. Dropping or recovering one does not reset its pad.

**The Tactical DMR is deliberately not limited-ammo.** It comes from a fixed pad, not random or ordinary floor loot, but reloads its 8-round magazine from generic reserve in 2.1 seconds. Its drops do not have the limited-weapon 20-second expiry. Each Crown pickup grants one medkit without exceeding the two-medkit carry cap. The ordinary 115-item competitive layout and all standard-mode random loot pools are unchanged.

### Combat rules

- **Tactical DMR:** 34 body damage, 0.38 s fire interval, 1.75× head multiplier. Linear falloff from 100 to 170 m, stopping at 80% damage. One deterministic nonpenetrating ray, 200 m maximum range.
- **Compound Bow:** 45 body damage, 2× head multiplier, 0.9 s between releases, 150 m range. A deterministic immediate ray respects terrain and competitive friendly-fire filtering. It emits no `ShotFired` event, firearm sound, tracer or gun-noise pressure ping; hit-marker feedback still reaches the shooter. This is not a simulated arrow projectile.
- **Incendiary Heavy:** 16 direct damage (including head hits), 0.16 s interval, 80 m range. A damaging hit applies one burn at 6 HP/s for three seconds (18 HP total if uninterrupted). Further hits refresh the duration, never add simultaneous stacks. Elapsed damage is credited to its existing shooter before a new hit transfers the burn to the latest attacker. Burn bypasses shields, uses the common effective-damage ledger and down/finish path, and rechecks friendly-fire gating. It is removed on victim death or round reset; a disconnected/despawned shooter cancels its remaining burn.

All six pads use deterministic open-position repair near their landmarks, the existing published round clock and the same contested-pickup tie-break. Bots can collect and equip each kit; the DMR also has reserve for normal reloads.

### Verification

`cargo test -p sotd-server power_weapons` covers accepted DMR/bow head and distance damage, deterministic silent bow shots (including replicated-event absence with a firearm positive control), burn attribution/refresh/shield bypass/down/finish/dead guards, medkit bounds, normal DMR reloads, reset cleanup, simultaneous pad claims, limited reload rejection, floor expiry, projectile travel and friendly/self splash. Delayed rocket impacts and burn ticks share the damage pool, credit ledger and DBNO decision with hitscan shots; there is no power-specific kill counter.

For live observation, run `SOTD_GAME_MODE=esports SOTD_ZONE_SPEED=8 E2E_BOTS=48 scripts/e2e-bots.sh`. Check the server log for `power Announced`, `power Available`, and `power pickup`, **not just** the script's match-winner check. A short match may finish before the later pads open.
