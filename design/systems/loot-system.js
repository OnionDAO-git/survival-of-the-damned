// Diverse, Outer-Biome-Focused Loot & Spawn System
// Zero imports. Standalone ES module.
// Contract: export function createLootSystem(THREE, scene, terrainHeight)
// Returns: { spawns, update(dt, t, playerPos, onPickup), setVisible(bool) }
// Performance: zero per-frame allocations in update(), shared geometries & materials across all pedestals, beams & icons.

const RARITY_ORDER = ['common', 'rare', 'epic', 'legendary'];

const RARITY_COLORS = {
  common: '#94a3b8',
  rare: '#38bdf8',
  epic: '#c084fc',
  legendary: '#f59e0b'
};

const RARITY_VISUALS = {
  common: {
    beamHeight: 3.0,
    beamTopR: 0.08,
    beamBotR: 0.34,
    beamOpacity: 0.14,
    ringRadius: 1.05,
    padScale: 0.88,
    orbCount: 0,
    floatHeight: 1.65,
    spinSpeed: 1.15
  },
  rare: {
    beamHeight: 5.4,
    beamTopR: 0.12,
    beamBotR: 0.48,
    beamOpacity: 0.22,
    ringRadius: 1.22,
    padScale: 1.0,
    orbCount: 2,
    floatHeight: 1.95,
    spinSpeed: 1.45
  },
  epic: {
    beamHeight: 7.4,
    beamTopR: 0.16,
    beamBotR: 0.6,
    beamOpacity: 0.28,
    ringRadius: 1.36,
    padScale: 1.08,
    orbCount: 3,
    floatHeight: 2.15,
    spinSpeed: 1.75
  },
  legendary: {
    beamHeight: 10.2,
    beamTopR: 0.2,
    beamBotR: 0.78,
    beamOpacity: 0.34,
    ringRadius: 1.52,
    padScale: 1.18,
    orbCount: 4,
    floatHeight: 2.4,
    spinSpeed: 2.05
  }
};

const PICKUP_RADIUS = 2.8;
const PICKUP_RADIUS_SQ = PICKUP_RADIUS * PICKUP_RADIUS;
const TWO_PI = Math.PI * 2;

