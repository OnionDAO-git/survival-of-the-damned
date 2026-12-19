// Survival of the Damned — character preview data (exploratory, not game implementation).
// 5 canonical + 15 expanded concepts. Origins are lore/visual only: zero biome stat buffs.
window.PREVIEW_CHARACTERS = [
  {
    id: "maren-vance", order: 1, name: "Maren Vance", nickname: "Switch",
    title: "The Loop Runner", zone: "loop", zoneLabel: "Chicago Loop",
    accent: "#38bdf8", top12: true, role: "Transit Courier / Urban Scavenger",
    backstory: "Grew up riding the elevated 'L' catwalks and running battery relays between downtown towers. Knows every bridge checkpoint and alley shortcut inside the river moat, and has never missed a delivery — even on Eclipse Night.",
    personality: "Fast-talking, restless, treats danger like a routing problem.",
    abilityName: "Shortcut",
    ability: "Sprints through tagged passages; briefly phases over low obstacles and marked catwalk lines.",
    signatureWeapon: "Rail spike shiv and a conductor's stun whistle.",
    strengths: ["Top mobility", "Map knowledge", "Fast objective runs"],
    weaknesses: ["Fragile", "Weak in stand-up fights"],
    counters: ["Chokepoint trappers", "Heavy stagger effects"],
    allies: ["Odessa Marek", "Mabel Reyes"], rivals: ["Cinder Fox"],
    visual: {
      bodyShape: "slim", skin: "#c98d68", hair: "#111111",
      primary: "#1e293b", secondary: "#475569", accent: "#38bdf8",
      headgear: "none", outerwear: "jacket", accessory: "satchel",
      prop: "shiv", effect: "glowTrim",
      silhouette: "Lean runner profile, cropped reflective-striped jacket, messenger sling across the chest."
    }
  },
  {
    id: "kaelen-thorne", order: 2, name: "Kaelen Thorne", nickname: "Briar",
    title: "The Wildlands Hunter", zone: "forest", zoneLabel: "Forest / Wildlands",
    accent: "#4ade80", top12: true, role: "Scavenger / Primal Tracker",
    backstory: "Raised in the overgrown ranger towers west of the river, scavenging pre-Shattering campsites and tracking Raptors and Sabretooths through the temple ruins. Reads spoor the way others read newsprint.",
    personality: "Patient, dry-witted, trusts animals more than people.",
    abilityName: "Spoorline",
    ability: "Reveals enemy trails and recent kills; tracks wounded prey through brush and mist.",
    signatureWeapon: "Longbow of laminated ruin-timber with broadhead arrows.",
    strengths: ["Tracking", "Silent kills", "First-strike damage"],
    weaknesses: ["Poor in open brawls", "Needs draw time"],
    counters: ["Swarms", "Fast flankers inside his minimum range"],
    allies: ["Huo Shen", "Ino Te Kanawa"], rivals: ["Buck Okafor"],
    visual: {
      bodyShape: "average", skin: "#8a5a3b", hair: "#5b3620",
      primary: "#3f5136", secondary: "#6b4f2f", accent: "#4ade80",
      headgear: "brimhat", outerwear: "poncho", accessory: "canteens",
      prop: "bow", effect: "none",
      silhouette: "Wide-brim hat over a ragged poncho, bow canted across the back, bone talisman swinging."
    }
  },
  {
    id: "soren-halvorsen", order: 3, name: "Dr. Soren Halvorsen", nickname: "Doc",
    title: "The Whiteout Mountaineer", zone: "snow", zoneLabel: "Snow / Whiteout",
    accent: "#93c5fd", top12: true, role: "Polar Expeditionist / Field Engineer",
    backstory: "Former glaciologist stationed at the northern Arctic Radome when the Shattering locked the lakes in permafrost. Survived the first whiteouts by salvaging habitat heaters and comms gear, then walked out alone.",
    personality: "Measured, exacting, quietly sentimental about his instruments.",
    abilityName: "Cold Read",
    ability: "Deploys a sensor puck mapping hazards and enemy positions through storms and darkness.",
    signatureWeapon: "Ice axe paired with a retooled survey carbine.",
    strengths: ["Recon in bad weather", "Field repairs", "Steady ranged fire"],
    weaknesses: ["Slow while scanning", "Light melee"],
    counters: ["EMP/static fields", "Close-range ambushers"],
    allies: ["Ingrid Sorensen", "Emory Holloway"], rivals: [],
    visual: {
      bodyShape: "tall", skin: "#d9a98c", hair: "#9ca3af",
      primary: "#e2e8f0", secondary: "#c2571f", accent: "#93c5fd",
      headgear: "beanie", outerwear: "parka", accessory: "harness",
      prop: "iceaxe", effect: "coldAura",
      silhouette: "Tall burnt-orange parka, goggles up on a knit beanie, ice axe clipped to a climbing harness."
    }
  },
  {
    id: "zara-alrimal", order: 4, name: "Zara Al-Rimal", nickname: "Mirage",
    title: "The Dune Nomad", zone: "desert", zoneLabel: "Sunscorch Desert",
    accent: "#f59e0b", top12: true, role: "Oasis Scout / Mirage Strider",
    backstory: "A caravan pathfinder from the southern dune sea who learned to read tremor lines in the sand and slip past Sand Ninja ambushes around the Great Pyramid. Her caravan is gone; the routes remain hers alone.",
    personality: "Composed, wry, keeps one eye on the exit at all times.",
    abilityName: "Dustveil",
    ability: "Steps sideways in a gust of sand, evading a hit and breaking enemy lock-on.",
    signatureWeapon: "Curved silk-steel katar dagger and weighted throwing cords.",
    strengths: ["Evasion", "Anti-ambush senses", "Sustained skirmishing"],
    weaknesses: ["Low armor", "Weak vs heavy bruisers"],
    counters: ["Area denial", "Enemies immune to blind"],
    allies: ["Nyla Farrah", "Pell Anaya"], rivals: ["Buck Okafor"],
    visual: {
      bodyShape: "slim", skin: "#a06a42", hair: "#2a1a12",
      primary: "#d9b98a", secondary: "#8c5a33", accent: "#f59e0b",
      headgear: "wrap", outerwear: "vest", accessory: "canteens",
      prop: "katar", effect: "heatAura",
      silhouette: "Layered scarf-wrap and sleeveless vest, brass-studded belt of canteens, wrapped boots."
    }
  },
  {
    id: "jax-mercer", order: 5, name: "Jax Mercer", nickname: "Geiger",
    title: "The Fallout Drifter", zone: "wasteland", zoneLabel: "Radioactive Wasteland",
    accent: "#c084fc", top12: true, role: "Bunker Salvager / Rad-Zone Explorer",
    backstory: "Emerged from Sector-4's Cold War vaults to scavenge collapsed eastern office towers. Calm under the steady click of a Geiger counter and unfazed by shambling hordes — he grew up measuring his life in rads.",
    personality: "Deadpan, methodical, hoards salvage and grudges equally.",
    abilityName: "Scavenge Sense",
    ability: "Highlights loot, salvage nodes, and structural weak points through rubble.",
    signatureWeapon: "Rebar-mag carbine built from vault stock.",
    strengths: ["Loot economy", "Composure under pressure", "Armor-piercing fire"],
    weaknesses: ["Average speed", "Poor diplomacy"],
    counters: ["Living-pricing: nothing to scavenge in deep wilds", "Fast melee rushers"],
    allies: ["Dax Kowalski"], rivals: ["Odessa Marek"],
    visual: {
      bodyShape: "average", skin: "#b08871", hair: "#6b7280",
      primary: "#2e2e33", secondary: "#d4b21f", accent: "#c084fc",
      headgear: "goggles", outerwear: "trench", accessory: "toolbelt",
      prop: "carbine", effect: "glowTrim",
      silhouette: "Hazmat-yellow trench coat, respirator hanging at the neck, violet goggles, hip Geiger unit."
    }
  },
  {
    id: "odessa-marek", order: 6, name: "Odessa Marek", nickname: "Choir",
    title: "The Signal Widow", zone: "loop", zoneLabel: "Chicago Loop",
    accent: "#e879f9", top12: true, role: "Broadcast Engineer / Morale Keeper",
    backstory: "Overnight radio DJ who kept Loop morale alive through the first Eclipse Night. When her tower went dark she began collecting last words on cassette — one tape for every survivor she has outlived.",
    personality: "Warm, gallows-funny; certain she will be the last voice left.",
    abilityName: "Dead Air",
    ability: "Drops a tuned static field scrambling creature senses — trackers lose trails, swarms wander.",
    signatureWeapon: "Shock baton built from a broadcast antenna that discharges stored static.",
    strengths: ["Crowd control", "Stealth utility", "Squad morale"],
    weaknesses: ["Fragile", "Static draws sandworms"],
    counters: ["Scent-hunters", "Vibration-tracked enemies"],
    allies: ["Maren Vance", "Roxana Diaz"], rivals: ["Jax Mercer", "Imani Toure"],
    visual: {
      bodyShape: "tall", skin: "#7a4a32", hair: "#1f1712",
      primary: "#3f3f46", secondary: "#52525b", accent: "#e879f9",
      headgear: "none", outerwear: "trench", accessory: "cables",
      prop: "baton", effect: "static",
      silhouette: "Tall thin figure in a cable-trimmed coat that flares like a mast; headset worn like a relic."
    }
  },
  {
    id: "buck-okafor", order: 7, name: "Buck Okafor", nickname: "Tally",
    title: "The Tollkeeper", zone: "forest", zoneLabel: "Forest / Wildlands",
    accent: "#facc15", top12: false, role: "Gatekeeper / Debt Collector",
    backstory: "Ran the West Wild Gate tollhouse before the Shattering and never left. Still keeps the ledger — every soul through his gate gets a tally mark. When the marks stopped, he went looking for them.",
    personality: "Superstitious, debt-obsessed; slow to anger, terrifying when he is.",
    abilityName: "Collect",
    ability: "Marks a target; each hit on it banks 'credit' he cashes out as one brutal counter-strike.",
    signatureWeapon: "Tollbooth sawed-off shotgun and a heavy gate-bar mace.",
    strengths: ["Burst damage", "Chokepoint defense", "Intimidating presence"],
    weaknesses: ["Slow", "Animation-locked swings", "Eats resources"],
    counters: ["Fast flankers", "Kiters who never let him bank credit"],
    allies: ["Pell Anaya"], rivals: ["Kaelen Thorne"],
    visual: {
      bodyShape: "broad", skin: "#4a2f22", hair: "#202020",
      primary: "#57534e", secondary: "#854d0e", accent: "#facc15",
      headgear: "none", outerwear: "vest", accessory: "harness",
      prop: "mace", effect: "none",
      silhouette: "Barrel-chested hulk in a reflective vest and wolf-pelt half-cape, cracked traffic-light shoulder lamp."
    }
  },
  {
    id: "ingrid-sorensen", order: 8, name: "Ingrid Sorensen", nickname: "Kiln",
    title: "The Furnace Keeper", zone: "snow", zoneLabel: "Snow / Whiteout",
    accent: "#fb923c", top12: true, role: "Ceramicist / Warmth Anchor",
    backstory: "Kiln-mistress whose studio furnace was the only heat that survived the first Whiteout. Survivors huddled inside her kiln; she is still haunted by having to choose who got in.",
    personality: "Quiet, stubbornly kind; measures people by whether they share warmth.",
    abilityName: "Emberward",
    ability: "Plants a portable brazier aura — allies inside recover stamina and gain brief fire-imbued weapons.",
    signatureWeapon: "Kiln stoker: a long iron poker and crowbar hybrid.",
    strengths: ["Zone sustain", "Team anchor", "Cold-weather endurance"],
    weaknesses: ["Stationary-dependent", "Brazier is a loud warm target"],
    counters: ["Long-range spitters", "Assassins who strike before the ward sets"],
    allies: ["Soren Halvorsen", "Fenn Aldous"], rivals: ["Jax Mercer"],
    visual: {
      bodyShape: "solid", skin: "#e8c39a", hair: "#9a5f32",
      primary: "#fafaf9", secondary: "#9a3412", accent: "#fb923c",
      headgear: "none", outerwear: "forge", accessory: "none",
      prop: "poker", effect: "heatAura",
      silhouette: "Compact dome of a figure: scorched apron, cracked ceramic mask at the hip, ember seams glowing."
    }
  },
  {
    id: "pell-anaya", order: 9, name: "Pell Anaya", nickname: "Dowser",
    title: "The Water Priest", zone: "desert", zoneLabel: "Sunscorch Desert",
    accent: "#38bdf8", top12: false, role: "Diviner / Cache Scout",
    backstory: "Could smell water a mile off — the only reason her caravan lasted. Now she blesses canteens at Mirage Oasis and charges nothing, which makes the trade guilds hate her and the thirsty love her.",
    personality: "Serene and cryptic; gives water away but hoards buried secrets.",
    abilityName: "Sunder the Veil",
    ability: "Senses hidden caches, buried tremor-threats, and cloaked enemies as faint pressure outlines.",
    signatureWeapon: "Forked divining rod that unfolds into a whip-spear.",
    strengths: ["Recon", "Anti-ambush", "Resource location"],
    weaknesses: ["Very low durability", "Senses blind while airborne or staggered"],
    counters: ["Pouncing leapers", "Enemies with no ground signature"],
    allies: ["Buck Okafor", "Zara Al-Rimal"], rivals: ["Zara Al-Rimal"],
    visual: {
      bodyShape: "slim", skin: "#8a5a3b", hair: "#1e1b4b",
      primary: "#3730a3", secondary: "#c8a97e", accent: "#38bdf8",
      headgear: "wrap", outerwear: "robe", accessory: "diviningrod",
      prop: "whipspear", effect: "none",
      silhouette: "Slim figure in indigo wraps, forked rod across the back forming a cross, brass vials clinking."
    }
  },
  {
    id: "mabel-reyes", order: 10, name: "Mabel Reyes", nickname: "Undertow",
    title: "The Ferrywoman", zone: "loop", zoneLabel: "Chicago Loop",
    accent: "#fb923c", top12: true, role: "Rescue Swimmer / River Fighter",
    backstory: "Coast Guard rescue swimmer who ran refugee ferries across the Ring River during the evacuation. Something pulled her boat under on the last run; she is the only one who came back up, and she does not say why.",
    personality: "Sardonic and fearless near water; panicky in tight interiors.",
    abilityName: "Undertow Pull",
    ability: "Grappling rope drag yanks enemies into hazards or off ledges; sets tripwire nets across river gaps.",
    signatureWeapon: "Harpoon rifle with a recovery line.",
    strengths: ["Environmental kills", "River dominance", "Unique traversal"],
    weaknesses: ["Weak on open dry ground", "Ropes need anchors", "Bunkers unnerving (lore)"],
    counters: ["Swarms", "Anchorless arenas"],
    allies: ["Maren Vance", "Vera Laukkanen"], rivals: ["Jax Mercer"],
    visual: {
      bodyShape: "average", skin: "#9c6b4f", hair: "#23180f",
      primary: "#1e3a5f", secondary: "#334155", accent: "#fb923c",
      headgear: "none", outerwear: "drysuit", accessory: "harness",
      prop: "harpoon", effect: "none",
      silhouette: "Sleek drysuit with an orange rescue harness and flotation rig; rope worn as a sash."
    }
  },
  {
    id: "emory-holloway", order: 11, name: "Emory Holloway", nickname: "Graft",
    title: "The Splicer", zone: "forest", zoneLabel: "Forest / Wildlands",
    accent: "#2dd4bf", top12: true, role: "Field Medic / Serum Alchemist",
    backstory: "Veterinarian-turned-field-medic who mixed biome remedies into serums after treating a sabretooth bite with desert aloe. Half his colleagues call it alchemy, half call it malpractice; he calls it survival.",
    personality: "Twitchy, brilliant, morbidly curious; experiments on himself first.",
    abilityName: "Hybrid Serum",
    ability: "Mixes two biome remedies into a temporary buff or volatile throwable; can stabilize bleeding allies at a resource cost.",
    signatureWeapon: "Tranquilizer dart carbine and syringe-laced knuckles.",
    strengths: ["Best healing kit", "Flexible utility", "High skill ceiling"],
    weaknesses: ["Glass cannon", "Failed mixes self-stagger"],
    counters: ["Burst assassins", "Anything interrupting the mix animation"],
    allies: ["Soren Halvorsen"], rivals: ["Ingrid Sorensen"],
    visual: {
      bodyShape: "slim", skin: "#d9b08c", hair: "#b9844a",
      primary: "#0f766e", secondary: "#cbd5e1", accent: "#2dd4bf",
      headgear: "none", outerwear: "scrubs", accessory: "vials",
      prop: "dart", effect: "glowTrim",
      silhouette: "Thin hunched figure in butchered scrubs, a bandolier of glowing serum vials as a chest halo."
    }
  },
  {
    id: "aurelia-cabral", order: 12, name: "Sister Aurelia Cabral", nickname: "Vesper",
    title: "The Bell-Ringer", zone: "loop", zoneLabel: "Chicago Loop",
    accent: "#f1f5f9", top12: true, role: "Cloistered Warden / Siege Breaker",
    backstory: "Her basilica bells rang the evacuation signal for three straight days. The bells are gone; she carries the largest clapper as a war club and still keeps the hours, forgiving the damned before she strikes.",
    personality: "Serene wrath; forgives everyone before she hits them.",
    abilityName: "Toll",
    ability: "Resonant bell-strike AoE that staggers everything nearby; on Eclipse Nights her tolling rallies the barricades.",
    signatureWeapon: "The Bell-Clapper — a massive, slow, unblockable two-handed club.",
    strengths: ["Huge AoE stagger", "Siege defense", "Morale aura"],
    weaknesses: ["Slowest character", "Predictable", "Kited by ranged"],
    counters: ["Ice boulders", "Acid spitters", "Any foe that never closes"],
    allies: ["Odessa Marek", "Pete Czerny"], rivals: [],
    visual: {
      bodyShape: "solid", skin: "#b97f5e", hair: "#2a1a12",
      primary: "#1e3a8a", secondary: "#f8fafc", accent: "#f1f5f9",
      headgear: "coif", outerwear: "robe", accessory: "bellclub",
      prop: "bellclub", effect: "none",
      silhouette: "Unmistakable triangular robe mass, white coif, steel clapper slung long across the back."
    }
  },
  {
    id: "dax-kowalski", order: 13, name: "Dax Kowalski", nickname: "Moth",
    title: "The Lantern Boy", zone: "wasteland", zoneLabel: "Radioactive Wasteland",
    accent: "#fde047", top12: true, role: "Feral Scavenger / Lure Runner",
    backstory: "Raised in Sector-4's bunkers by a dying salvage crew; named himself for the moths orbiting his lantern, the only thing he'd seen drawn to light that survives it. Nineteen, barely socialized, unkillably cheerful.",
    personality: "Manic, curious, zero social calibration; loyal as a dog once fed.",
    abilityName: "Lure",
    ability: "His lantern draws light-and-noise-sensitive creatures to a chosen point while the squad flanks.",
    signatureWeapon: "Pipe-bomb sling and a sharpened rebar javelin.",
    strengths: ["Aggro redirection", "High mobility", "Expendable decoys"],
    weaknesses: ["Very fragile", "Lantern betrays stealth", "Smart enemies ignore the bait"],
    counters: ["Scent-hunters", "Sand Ninjas"],
    allies: ["Jax Mercer", "Cinder Fox"], rivals: [],
    visual: {
      bodyShape: "small", skin: "#caa27e", hair: "#111827",
      primary: "#57534e", secondary: "#d4b21f", accent: "#fde047",
      headgear: "gasmask", outerwear: "jacket", accessory: "lantern",
      prop: "javelin", effect: "floatingLight",
      silhouette: "Scrawny figure in a tied-off hazmat suit, lantern bobbing on a pole — reads as two shapes."
    }
  },
  {
    id: "imani-toure", order: 14, name: "Colonel Imani Toure", nickname: "Bastion",
    title: "The Last Officer", zone: "loop", zoneLabel: "Chicago Loop",
    accent: "#94a3b8", top12: true, role: "National Guard Commander",
    backstory: "Ordered the bridges sealed at the cost of her own convoy still outside. The order saved the Loop; she has been trying to earn it ever since, one patrol and one apology never spoken at a time.",
    personality: "Iron discipline over deep guilt; speaks in orders even when asking for salt.",
    abilityName: "Hold the Line",
    ability: "Deploys a directional shield-slat barricade and rallies allies with brief damage resistance.",
    signatureWeapon: "Breach shotgun and a ballistic shield gauntlet on her prosthetic arm.",
    strengths: ["Team protection", "Chokepoint control", "Military gear synergy"],
    weaknesses: ["Barricade makes her a target", "Slow repositioning", "Won't abandon an ally"],
    counters: ["Leapers", "Sandworms — anything going over or under the line"],
    allies: ["Gus Meeks", "Pete Czerny"], rivals: ["Odessa Marek", "Roxana Diaz"],
    visual: {
      bodyShape: "broad", skin: "#5a3a2a", hair: "#2f2a25",
      primary: "#334155", secondary: "#1e293b", accent: "#94a3b8",
      headgear: "none", outerwear: "armor", accessory: "prosthetic",
      prop: "shotgun", effect: "none",
      silhouette: "Squared rigid shoulders, one-arm asymmetry, medals melted into buckshot on the bandolier."
    }
  },
  {
    id: "fenn-aldous", order: 15, name: "Fenn Aldous", nickname: "Ten-Stitch",
    title: "The Patchwork Trapper", zone: "forest", zoneLabel: "Forest / Wildlands",
    accent: "#a3e635", top12: false, role: "Armorer / Snarewright",
    backstory: "Wilderness seamster who survived by wearing the land — coat sewn from raptor feather-shafts, wolf pelts, thermal lining, and sailcloth. Says you can tell everything about a person by their mending.",
    personality: "Gentle, obsessive; rates everyone by stitch quality and talks to his coat.",
    abilityName: "Field Splice",
    ability: "Repairs armor mid-fight, patches allies, and sets stitched snares that bind large enemies.",
    signatureWeapon: "The Needle — a meter-long harpoon-awl on a thread line that stitches enemies to terrain.",
    strengths: ["Squad sustain", "Bind utility", "Armor economy"],
    weaknesses: ["No burst damage", "Material-dependent"],
    counters: ["Fire", "Acid — anything that shreds his patches"],
    allies: ["Ingrid Sorensen"], rivals: ["Deacon Okoye"],
    visual: {
      bodyShape: "average", skin: "#c89a78", hair: "#8a3f24",
      primary: "#3f5136", secondary: "#6b4f2f", accent: "#a3e635",
      headgear: "hood", outerwear: "patchwork", accessory: "none",
      prop: "needle", effect: "none",
      silhouette: "Shaggy patchwork greatcoat flapping like a flag in a storm, dagger-sized needle at the throat."
    }
  },
  {
    id: "roxana-diaz", order: 16, name: "Roxana Diaz", nickname: "Overpass",
    title: "The Signal Thief", zone: "loop", zoneLabel: "Chicago Loop",
    accent: "#22d3ee", top12: false, role: "Electrician / Pirate Broadcaster",
    backstory: "Pre-Shattering electrician who hijacked the Loop's neon grid to run guerrilla broadcasts during the siege. The Crown Spire wants her head; the survivors want her shows. She happily supplies the latter.",
    personality: "Loud, defiant adrenaline junkie; treats the apocalypse as pirate radio.",
    abilityName: "Blackout / Blaze",
    ability: "Taps powered structures to darken a zone for stealth or overload lights into blinding flashes; can wake dead devices.",
    signatureWeapon: "Arc pistol built from a substation capacitor.",
    strengths: ["Light control", "Mass blinds", "Device hacking"],
    weaknesses: ["Dead kit where there is no power grid"],
    counters: ["Deep wilderness", "Scent-trackers", "Static fields"],
    allies: ["Odessa Marek"], rivals: ["Imani Toure"],
    visual: {
      bodyShape: "slim", skin: "#a97753", hair: "#111827",
      primary: "#18181b", secondary: "#27272a", accent: "#22d3ee",
      headgear: "none", outerwear: "jacket", accessory: "toolbelt",
      prop: "arcpistol", effect: "glowTrim",
      silhouette: "Ordinary frame until she lights up — electroluminescent seams turn her into a walking billboard."
    }
  },
  {
    id: "huo-shen", order: 17, name: "Huo Shen", nickname: "Ashfall",
    title: "The Fire Watcher", zone: "forest", zoneLabel: "Forest / Wildlands",
    accent: "#f87171", top12: false, role: "Lookout / Early Warning",
    backstory: "Wildfire lookout who watched the Shattering paint the horizon four colors at once. He has barely come down from the Ranger Tower since — keeping the fire watch, he says, in case it happens again.",
    personality: "Withdrawn hypervigilant; sees everything, communicates by pointing.",
    abilityName: "Overwatch",
    ability: "While stationary, marks all visible enemies, caches, and hazards; smoke-reading predicts stampedes and tremors seconds early.",
    signatureWeapon: "Red wildland pulaski axe and a flare revolver.",
    strengths: ["Information dominance", "Early warning", "Anti-ambush"],
    weaknesses: ["Must be still to overwatch", "Blind in whiteouts and bunkers"],
    counters: ["Sight-line denial", "Fast closers"],
    allies: ["Kaelen Thorne"], rivals: ["Pell Anaya", "Ino Te Kanawa"],
    visual: {
      bodyShape: "tall", skin: "#c58a63", hair: "#6b7280",
      primary: "#a16207", secondary: "#57534e", accent: "#f87171",
      headgear: "none", outerwear: "jacket", accessory: "none",
      prop: "pulaski", effect: "none",
      silhouette: "Stork-thin figure in smoke-stained yellow, binocular harness, axe over one shoulder, always facing out."
    }
  },
  {
    id: "vera-laukkanen", order: 18, name: "Vera Laukkanen", nickname: "Snowdrift",
    title: "The Ice Diver", zone: "snow", zoneLabel: "Snow / Whiteout",
    accent: "#67e8f9", top12: false, role: "Sub-Ice Salvager",
    backstory: "Free-dives the flooded tunnels beneath the frozen shelf for pre-Shattering caches. She surfaced once to find the world changed and simply kept diving — the cold dark down there is honest.",
    personality: "Laconic, self-contained; trusts breath discipline over people.",
    abilityName: "Below",
    ability: "Submerges through ice, water, or deep snow, vanishing briefly to reposition or escape.",
    signatureWeapon: "Bangstick — a shotgun-tipped diving pole.",
    strengths: ["Ambush and escape", "Terrain shortcuts"],
    weaknesses: ["Needs terrain", "Useless on open sand or asphalt"],
    counters: ["Diggers and tremor-sensors", "Indoor arenas"],
    allies: ["Mabel Reyes"], rivals: [],
    visual: {
      bodyShape: "slim", skin: "#e5b898", hair: "#e7d3a1",
      primary: "#dbeafe", secondary: "#1d4ed8", accent: "#67e8f9",
      headgear: "hood", outerwear: "drysuit", accessory: "harness",
      prop: "bangstick", effect: "coldAura",
      silhouette: "Sleek white-blue exposure suit, weighted belt, crampons worn everywhere — a diver out of water."
    }
  },
  {
    id: "nyla-farrah", order: 19, name: "Nyla Farrah", nickname: "Whetstone",
    title: "The Blade-Wright", zone: "desert", zoneLabel: "Sunscorch Desert",
    accent: "#fbbf24", top12: false, role: "Forge Apprentice / Arms Dealer",
    backstory: "Grinds scavenged steel into competition-grade blades in the ruined bazaars and sells to the highest bidder — including, once, the Sand Ninjas, a fact she neither confirms nor denies.",
    personality: "Shrewd, unbothered, prices everything including friendship.",
    abilityName: "Hone",
    ability: "Squad-wide melee sharpness buff; repairs and tempers blades mid-fight at her grindstone.",
    signatureWeapon: "Paired Damascus-pattern kukris.",
    strengths: ["Squad melee support", "Weapon sustain"],
    weaknesses: ["Useless to gun-heavy squads", "Mid-range only"],
    counters: ["Disarms", "Ranged kiting"],
    allies: ["Zara Al-Rimal"], rivals: ["the Sand Ninjas"],
    visual: {
      bodyShape: "compact", skin: "#7c4a2d", hair: "#17110c",
      primary: "#78350f", secondary: "#451a03", accent: "#fbbf24",
      headgear: "wrap", outerwear: "forge", accessory: "grindstone",
      prop: "kukri", effect: "heatAura",
      silhouette: "Sleeveless forge leathers, spark-flecked braids, grinding wheel strapped to her back like a shield."
    }
  },
  {
    id: "ino-te-kanawa", order: 20, name: "Ino Te Kanawa", nickname: "Marrow",
    title: "The Echo Stalker", zone: "forest", zoneLabel: "Forest / Wildlands",
    accent: "#34d399", top12: false, role: "Bush Sniper / Canopy Listener",
    backstory: "Hunted invasive raptors by listening to the canopy rather than watching it. Killed a sabretooth at four hundred meters and wears one of its fangs — the rest of the skull became her calling card.",
    personality: "Still, patient, unnervingly calm; speaks rarely and softly.",
    abilityName: "Whisper",
    ability: "Near-total stealth while still; pings one marked target's position through sound alone.",
    signatureWeapon: "Suppressed bolt-action rifle wrapped in cord, and a bone knife.",
    strengths: ["First-strike kills", "Silent scouting"],
    weaknesses: ["Helpless once revealed", "No area damage"],
    counters: ["Tremor sense", "Scent hunters", "AoE spam"],
    allies: ["Kaelen Thorne"], rivals: ["Huo Shen"],
    visual: {
      bodyShape: "slim", skin: "#8a5a3b", hair: "#111827",
      primary: "#365314", secondary: "#1a2e05", accent: "#34d399",
      headgear: "hood", outerwear: "ghillie", accessory: "none",
      prop: "rifle", effect: "shadow",
      silhouette: "Barely one — a brush-textured ghillie mass with a thin rifle line; designed to be unreadable."
    }
  }
];