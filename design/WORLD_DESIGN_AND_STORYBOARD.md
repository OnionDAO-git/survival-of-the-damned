# Survival of the Damned — World Design & Storyboard

## 1. High Concept
**Survival of the Damned** is a top-down / isometric action-survival game built in **Rust + Bevy 0.20.1**.

After a reality-fracturing cataclysm known as **The Shattering**, downtown Chicago—specifically **The Loop**—remains the last powered bastion of civilization, ringed by the Chicago River moat and the elevated "L" train circuit. Beyond the four fortified bridges, the surrounding Midwest has mutated into **four hostile, anomalous biomes**, each ruled by apex threats and environmental hazards.

---

## 2. World Layout (Hub & Four-Biome Wheel)

```
                     [ NORTH ]
                 SNOW / WHITEOUT
             (Polar Bears & Yetis)
                       │
                       │ North Bridge / Aurora Line
                       │
[ WEST ]               ▼               [ EAST ]
FOREST / WILDLANDS ◄──[ CHICAGO LOOP ]──► RADIOACTIVE WASTELAND
(Dinosaurs &           │  (Safe Hub)      (Zombies & Ghouls)
 Sabretooths)          │
                       │ South Bridge / Dune Line
                       ▼
                    [ SOUTH ]
                 SUNSCORCH DESERT
            (Sandworms & Sand Ninjas)
```