// ---------------------------------------------------------------------------
// LOOT SPAWN TABLE
// - Chicago Loop (Center): Common starter kit + compact 35s throwable resupply drops (ZERO Rare/Epic/Legendary!).
// - 4 Outer Biomes: 16 diverse Rare, Epic, and Legendary spawns (4 per biome, keeping ALL Legendaries in outer biomes)
//   + compact 35s Frag, Flashbang, and Molotov resupply crates across ALL 5 zones.
// ---------------------------------------------------------------------------
const LOOT_DEFINITIONS = [
  // === CHICAGO LOOP (CENTER) — COMMON STARTER & FAST THROWABLE RESUPPLY ONLY ===
  {
    id: 'loot-loop-starter-kit',
    name: 'Electrified Rail Baton + Meds',
    category: 'weapon',
    rarity: 'common',
    zone: 'loop',
    callout: 'Crown Plaza Esplanade',
    timerSec: 40,
    pos: [3.4, 0, 10.4],
    role: 'Basic Loop melee baton and emergency med stims — venture past the bridges for snipers, heavy guns, and high-tier melee.'
  },
  {
    id: 'loot-loop-utility-pack',
    name: 'Grapple + Frag Pack',
    category: 'throwable',
    rarity: 'common',
    zone: 'loop',
    callout: 'Skybridge Transit Perch',
    timerSec: 45,
    pos: [-9.8, 0, -5.8],
    role: 'Entry-level rooftop grapple and basic frag grenades for clearing downtown chokepoints and crossing the moat.'
  },
  {
    id: 'loot-loop-flashbang-crate',
    name: 'Flashbang Resupply Crate',
    category: 'throwable',
    rarity: 'common',
    zone: 'loop',
    callout: 'Northeast Transit Plaza',
    timerSec: 35,
    compact: true,
    pos: [8.8, 0, -8.2],
    role: 'Fast-respawning compact Flashbang crate for breaking bridge ambushes and downtown street holds.'
  },
  {
    id: 'loot-loop-molotov-crate',
    name: 'Molotov Resupply Crate',
    category: 'throwable',
    rarity: 'common',
    zone: 'loop',
    callout: 'Southwest Arcade Curb',
    timerSec: 35,
    compact: true,
    pos: [-8.4, 0, 8.6],
    role: 'Fast-respawning compact Molotov crate for sealing off Loop alleys and moat approaches with fire trails.'
  },

  // === FOREST / WILDLANDS (WEST) — 4 OUTER SPAWNS + 2 COMPACT 35s THROWABLE DROPS ===
  {
    id: 'loot-forest-heavy-shotgun',
    name: 'Heavy Shotgun',
    category: 'weapon',
    rarity: 'epic',
    zone: 'forest',
    callout: 'Sunken Temple Altar',
    timerSec: 90,
    pos: [-43.5, 0, 8.5],
    role: 'High-impact CQC scattergun dominating temple ruins and dense wildlands ambush cover.'
  },
  {
    id: 'loot-forest-compound-bow',
    name: 'Compound Bow',
    category: 'weapon',
    rarity: 'rare',
    zone: 'forest',
    callout: 'Ranger Lookout Ridge',
    timerSec: 75,
    pos: [-32.5, 0, -10.5],
    role: 'Silent high-tension hunter bow that drops targets without provoking nearby Raptor packs.'
  },
  {
    id: 'loot-forest-bone-cleaver',
    name: 'Primal Bone Cleaver (Melee)',
    category: 'weapon',
    rarity: 'rare',
    zone: 'forest',
    callout: 'Timber Wolf Clearing',
    timerSec: 80,
    pos: [-27.0, 0, 11.0],
    role: 'Heavy curved wildlands melee cleaver with wide cleave arcs against stalking Sabretooths and Raptors.'
  },
  {
    id: 'loot-forest-adrenaline-surge',
    name: 'Adrenaline Surge + Flashbangs',
    category: 'consumable',
    rarity: 'epic',
    zone: 'forest',
    callout: 'Deep Canopy Hollow',
    timerSec: 95,
    pos: [-49.0, 0, -14.0],
    role: 'Bio-stimulant injector plus concussive Flashbangs for instant sprint speed and pack disengages.'
  },
  {
    id: 'loot-forest-frag-crate',
    name: 'Frag Resupply Crate',
    category: 'throwable',
    rarity: 'common',
    zone: 'forest',
    callout: 'West Bridge Trailhead',
    timerSec: 35,
    compact: true,
    pos: [-26.5, 0, -3.5],
    role: 'Compact 35s Frag resupply crate right past the West Bridge for clearing ambush foliage and Raptor packs.'
  },
  {
    id: 'loot-forest-molotov-crate',
    name: 'Molotov Resupply Crate',
    category: 'throwable',
    rarity: 'common',
    zone: 'forest',
    callout: 'Mossy Overgrowth Stash',
    timerSec: 35,
    compact: true,
    pos: [-36.5, 0, 1.5],
    role: 'Compact 35s Molotov crate tucked along the central forest trail to zone out charging wildlands predators.'
  },

  // === SNOW / WHITEOUT (NORTH) — 4 OUTER SPAWNS + 3 COMPACT 35s THROWABLE DROPS ===
  {
    id: 'loot-snow-rail-sniper',
    name: 'Rail Sniper Rifle',
    category: 'weapon',
    rarity: 'legendary',
    zone: 'snow',
    callout: 'Arctic Radome Overlook',
    timerSec: 135,
    pos: [-5.5, 0, -40.5],
    role: 'Electromagnetic rail sniper controlling the longest sightlines on the map from exposed glacial high ground.'
  },
  {
    id: 'loot-snow-cryo-carbine',
    name: 'Cryo Carbine',
    category: 'weapon',
    rarity: 'epic',
    zone: 'snow',
    callout: 'Glacier Crevasse Rim',
    timerSec: 105,
    pos: [14.0, 0, -45.0],
    role: 'Sub-zero precision rifle that chills targets and slows rushing squads across open ice shelves.'
  },
  {
    id: 'loot-snow-cryo-overshield',
    name: 'Cryo Overshield',
    category: 'armor',
    rarity: 'epic',
    zone: 'snow',
    callout: 'Habitat Airlock Deck',
    timerSec: 110,
    pos: [8.0, 0, -32.0],
    role: 'Thermal-insulated energy barrier absorbing heavy burst damage and pausing whiteout hypothermia.'
  },
  {
    id: 'loot-snow-ice-axe',
    name: 'Frost Ice Axe (Melee)',
    category: 'weapon',
    rarity: 'rare',
    zone: 'snow',
    callout: 'West Ice-Shelf Outpost',
    timerSec: 70,
    pos: [-16.5, 0, -31.5],
    role: 'Fast-swinging alpine melee axe that shatters shields and staggers Polar Bears and Yetis up close.'
  },
  {
    id: 'loot-snow-frag-crate',
    name: 'Frag Resupply Crate',
    category: 'throwable',
    rarity: 'common',
    zone: 'snow',
    callout: 'Radome Approach Cache',
    timerSec: 35,
    compact: true,
    pos: [3.5, 0, -36.5],
    role: 'Compact 35s Frag crate supplying explosive breach power below the Arctic Radome sniping ridge.'
  },
  {
    id: 'loot-snow-flashbang-crate',
    name: 'Flashbang Resupply Crate',
    category: 'throwable',
    rarity: 'common',
    zone: 'snow',
    callout: 'Frostbite Ridge Cache',
    timerSec: 35,
    compact: true,
    pos: [-11.5, 0, -29.0],
    role: 'Compact 35s Flashbang crate ideal for blinding snipers holding the North Bridge and glacial overlooks.'
  },
  {
    id: 'loot-snow-molotov-crate',
    name: 'Molotov Resupply Crate',
    category: 'throwable',
    rarity: 'common',
    zone: 'snow',
    callout: 'Glacier Thermal Stash',
    timerSec: 35,
    compact: true,
    pos: [15.5, 0, -35.5],
    role: 'Compact 35s thermal Molotov crate cutting blazing denial lines across the frozen eastern snowfields.'
  },

  // === SUNSCORCH DESERT (SOUTH) — 4 OUTER SPAWNS + 2 COMPACT 35s THROWABLE DROPS ===
  {
    id: 'loot-desert-longshot-sniper',
    name: 'Anti-Materiel Longshot Sniper',
    category: 'weapon',
    rarity: 'legendary',
    zone: 'desert',
    callout: 'Great Pyramid Apex',
    timerSec: 130,
    pos: [6.5, 0, 48.0],
    role: 'Heavy-caliber bolt sniper punching clean through armored targets across the southern dune sea.'
  },
  {
    id: 'loot-desert-scimitar',
    name: 'Desert Scimitar Katana (Melee)',
    category: 'weapon',
    rarity: 'epic',
    zone: 'desert',
    callout: 'Sphinx Shadow Basin',
    timerSec: 85,
    pos: [-11.5, 0, 38.0],
    role: 'Razor-fast Sand Ninja melee blade with lunging dash-slash momentum.'
  },
  {
    id: 'loot-desert-molotovs',
    name: 'Molotov Fire-Wall Pack',
    category: 'throwable',
    rarity: 'epic',
    zone: 'desert',
    callout: 'Sunscorch Oasis Palms',
    timerSec: 90,
    pos: [16.5, 0, 31.5],
    role: 'Directional Molotovs that shatter into a blazing trail/wall of fire sealing off oasis lanes.'
  },
  {
    id: 'loot-desert-flashbangs',
    name: 'Flashbang Tactical Satchel',
    category: 'throwable',
    rarity: 'rare',
    zone: 'desert',
    callout: 'Caravan Ruin Shade',
    timerSec: 75,
    pos: [-4.0, 0, 27.5],
    role: 'High-intensity concussive Flashbangs blinding Sand Ninjas and rival squads.'
  },
  {
    id: 'loot-desert-frag-crate',
    name: 'Frag Resupply Crate',
    category: 'throwable',
    rarity: 'common',
    zone: 'desert',
    callout: 'Dune Corridor Drop',
    timerSec: 35,
    compact: true,
    pos: [-1.5, 0, 36.5],
    role: 'Compact 35s Frag resupply drop between the South Bridge and Great Pyramid for constant skirmish ordnance.'
  },
  {
    id: 'loot-desert-molotov-crate',
    name: 'Molotov Resupply Crate',
    category: 'throwable',
    rarity: 'common',
    zone: 'desert',
    callout: 'West Dune Fuel Cache',
    timerSec: 35,
    compact: true,
    pos: [-15.5, 0, 29.5],
    role: 'Compact 35s Molotov crate guarding the western desert flank with fast-respawning fire trails.'
  },

  // === RADIOACTIVE WASTELAND (EAST) — 4 OUTER SPAWNS + 2 COMPACT 35s THROWABLE DROPS ===
  {
    id: 'loot-wasteland-spnkr-rocket',
    name: 'SPNKr Rocket Launcher',
    category: 'weapon',
    rarity: 'legendary',
    zone: 'wasteland',
    callout: 'Ground Zero Crater',
    timerSec: 165,
    pos: [42.0, 0, -2.0],
    role: 'Twin-tube power launcher with the highest burst damage on the map; fiercely contested inside active fallout.'
  },
  {
    id: 'loot-wasteland-plasma-heavy',
    name: 'Plasma Heavy',
    category: 'weapon',
    rarity: 'legendary',
    zone: 'wasteland',
    callout: 'Sector-4 Bunker Vault',
    timerSec: 150,
    pos: [36.5, 0, 14.5],
    role: 'Overcharged plasma repeater built to melt mutant hordes and armored pushers inside tight bunker corridors.'
  },
  {
    id: 'loot-wasteland-rad-sledge',
    name: 'Rad-Sledgehammer (Melee)',
    category: 'weapon',
    rarity: 'epic',
    zone: 'wasteland',
    callout: 'Collapsed Office Ruin',
    timerSec: 100,
    pos: [31.5, 0, -13.0],
    role: 'Crushing irradiated heavy melee hammer that launches Zombies and Ghouls with massive knockback.'
  },
  {
    id: 'loot-wasteland-rad-scrubber',
    name: 'Rad-Scrubber Suit + Molotovs',
    category: 'armor',
    rarity: 'epic',
    zone: 'wasteland',
    callout: 'Fallout Perimeter Sluice',
    timerSec: 100,
    pos: [49.5, 0, 6.0],
    role: 'Sealed hazmat exosuit bundled with directional Molotovs for sustained eastern crater control.'
  },
  {
    id: 'loot-wasteland-frag-crate',
    name: 'Frag Resupply Crate',
    category: 'throwable',
    rarity: 'common',
    zone: 'wasteland',
    callout: 'Crater Rim Munitions',
    timerSec: 35,
    compact: true,
    pos: [33.0, 0, -5.5],
    role: 'Compact 35s Frag crate on the crater approach for blasting mutant clusters and contesting the SPNKr drop.'
  },
  {
    id: 'loot-wasteland-flashbang-crate',
    name: 'Flashbang Resupply Crate',
    category: 'throwable',
    rarity: 'common',
    zone: 'wasteland',
    callout: 'Bunker Approach Drop',
    timerSec: 35,
    compact: true,
    pos: [33.5, 0, 9.5],
    role: 'Compact 35s Flashbang crate outside Sector-4 Bunker for breaching heavy-weapon defenders.'
  }
];

