# Survival of the Damned

Multiplayer top-down battle royale set in a fractured Chicago. The Rust/Bevy client runs in the browser with WebGPU; authoritative headless servers simulate movement, combat, loot, and the closing zone.

## Run locally

```sh
scripts/dev.sh
```

Then open the printed preview URL. See `AGENTS.md` for the full workspace layout, bot matches, preview configuration, and deployment notes.

## Player controls

| Input | Action |
| --- | --- |
| Click canvas | Capture the mouse |
| Esc | Release the mouse |
| Mouse | Look / aim |
| WASD | Move |
| Shift | Sprint |
| Space | Jump |
| C or Ctrl | Slide while sprinting |
| Right mouse | Aim down sights (FOV zoom and screen-consistent sensitivity) |
| Left mouse | Fire |
| R | Reload |
| E | Pick up / interact; inspect a highlighted target when no interaction is available |
| F | Inspect weapon |
| 1 / 2 or mouse wheel | Switch weapon |
| Q | Swap camera shoulder |
| V | Toggle first-person view |
| H | Use medkit |

When pointer lock or unadjusted mouse input is unavailable, the browser client falls back to drag-to-aim and click-to-fire.

## Aim settings

Sensitivity, field of view, and invert-Y are configured from the web menu and persist in browser local storage. Native development builds can seed the same settings with `SOTD_SENSITIVITY`, `SOTD_FOV`, and `SOTD_INVERT_Y=1`.