### Center Hub — The Chicago Loop *(Safe Zone & Base)*
- **Vibe:** Neon-lit skyscrapers rising above a fortified ring river and elevated "L" rail loop.
- **Role:** Player sanctuary, crafting & gear benches, faction traders, rail fast-travel hub, and defensive stronghold during **Eclipse Night** sieges.
- **Key Landmarks:**
  - *Crown Spire Beacon* (central power relay; lights up as each biome's relay is restored).
  - *The Ring River & Four Bridgeheads* (North Frost Gate, West Wild Gate, South Dune Gate, East Fallout Gate).
  - *Elevated "L" Circuit* (unlocking biome relays restores armored rail cars for fast travel).
- **Owned `threejsassets` Packs:** `metropolis`, `cyberpunk`, `railway`.

---

### Biome 1 (West) — Forest / Wildlands *(Tier I–II)*
- **Vibe:** Primal evergreen and broadleaf wilderness swallowing crumbling ancient stone temples and ranger outposts.
- **Enemies:**
  - **Dinosaurs:** Pack-hunting Raptors (flanking speed) and territorial Apex Rex / Armored Chargers near the deep ruins.
  - **Sabretooths:** Silent stalkers that pounce from dense treeline cover and tall brush.
- **Environmental Hazard:** Rolling canopy mist (reduced sightlines) and predator stampedes triggered by loud gunfire.
- **Key Landmarks:** *Sunken Doric Temple*, *Ranger Lookout Tower*, *Emerald Falls*.
- **Resources & Unlocks:** Primal Hide (armor), Timber & Herbs (healing/campfires), Wildlands Relay Core.
- **Owned `threejsassets` Packs:** `nature`, `ancient-ruins`, `swamp-bayou`.

---

### Biome 2 (North) — Snow / Whiteout *(Tier II–III)*
- **Vibe:** Fractured glacial shelf under an emerald aurora sky, cut by deep ice crevasses and dotted with abandoned polar research domes.
- **Enemies:**
  - **Polar Bears:** Relentless heavy chargers that track blood/scent across open snowfields.
  - **Yetis:** Towering frost bruisers that hurl ice boulders and emerge during whiteout squalls.
- **Environmental Hazard:** **Hypothermia & Whiteout Blizzards** — exposure drains body heat unless the player wears thermal gear, lights fires, or shelters inside heated Habitat Modules.
- **Key Landmarks:** *Arctic Radome Array*, *The Great Crevasse*, *Frozen Habitat Outpost*.
- **Resources & Unlocks:** Cryo-Cells (weapon mods), Thermal Pelts, Arctic Relay Core.
- **Owned `threejsassets` Packs:** `arctic-station`, `ski-resort`, `viking-fjord`.

---

### Biome 3 (South) — Sunscorch Desert *(Tier II–III)*
- **Vibe:** Endless amber dunes, palm-ringed oases, and monumental sandstone ruins baking under a molten sky.
- **Enemies:**
  - **Sandworms:** Colossal subterranean leviathans attracted to rhythmic footsteps and vehicle vibrations on open sand.
  - **Sand Ninjas:** Agile, smoke-stepping dune assassins who ambush from ruined bazaars and oasis ridges with throwing blades.
- **Environmental Hazard:** **Seismic Tremors & Heatstroke** — stay on rocky outcrops or use rhythmic thumpers to divert Sandworms; manage hydration at oases.
- **Key Landmarks:** *The Great Pyramid*, *Guardian Sphinx*, *Mirage Oasis*.
- **Resources & Unlocks:** Sunstone Shards, Silk & Steel Blades, Desert Relay Core.
- **Owned `threejsassets` Packs:** `desert-kingdom`, `morocco-medina`, `edo-village`.

---

### Biome 4 (East) — Radioactive Wasteland *(Tier III–IV / Endgame)*
- **Vibe:** Scorched ash flats split by glowing purple-green fallout fissures, collapsed office towers, blast craters, and underground Cold War bunkers.
- **Enemies:**
  - **Zombies:** Relentless shambling & sprinting swarms drawn to noise and light.
  - **Ghouls:** Irradiated, leaping apex mutants and glowing acid-spitters nesting inside craters and bunkers.
- **Environmental Hazard:** **Radiation Zones** — Geiger counter ticks rise near craters and radioactive puddles; requires rad-suits, iodine scrubbers, or subterranean bunker routes.
- **Key Landmarks:** *Ground Zero Crater*, *Collapsed Corporate Ruins*, *Sector-4 Fallout Bunker*.
- **Resources & Unlocks:** Isotope Cores (endgame tech), Military Salvage, Wasteland Relay Core.
- **Owned `threejsassets` Packs:** `wasteland`, `bunker-facility`, `area-51`.

---

## 3. Core Gameplay Loop
1. **Gear Up in the Loop** — Craft biome-specific protection (Camo/Traps, Thermal Coat, Sand Thumpers, Rad-Suit) and stock ammo/meds.
2. **Cross a Bridgehead** — Venture out on foot or via restored "L" rail spurs into one of the 4 biomes.
3. **Survive & Scavenge** — Manage the biome's environmental hazard while fighting or evading signature enemies.
4. **Activate the Biome Relay** — Clear the landmark stronghold and defeat the regional apex threat to restore power to that quadrant's relay.
5. **Defend the Loop** — Returning with a Relay Core triggers an **Eclipse Night** wave at the river bridges; surviving unlocks the next tier of Loop upgrades.

---

## 4. Visual Storyboard (8 Key Beats)

| # | Beat Title | Camera Framing | Zone | Narrative & Gameplay Beat |
|---|---|---|---|---|
| 1 | **The Last Light of the Loop** | High isometric establishing shot | Overview | Wide reveal of the glowing Chicago Loop ringed by water, with snow, jungle, dunes, and radioactive fissures closing in on all four sides. |
| 2 | **The Four Bridges** | Low orbit sweeping downtown skyline & river moat | Chicago Loop | Neon billboards flicker above the elevated "L" train. Armored gates guard the four bridgeheads leading into the damned frontier. |
| 3 | **Canopy of Teeth** | Medium-low tracking shot through pines & temple ruins | Forest / Wildlands | Mist clings to fallen Doric columns. A Sabretooth watches from a ridge while Raptors circle a ranger lookout tower. |
| 4 | **Below Zero** | Wide dramatic angle across the ice crevasse toward the Radome | Snow / Whiteout | An aurora ripples overhead. Distress beacons blink at the Arctic Station while a Yeti silhouette looms through a sudden whiteout. |
| 5 | **Rhythm of the Dunes** | Sweeping desert vista framing the Pyramid & Sphinx | Sunscorch Desert | Sand Ninjas vanish in dust clouds near the oasis—until the sand erupts beneath them as a colossal Sandworm breaches. |
| 6 | **Ground Zero** | High-contrast push-in over glowing craters & collapsed ruins | Wasteland | Geiger counters crackle. Radioactive rifts pulse purple-green as Zombies and Ghouls pour out of a shattered office shell. |
| 7 | **Eclipse Night at the Moat** | Dramatic bridgehead view looking back at downtown | Chicago Loop | Night falls. Floodlights sweep the river bridges as creatures from all four biomes test the Loop's barricades. |
| 8 | **Convergence** | Ascending crane shot spiraling up the Crown Tower | Overview | All four biome relays beam energy back into the Loop's central spire—stabilizing the enclave and revealing the final rift beyond. |

---

## 5. Preset Playable Characters (5 Origin Roster)

> **Design Rule — Zero Biome Buffs or Nerfs:** Character origins are **purely lore and visual identity**. No character receives stat bonuses or penalties based on which zone they are standing in—players can pick their favorite look and backstory and roam all five zones on equal footing.

### 1. **Maren "Switch" Vance** — *The Loop Runner*
- **Origin Zone:** Chicago Loop
- **Archetype:** Transit Courier / Urban Scavenger
- **Lore:** Grew up riding the elevated "L" catwalks and running battery relays between downtown towers. Knows every bridge checkpoint and alley shortcut inside the river moat.
- **Visual Design & Silhouette:** Cropped navy transit jacket with reflective cyan "L"-line striping, fingerless leather gloves, messenger sling pack, combat boots, and a clipped rail-conductor whistle & headlamp.
- **Color Palette:** Slate Navy, Signal Cyan (`#38bdf8`), Steel Grey.

### 2. **Kaelen "Briar" Thorne** — *The Wildlands Hunter*
- **Origin Zone:** Forest / Wildlands
- **Archetype:** Scavenger / Primal Tracker
- **Lore:** Raised in the overgrown ranger towers west of the river, scavenging pre-Shattering campsites and tracking Raptors and Sabretooths through the temple ruins.
- **Visual Design & Silhouette:** Patched olive canvas poncho over rugged flannels, leather bandolier, bone-and-cord talisman, wrapped shin guards, and a weathered wide-brim trail hat or hood.
- **Color Palette:** Pine Olive, Bark Brown, Moss Green (`#4ade80`).

### 3. **Dr. Soren Halvorsen** — *The Whiteout Mountaineer*
- **Origin Zone:** Snow / Whiteout
- **Archetype:** Polar Expeditionist / Field Engineer
- **Lore:** Former glaciologist stationed at the northern Arctic Radome when the Shattering locked the lakes in permafrost. Survived the first whiteouts by salvaging habitat heaters and comms gear.
- **Visual Design & Silhouette:** High-visibility burnt-orange & frost-white parka with faux-fur collar, snow goggles pushed up on a knit beanie, insulated climbing harness, and a clipped ice axe & radio pack.
- **Color Palette:** Glacial White, Aurora Ice (`#93c5fd`), Rescue Orange.

### 4. **Zara Al-Rimal** — *The Dune Nomad*
- **Origin Zone:** Sunscorch Desert
- **Archetype:** Oasis Scout / Mirage Strider
- **Lore:** A caravan pathfinder from the southern dune sea who learned to read tremor lines in the sand and slip past Sand Ninja ambushes around the Great Pyramid.
- **Visual Design & Silhouette:** Layered desert-ochre scarf and keffiyeh wrap, sleeveless sandstone vest over linen tunic, brass-studded utility belt with water canteens, and wrapped desert boots.
- **Color Palette:** Sunstone Gold (`#f59e0b`), Sandstone Cream, Terracotta.

### 5. **Jax "Geiger" Mercer** — *The Fallout Drifter*
- **Origin Zone:** Radioactive Wasteland
- **Archetype:** Bunker Salvager / Rad-Zone Explorer
- **Lore:** Emerged from Sector-4's Cold War vaults to scavenge collapsed eastern office towers. Calm under the steady click of a Geiger counter and unfazed by shambling hordes.
- **Visual Design & Silhouette:** Scuffed charcoal & hazmat-yellow trench coat, half-face respirator mask hanging around the neck, glowing violet-tinted goggles, duct-taped shoulder pauldrons, and a hip-mounted Geiger unit.
- **Color Palette:** Ash Charcoal, Hazard Yellow, Fallout Violet (`#c084fc`).

---

## 6. Tactical Sandbox, Power-Weapon Spawns & Map Control *(Halo 1–3 Philosophy)*

Map knowledge drives every rotation. Fixed, learnable power-weapon spawns, chokepoints, and off-axis flank routes reward players who read the terrain and contest high-risk landmarks.

### Fixed Power-Weapon & Pickup Spawns
| Callout | Zone | Spawn Item | Respawn | Tactical Role |
|---|---|---|---|---|
| **Crown Plaza** | Chicago Loop | **Tactical Battle Rifle & Med Pack** | `45s` | Reliable mid-range kit; no heavy weapons inside the safe hub |
| **Skybridge Perch** | Chicago Loop | **Grapple Hook** | `60s` | Vertical access to rooftops and the moving "L" train |
| **Sunken Temple Altar** | Forest / Wildlands | **Heavy Combat Shotgun** | `90s` | Tight CQC dominance inside ruins & dense timber |
| **Ranger Lookout** | Forest / Wildlands | **Compound Bow & Bear Traps** | `75s` | Silent kills (won't trigger Raptor/Sabretooth stampedes) |
| **Arctic Radome Roof** | Snow / Whiteout | **Rail Sniper Rifle** | `120s` | Longest sightlines on the map; exposed high ground |
| **Habitat Airlock** | Snow / Whiteout | **Cryo Overshield** | `120s` | Absorbs burst damage & pauses hypothermia during pushes |
| **Pyramid Apex** | Sunscorch Desert | **Seismic Thumper (x2)** | `90s` | Bait & weaponize the Sandworm against bosses or rivals |
| **Sphinx Shadow** | Sunscorch Desert | **Sand-Step Smoke Cloak** | `90s` | Instant stealth disengage & ambush setup |
| **Ground Zero Crater** | Radioactive Wasteland | **SPNKr-Class Rocket Launcher** | `180s` | Highest burst damage on the map; guarded by radiation & Ghouls |
| **Sector-4 Bunker Vault** | Radioactive Wasteland | **Incendiary / Plasma Heavy** | `150s` | Crowd-melting horde clearer inside tight bunker corridors |

### Chokepoints, Flank Routes & Moving Geometry
- **4 Fortified Bridges (Primary Chokepoints):** High-visibility crossings over the Chicago River moat (N/W/S/E); easy to defend, risky to push head-on.
- **4 Secondary Flank Routes:**
  1. *NW Ice-Shelf Zipline* (Snow ↔ Forest outer bypass)
  2. *SW Flooded Subway Tunnel* (Forest ↔ Loop under-river flank)
  3. *SE Broken "L" Spur Jump* (Desert ↔ Wasteland elevated gap)
  4. *NE Canal Sluice Pipe* (Wasteland ↔ Snow stealth crossing)
- **Live Elevated "L" Train:** Moves continuously around the Loop ring—ride it for fast rotation, use cars as mobile cover, or time crossings carefully.

---

## 7. Asset Pipeline & Creature Backlog
- **Ready Now (`threejsassets` All-Access GLBs):** All 5 environment biomes, terrain tiles, landmarks, props, sky domes, and humanoid base rigs (`character-model-basic` + `character-model-basic-wardrobe` with 151 wardrobe pieces & 18 outfits — directly covers all 5 preset playable characters plus Sand Ninjas and Zombies/Ghouls).
- **Custom / Procedural Backlog:** Dinosaurs, Sabretooths, Polar Bears, Yetis, and segmented Sandworms (prototyped procedurally in the interactive preview, ready to swap with rigged GLBs in Bevy).