// Zero-allocation player XZ extractor writing into reusable scratch target.
function readPlayerXZ(playerPos, out) {
  if (!playerPos) return false;
  if (Array.isArray(playerPos)) {
    const len = playerPos.length;
    if (len >= 3) {
      const x = Number(playerPos[0]);
      const z = Number(playerPos[2]);
      if (Number.isFinite(x) && Number.isFinite(z)) {
        out.x = x;
        out.z = z;
        return true;
      }
      return false;
    }
    if (len === 2) {
      const x = Number(playerPos[0]);
      const z = Number(playerPos[1]);
      if (Number.isFinite(x) && Number.isFinite(z)) {
        out.x = x;
        out.z = z;
        return true;
      }
      return false;
    }
    return false;
  }
  if (typeof playerPos === 'object') {
    const x = Number(playerPos.x);
    const z = Number(playerPos.z);
    if (Number.isFinite(x) && Number.isFinite(z)) {
      out.x = x;
      out.z = z;
      return true;
    }
  }
  return false;
}

function createCategoryIcon(THREE, category, sharedMats, tierMats, iconGeos) {
  const iconGroup = new THREE.Group();
  const glowMat = tierMats.glowMat;
  const trimMat = tierMats.trimMat;

  if (category === 'weapon') {
    // Stylized low-poly weapon silhouette (receiver + barrel + grip + glowing core)
    const receiver = new THREE.Mesh(iconGeos.weaponReceiver, sharedMats.darkMetal);
    iconGroup.add(receiver);

    const barrel = new THREE.Mesh(iconGeos.weaponBarrel, sharedMats.steelTrim);
    barrel.rotation.z = Math.PI * 0.5;
    barrel.position.set(0.72, 0.04, 0);
    iconGroup.add(barrel);

    const grip = new THREE.Mesh(iconGeos.weaponGrip, sharedMats.darkMetal);
    grip.position.set(-0.22, -0.22, 0);
    grip.rotation.z = 0.28;
    iconGroup.add(grip);

    const core = new THREE.Mesh(iconGeos.weaponCore, glowMat);
    core.position.set(0.12, 0.05, 0);
    iconGroup.add(core);

    const sight = new THREE.Mesh(iconGeos.weaponSight, trimMat);
    sight.position.set(-0.08, 0.19, 0);
    iconGroup.add(sight);

    iconGroup.rotation.z = 0.22;
  } else if (category === 'armor') {
    // Stylized hexagonal energy shield / armor plate
    const plate = new THREE.Mesh(iconGeos.armorPlate, sharedMats.darkMetal);
    plate.rotation.x = Math.PI * 0.5;
    iconGroup.add(plate);

    const corePlate = new THREE.Mesh(iconGeos.armorCore, glowMat);
    corePlate.rotation.x = Math.PI * 0.5;
    iconGroup.add(corePlate);

    const rim = new THREE.Mesh(iconGeos.armorRim, trimMat);
    iconGroup.add(rim);
  } else if (category === 'throwable') {
    // Stylized tactical grenade / seismic canister
    const body = new THREE.Mesh(iconGeos.throwBody, sharedMats.darkMetal);
    iconGroup.add(body);

    const band = new THREE.Mesh(iconGeos.throwBand, glowMat);
    iconGroup.add(band);

    const cap = new THREE.Mesh(iconGeos.throwCap, sharedMats.steelTrim);
    cap.position.y = 0.36;
    iconGroup.add(cap);

    const pin = new THREE.Mesh(iconGeos.throwPin, trimMat);
    pin.position.set(0.14, 0.42, 0);
    iconGroup.add(pin);

    iconGroup.rotation.z = -0.32;
  } else {
    // Relic / Consumable: glowing bio-stim crystal vial
    const vial = new THREE.Mesh(iconGeos.vialBody, glowMat);
    vial.scale.set(0.75, 1.3, 0.75);
    iconGroup.add(vial);

    const topCap = new THREE.Mesh(iconGeos.vialTopCap, sharedMats.steelTrim);
    topCap.position.y = 0.48;
    iconGroup.add(topCap);

    const botCap = new THREE.Mesh(iconGeos.vialBotCap, sharedMats.steelTrim);
    botCap.position.y = -0.48;
    iconGroup.add(botCap);

    const crossRing = new THREE.Mesh(iconGeos.vialRing, trimMat);
    crossRing.rotation.x = Math.PI * 0.35;
    iconGroup.add(crossRing);
  }

  return iconGroup;
}

export function createLootSystem(THREE, scene, terrainHeight) {
  const getY = typeof terrainHeight === 'function' ? terrainHeight : () => 0.9;

  const rootGroup = new THREE.Group();
  rootGroup.name = 'LootSpawnSystem';
  if (scene && typeof scene.add === 'function') {
    scene.add(rootGroup);
  }

  // Shared metallic materials across ALL pedestals & icons
  const sharedMats = {
    padBase: new THREE.MeshStandardMaterial({
      color: '#182234',
      roughness: 0.72,
      metalness: 0.42,
      flatShading: true
    }),
    padDeck: new THREE.MeshStandardMaterial({
      color: '#26344a',
      roughness: 0.55,
      metalness: 0.52,
      flatShading: true
    }),
    darkMetal: new THREE.MeshStandardMaterial({
      color: '#1e293b',
      roughness: 0.48,
      metalness: 0.65,
      flatShading: true
    }),
    steelTrim: new THREE.MeshStandardMaterial({
      color: '#94a3b8',
      roughness: 0.35,
      metalness: 0.72,
      flatShading: true
    })
  };

  // Shared pedestal, orb, shockwave & recharge disc geometries
  const baseGeo = new THREE.CylinderGeometry(1.06, 1.32, 0.24, 6);
  const deckGeo = new THREE.CylinderGeometry(0.86, 0.96, 0.08, 6);
  const orbGeo = new THREE.OctahedronGeometry(0.14, 0);
  const shockGeo = new THREE.TorusGeometry(1.15, 0.09, 6, 24);
  const rechargeDiscGeo = new THREE.CircleGeometry(0.76, 18);

  // Shared category icon geometries (reused across all 29 spawns)
  const iconGeos = {
    weaponReceiver: new THREE.BoxGeometry(0.95, 0.26, 0.22),
    weaponBarrel: new THREE.CylinderGeometry(0.065, 0.075, 0.72, 6),
    weaponGrip: new THREE.BoxGeometry(0.16, 0.34, 0.16),
    weaponCore: new THREE.BoxGeometry(0.42, 0.14, 0.26),
    weaponSight: new THREE.BoxGeometry(0.24, 0.1, 0.12),
    armorPlate: new THREE.CylinderGeometry(0.56, 0.44, 0.18, 6),
    armorCore: new THREE.CylinderGeometry(0.36, 0.28, 0.24, 6),
    armorRim: new THREE.TorusGeometry(0.52, 0.06, 6, 6),
    throwBody: new THREE.CylinderGeometry(0.28, 0.28, 0.62, 8),
    throwBand: new THREE.CylinderGeometry(0.31, 0.31, 0.18, 8),
    throwCap: new THREE.CylinderGeometry(0.18, 0.24, 0.14, 8),
    throwPin: new THREE.TorusGeometry(0.11, 0.03, 6, 12),
    vialBody: new THREE.OctahedronGeometry(0.4, 0),
    vialTopCap: new THREE.CylinderGeometry(0.18, 0.24, 0.14, 6),
    vialBotCap: new THREE.CylinderGeometry(0.24, 0.18, 0.14, 6),
    vialRing: new THREE.TorusGeometry(0.44, 0.045, 6, 16)
  };

  // Shared per-rarity geometries & materials (4 tiers instead of duplicating per spawn)
  const tierCache = Object.create(null);
  const tierList = [];

  for (let r = 0; r < RARITY_ORDER.length; r++) {
    const rarity = RARITY_ORDER[r];
    const color = RARITY_COLORS[rarity];
    const vis = RARITY_VISUALS[rarity];
    const isEpicOrLegend = rarity === 'epic' || rarity === 'legendary';

    const shockPool = [
      new THREE.MeshBasicMaterial({
        color,
        transparent: true,
        opacity: 0,
        blending: THREE.AdditiveBlending,
        depthWrite: false
      }),
      new THREE.MeshBasicMaterial({
        color,
        transparent: true,
        opacity: 0,
        blending: THREE.AdditiveBlending,
        depthWrite: false
      })
    ];

    const tier = {
      rarity,
      vis,
      phaseOffset: r * 1.13,
      ringGeo: new THREE.TorusGeometry(vis.ringRadius, 0.085, 8, 28),
      beamGeo: new THREE.CylinderGeometry(vis.beamTopR, vis.beamBotR, vis.beamHeight, 10, 1, true),
      outerHaloGeo: isEpicOrLegend
        ? new THREE.TorusGeometry(vis.ringRadius + 0.34, 0.04, 6, 28)
        : null,
      ringReadyMat: new THREE.MeshStandardMaterial({
        color,
        emissive: color,
        emissiveIntensity: 1.5,
        roughness: 0.25,
        metalness: 0.2,
        transparent: true,
        opacity: 0.96
      }),
      ringCooldownMat: new THREE.MeshStandardMaterial({
        color,
        emissive: color,
        emissiveIntensity: 0.22,
        roughness: 0.45,
        metalness: 0.25,
        transparent: true,
        opacity: 0.42
      }),
      beamMat: new THREE.MeshBasicMaterial({
        color,
        transparent: true,
        opacity: vis.beamOpacity,
        blending: THREE.AdditiveBlending,
        side: THREE.DoubleSide,
        depthWrite: false
      }),
      glowMat: new THREE.MeshStandardMaterial({
        color: '#ffffff',
        emissive: color,
        emissiveIntensity: 1.65,
        roughness: 0.22,
        metalness: 0.25,
        flatShading: true
      }),
      trimMat: new THREE.MeshStandardMaterial({
        color,
        emissive: color,
        emissiveIntensity: 0.85,
        roughness: 0.3,
        metalness: 0.5,
        flatShading: true
      }),
      rechargeMat: new THREE.MeshBasicMaterial({
        color,
        transparent: true,
        opacity: 0.26,
        blending: THREE.AdditiveBlending,
        side: THREE.DoubleSide,
        depthWrite: false
      }),
      outerHaloMat: isEpicOrLegend
        ? new THREE.MeshBasicMaterial({
            color,
            transparent: true,
            opacity: rarity === 'legendary' ? 0.65 : 0.42,
            blending: THREE.AdditiveBlending,
            depthWrite: false
          })
        : null,
      orbMat: vis.orbCount > 0
        ? new THREE.MeshBasicMaterial({
            color,
            transparent: true,
            opacity: 0.88,
            blending: THREE.AdditiveBlending,
            depthWrite: false
          })
        : null,
      shockPool,
      shockCursor: 0
    };

    tierCache[rarity] = tier;
    tierList.push(tier);
  }

  const spawns = [];
  const entries = [];

  for (let i = 0; i < LOOT_DEFINITIONS.length; i++) {
    const def = LOOT_DEFINITIONS[i];
    const rarity = RARITY_COLORS[def.rarity] ? def.rarity : 'common';
    const tierColor = RARITY_COLORS[rarity];
    const tier = tierCache[rarity];
    const vis = tier.vis;
    const compact = Boolean(def.compact);
    const scaleFactor = compact ? 0.78 : 1.0;

    const sx = def.pos[0];
    const sz = def.pos[2];
    const groundY = getY(sx, sz);

    const spawnObj = {
      id: def.id,
      name: def.name,
      weapon: def.name,
      category: def.category,
      rarity,
      zone: def.zone,
      callout: def.callout,
      timerSec: def.timerSec,
      respawnTime: def.timerSec,
      remainingSec: 0,
      respawnTimer: 0,
      available: true,
      compact,
      pos: [sx, 0, sz],
      tierColor,
      role: def.role
    };
    spawns.push(spawnObj);

    // Build 3D beacon pad grounded on terrainHeight(x, z) using shared geometries & materials
    const padGroup = new THREE.Group();
    padGroup.name = `LootPad_${def.id}`;
    padGroup.position.set(sx, groundY + 0.1, sz);

    const padScale = vis.padScale * scaleFactor;

    // Hexagonal armored pedestal
    const baseMesh = new THREE.Mesh(baseGeo, sharedMats.padBase);
    baseMesh.scale.set(padScale, compact ? 0.85 : 1, padScale);
    baseMesh.castShadow = true;
    baseMesh.receiveShadow = true;
    padGroup.add(baseMesh);

    const deckMesh = new THREE.Mesh(deckGeo, sharedMats.padDeck);
    deckMesh.scale.set(padScale, 1, padScale);
    deckMesh.position.y = compact ? 0.12 : 0.14;
    deckMesh.receiveShadow = true;
    padGroup.add(deckMesh);

    // Shared glowing rarity energy ring
    const ringMesh = new THREE.Mesh(tier.ringGeo, tier.ringReadyMat);
    ringMesh.rotation.x = Math.PI * 0.5;
    ringMesh.position.y = compact ? 0.18 : 0.2;
    ringMesh.scale.setScalar(scaleFactor);
    padGroup.add(ringMesh);

    // Shared secondary counter-rotating halo for Epic & Legendary
    let outerHalo = null;
    if (tier.outerHaloGeo && tier.outerHaloMat) {
      outerHalo = new THREE.Mesh(tier.outerHaloGeo, tier.outerHaloMat);
      outerHalo.rotation.x = Math.PI * 0.5;
      outerHalo.position.y = 0.34;
      padGroup.add(outerHalo);
    }

    // Shared inner recharge progress disc (scales 0 -> padScale while recharging)
    const rechargeDisc = new THREE.Mesh(rechargeDiscGeo, tier.rechargeMat);
    rechargeDisc.rotation.x = -Math.PI * 0.5;
    rechargeDisc.position.y = compact ? 0.19 : 0.21;
    rechargeDisc.scale.setScalar(0.01);
    rechargeDisc.visible = false;
    padGroup.add(rechargeDisc);

    // Shared vertical translucent light beacon (compact throwables scale down height/width)
    const beamMesh = new THREE.Mesh(tier.beamGeo, tier.beamMat);
    const beamScaleY = compact ? 0.72 : 1.0;
    const beamScaleXZ = compact ? 0.76 : 1.0;
    beamMesh.scale.set(beamScaleXZ, beamScaleY, beamScaleXZ);
    beamMesh.position.y = vis.beamHeight * beamScaleY * 0.5 + 0.16;
    padGroup.add(beamMesh);

    // Shared-geometry floating 3D category silhouette icon
    const iconGroup = createCategoryIcon(THREE, def.category, sharedMats, tier, iconGeos);
    const floatHeight = compact ? vis.floatHeight * 0.84 : vis.floatHeight;
    if (compact) {
      iconGroup.scale.setScalar(0.84);
    }
    iconGroup.position.y = floatHeight;
    padGroup.add(iconGroup);

    // Orbiting rarity shards for Rare / Epic / Legendary (shared orbGeo + orbMat)
    const orbs = [];
    if (vis.orbCount > 0 && tier.orbMat) {
      for (let k = 0; k < vis.orbCount; k++) {
        const orb = new THREE.Mesh(orbGeo, tier.orbMat);
        padGroup.add(orb);
        orbs.push(orb);
      }
    }

    // Expanding shockwave ring using pooled pre-colored tier shockwave materials
    const shockRing = new THREE.Mesh(shockGeo, tier.shockPool[0]);
    shockRing.rotation.x = Math.PI * 0.5;
    shockRing.position.y = 0.45;
    shockRing.visible = false;
    padGroup.add(shockRing);

    rootGroup.add(padGroup);

    entries.push({
      spawn: spawnObj,
      tier,
      vis,
      px: sx,
      pz: sz,
      invTimerSec: def.timerSec > 0 ? 1 / def.timerSec : 0,
      phase: i * 0.87,
      padScale,
      ringBaseScale: scaleFactor,
      floatHeight,
      spinSpeed: vis.spinSpeed,
      orbRadius: vis.ringRadius * 0.76,
      orbCount: orbs.length,
      orbStep: orbs.length > 0 ? TWO_PI / orbs.length : 0,
      padGroup,
      ringMesh,
      outerHalo,
      rechargeDisc,
      beamMesh,
      iconGroup,
      orbs,
      shockRing,
      shockMat: tier.shockPool[0],
      shockTimer: 0,
      wasReady: true
    });
  }

  // Reusable scratch object to eliminate per-frame allocations inside update().
  const playerXZ = { x: 0, z: 0 };

  function triggerShockwave(entry) {
    const tier = entry.tier;
    const mat = tier.shockPool[tier.shockCursor];
    tier.shockCursor = (tier.shockCursor + 1) % tier.shockPool.length;
    entry.shockMat = mat;
    entry.shockRing.material = mat;
    entry.shockTimer = 0.55;
    entry.shockRing.visible = true;
    entry.shockRing.scale.setScalar(0.6 * entry.ringBaseScale);
    entry.shockRing.position.y = 0.45;
    mat.opacity = 0.9;
  }

  function update(dt, t, playerPos, onPickup) {
    const safeDt = typeof dt === 'number' && Number.isFinite(dt) && dt > 0 ? Math.min(dt, 0.25) : 0;
    const time = typeof t === 'number' && Number.isFinite(t) ? t : 0;
    const hasPlayer = readPlayerXZ(playerPos, playerXZ);
    const px = playerXZ.x;
    const pz = playerXZ.z;

    // 0. Pulse shared rarity materials once per tier per frame (4 updates total instead of 29x per frame)
    for (let r = 0; r < tierList.length; r++) {
      const tier = tierList[r];
      const vis = tier.vis;
      const tierPulse = 0.5 + 0.5 * Math.sin(time * 3.1 + tier.phaseOffset);

      tier.glowMat.emissiveIntensity = 1.45 + tierPulse * 0.65;
      tier.trimMat.emissiveIntensity = 0.75 + tierPulse * 0.35;
      tier.beamMat.opacity = vis.beamOpacity * (0.82 + tierPulse * 0.36);
      tier.ringReadyMat.emissiveIntensity = 1.3 + tierPulse * 0.7;
      if (tier.outerHaloMat) {
        tier.outerHaloMat.opacity =
          (tier.rarity === 'legendary' ? 0.55 : 0.35) + tierPulse * 0.22;
      }
      if (tier.orbMat) {
        tier.orbMat.opacity = 0.78 + tierPulse * 0.22;
      }
    }

    for (let i = 0; i < entries.length; i++) {
      const e = entries[i];
      const sp = e.spawn;
      const phase = e.phase;

      // 1. Tick cooldown timer if recharging
      if (sp.remainingSec > 0) {
        const nextRem = sp.remainingSec - safeDt;
        if (nextRem <= 0) {
          sp.remainingSec = 0;
          sp.respawnTimer = 0;
          sp.available = true;
          triggerShockwave(e);
        } else {
          sp.remainingSec = nextRem;
          sp.respawnTimer = nextRem;
        }
      }

      // 2. Check player proximity pickup (2.8 units) when ready
      if (sp.remainingSec <= 0 && hasPlayer) {
        const dx = px - e.px;
        const dz = pz - e.pz;
        if (dx * dx + dz * dz <= PICKUP_RADIUS_SQ) {
          sp.remainingSec = sp.timerSec;
          sp.respawnTimer = sp.timerSec;
          sp.available = false;
          triggerShockwave(e);
          if (typeof onPickup === 'function') {
            onPickup(sp);
          }
        }
      }

      // 3. Animate visuals based on ready vs recharging state
      const isReady = sp.remainingSec <= 0;

      if (e.wasReady !== isReady) {
        e.wasReady = isReady;
        e.ringMesh.material = isReady ? e.tier.ringReadyMat : e.tier.ringCooldownMat;
        e.iconGroup.visible = isReady;
        e.beamMesh.visible = isReady;
        e.rechargeDisc.visible = !isReady;
        if (e.outerHalo) {
          e.outerHalo.visible = isReady;
        }
        for (let k = 0; k < e.orbCount; k++) {
          e.orbs[k].visible = isReady;
        }
      }

      if (isReady) {
        const pulse = 0.5 + 0.5 * Math.sin(time * 3.1 + phase);
        e.iconGroup.position.y = e.floatHeight + Math.sin(time * 2.4 + phase) * 0.24;
        e.iconGroup.rotation.y = time * e.spinSpeed + phase;
        e.ringMesh.scale.setScalar(e.ringBaseScale * (1 + pulse * 0.045));

        if (e.outerHalo) {
          e.outerHalo.rotation.z = -time * 1.15 + phase;
          e.outerHalo.position.y = 0.34 + Math.sin(time * 2.1 + phase) * 0.08;
        }

        if (e.orbCount > 0) {
          const orbR = e.orbRadius;
          const orbStep = e.orbStep;
          const floatH = e.floatHeight;
          const baseAng = time * 1.9 + phase;
          for (let k = 0; k < e.orbCount; k++) {
            const orb = e.orbs[k];
            const ang = baseAng + k * orbStep;
            orb.position.set(
              Math.cos(ang) * orbR,
              floatH + Math.sin(time * 3.0 + k * 1.6 + phase) * 0.35,
              Math.sin(ang) * orbR
            );
            orb.rotation.y = time * 2.5 + k;
            orb.rotation.x = time * 1.8 + k;
          }
        }
      } else {
        // Dimmed pad while on respawn cooldown + expanding recharge progress disc
        const progress = e.invTimerSec > 0 ? 1 - sp.remainingSec * e.invTimerSec : 0;
        e.ringMesh.scale.setScalar(e.ringBaseScale * 0.96);
        const discScale = progress * e.padScale;
        e.rechargeDisc.scale.setScalar(discScale > 0.05 ? discScale : 0.05);
      }

      // 4. Animate pickup / respawn shockwave ring
      if (e.shockTimer > 0) {
        const nextShock = e.shockTimer - safeDt;
        if (nextShock <= 0) {
          e.shockTimer = 0;
          e.shockRing.visible = false;
          e.shockMat.opacity = 0;
        } else {
          e.shockTimer = nextShock;
          const k = 1 - nextShock / 0.55;
          e.shockRing.scale.setScalar((0.6 + k * 2.6) * e.ringBaseScale);
          e.shockRing.position.y = 0.45 + k * 1.35;
          e.shockMat.opacity = (1 - k) * 0.9;
        }
      }
    }
  }

  function setVisible(bool) {
    rootGroup.visible = Boolean(bool);
  }

  return {
    spawns,
    update,
    setVisible
  };
}
