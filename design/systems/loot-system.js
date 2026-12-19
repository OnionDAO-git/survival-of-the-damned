// Diverse, Outer-Biome-Focused Loot & Spawn System
// Zero imports. Standalone ES module.
// Contract: export function createLootSystem(THREE, scene, terrainHeight)
// Returns: { spawns, update(dt, t, playerPos, onPickup), setVisible(bool) }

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

// ---------------------------------------------------------------------------
// LOOT SPAWN TABLE
// - Chicago Loop (Center): ONLY 2 basic Common starter/utility spawns.
// - 4 Outer Biomes: 16 diverse Rare, Epic, and Legendary spawns (4 per biome).
// ---------------------------------------------------------------------------
const LOOT_DEFINITIONS = [
  // === CHICAGO LOOP (CENTER) — ONLY 2 COMMON STARTER / UTILITY SPAWNS ===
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

  // === FOREST / WILDLANDS (WEST) — 4 OUTER SPAWNS ===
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

  // === SNOW / WHITEOUT (NORTH) — 4 OUTER SPAWNS ===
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

  // === SUNSCORCH DESERT (SOUTH) — 4 OUTER SPAWNS ===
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

  // === RADIOACTIVE WASTELAND (EAST) — 4 OUTER SPAWNS ===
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
  }
];

function extractPlayerXZ(playerPos) {
  if (!playerPos) return null;
  if (Array.isArray(playerPos)) {
    if (playerPos.length >= 3) {
      const x = Number(playerPos[0]);
      const z = Number(playerPos[2]);
      return Number.isFinite(x) && Number.isFinite(z) ? { x, z } : null;
    }
    if (playerPos.length === 2) {
      const x = Number(playerPos[0]);
      const z = Number(playerPos[1]);
      return Number.isFinite(x) && Number.isFinite(z) ? { x, z } : null;
    }
    return null;
  }
  if (typeof playerPos === 'object') {
    const x = Number(playerPos.x);
    const z = Number(playerPos.z);
    if (Number.isFinite(x) && Number.isFinite(z)) {
      return { x, z };
    }
  }
  return null;
}

function createCategoryIcon(THREE, category, rarityColor, sharedMats) {
  const iconGroup = new THREE.Group();

  const glowMat = new THREE.MeshStandardMaterial({
    color: '#ffffff',
    emissive: rarityColor,
    emissiveIntensity: 1.65,
    roughness: 0.22,
    metalness: 0.25,
    flatShading: true
  });

  const trimMat = new THREE.MeshStandardMaterial({
    color: rarityColor,
    emissive: rarityColor,
    emissiveIntensity: 0.85,
    roughness: 0.3,
    metalness: 0.5,
    flatShading: true
  });

  if (category === 'weapon') {
    // Stylized low-poly weapon silhouette (receiver + barrel + grip + glowing core)
    const receiver = new THREE.Mesh(
      new THREE.BoxGeometry(0.95, 0.26, 0.22),
      sharedMats.darkMetal
    );
    iconGroup.add(receiver);

    const barrel = new THREE.Mesh(
      new THREE.CylinderGeometry(0.065, 0.075, 0.72, 6),
      sharedMats.steelTrim
    );
    barrel.rotation.z = Math.PI * 0.5;
    barrel.position.set(0.72, 0.04, 0);
    iconGroup.add(barrel);

    const grip = new THREE.Mesh(
      new THREE.BoxGeometry(0.16, 0.34, 0.16),
      sharedMats.darkMetal
    );
    grip.position.set(-0.22, -0.22, 0);
    grip.rotation.z = 0.28;
    iconGroup.add(grip);

    const core = new THREE.Mesh(
      new THREE.BoxGeometry(0.42, 0.14, 0.26),
      glowMat
    );
    core.position.set(0.12, 0.05, 0);
    iconGroup.add(core);

    const sight = new THREE.Mesh(
      new THREE.BoxGeometry(0.24, 0.1, 0.12),
      trimMat
    );
    sight.position.set(-0.08, 0.19, 0);
    iconGroup.add(sight);

    iconGroup.rotation.z = 0.22;
  } else if (category === 'armor') {
    // Stylized hexagonal energy shield / armor plate
    const plate = new THREE.Mesh(
      new THREE.CylinderGeometry(0.56, 0.44, 0.18, 6),
      sharedMats.darkMetal
    );
    plate.rotation.x = Math.PI * 0.5;
    iconGroup.add(plate);

    const corePlate = new THREE.Mesh(
      new THREE.CylinderGeometry(0.36, 0.28, 0.24, 6),
      glowMat
    );
    corePlate.rotation.x = Math.PI * 0.5;
    iconGroup.add(corePlate);

    const rim = new THREE.Mesh(
      new THREE.TorusGeometry(0.52, 0.06, 6, 6),
      trimMat
    );
    iconGroup.add(rim);
  } else if (category === 'throwable') {
    // Stylized tactical grenade / seismic canister
    const body = new THREE.Mesh(
      new THREE.CylinderGeometry(0.28, 0.28, 0.62, 8),
      sharedMats.darkMetal
    );
    iconGroup.add(body);

    const band = new THREE.Mesh(
      new THREE.CylinderGeometry(0.31, 0.31, 0.18, 8),
      glowMat
    );
    iconGroup.add(band);

    const cap = new THREE.Mesh(
      new THREE.CylinderGeometry(0.18, 0.24, 0.14, 8),
      sharedMats.steelTrim
    );
    cap.position.y = 0.36;
    iconGroup.add(cap);

    const pin = new THREE.Mesh(
      new THREE.TorusGeometry(0.11, 0.03, 6, 12),
      trimMat
    );
    pin.position.set(0.14, 0.42, 0);
    iconGroup.add(pin);

    iconGroup.rotation.z = -0.32;
  } else {
    // Relic / Consumable: glowing bio-stim crystal vial
    const vial = new THREE.Mesh(
      new THREE.OctahedronGeometry(0.4, 0),
      glowMat
    );
    vial.scale.set(0.75, 1.3, 0.75);
    iconGroup.add(vial);

    const topCap = new THREE.Mesh(
      new THREE.CylinderGeometry(0.18, 0.24, 0.14, 6),
      sharedMats.steelTrim
    );
    topCap.position.y = 0.48;
    iconGroup.add(topCap);

    const botCap = new THREE.Mesh(
      new THREE.CylinderGeometry(0.24, 0.18, 0.14, 6),
      sharedMats.steelTrim
    );
    botCap.position.y = -0.48;
    iconGroup.add(botCap);

    const crossRing = new THREE.Mesh(
      new THREE.TorusGeometry(0.44, 0.045, 6, 16),
      trimMat
    );
    crossRing.rotation.x = Math.PI * 0.35;
    iconGroup.add(crossRing);
  }

  return { iconGroup, glowMat, trimMat };
}

export function createLootSystem(THREE, scene, terrainHeight) {
  const getY = typeof terrainHeight === 'function' ? terrainHeight : () => 0.9;

  const rootGroup = new THREE.Group();
  rootGroup.name = 'LootSpawnSystem';
  if (scene && typeof scene.add === 'function') {
    scene.add(rootGroup);
  }

  // Shared metallic materials for pedestals and icon frames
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

  // Shared base geometries
  const baseGeo = new THREE.CylinderGeometry(1.06, 1.32, 0.24, 6);
  const deckGeo = new THREE.CylinderGeometry(0.86, 0.96, 0.08, 6);
  const orbGeo = new THREE.OctahedronGeometry(0.14, 0);
  const shockGeo = new THREE.TorusGeometry(1.15, 0.09, 6, 24);
  const rechargeDiscGeo = new THREE.CircleGeometry(0.76, 18);

  const spawns = [];
  const entries = [];

  for (let i = 0; i < LOOT_DEFINITIONS.length; i++) {
    const def = LOOT_DEFINITIONS[i];
    const tierColor = RARITY_COLORS[def.rarity] || RARITY_COLORS.common;
    const vis = RARITY_VISUALS[def.rarity] || RARITY_VISUALS.common;

    const sx = def.pos[0];
    const sz = def.pos[2];
    const groundY = getY(sx, sz);

    const spawnObj = {
      id: def.id,
      name: def.name,
      weapon: def.name,
      category: def.category,
      rarity: def.rarity,
      zone: def.zone,
      callout: def.callout,
      timerSec: def.timerSec,
      remainingSec: 0,
      respawnTimer: 0,
      available: true,
      pos: [sx, 0, sz],
      tierColor,
      role: def.role
    };
    spawns.push(spawnObj);

    // Build 3D beacon pad grounded on terrainHeight(x, z)
    const padGroup = new THREE.Group();
    padGroup.name = `LootPad_${def.id}`;
    padGroup.position.set(sx, groundY + 0.1, sz);

    // Hexagonal armored pedestal
    const baseMesh = new THREE.Mesh(baseGeo, sharedMats.padBase);
    baseMesh.scale.set(vis.padScale, 1, vis.padScale);
    baseMesh.castShadow = true;
    baseMesh.receiveShadow = true;
    padGroup.add(baseMesh);

    const deckMesh = new THREE.Mesh(deckGeo, sharedMats.padDeck);
    deckMesh.scale.set(vis.padScale, 1, vis.padScale);
    deckMesh.position.y = 0.14;
    deckMesh.receiveShadow = true;
    padGroup.add(deckMesh);

    // Glowing rarity energy ring
    const ringMat = new THREE.MeshStandardMaterial({
      color: tierColor,
      emissive: tierColor,
      emissiveIntensity: 1.5,
      roughness: 0.25,
      metalness: 0.2,
      transparent: true,
      opacity: 0.95
    });
    const ringMesh = new THREE.Mesh(
      new THREE.TorusGeometry(vis.ringRadius, 0.085, 8, 28),
      ringMat
    );
    ringMesh.rotation.x = Math.PI * 0.5;
    ringMesh.position.y = 0.2;
    padGroup.add(ringMesh);

    // Secondary counter-rotating halo for Epic & Legendary
    let outerHalo = null;
    let outerHaloMat = null;
    if (def.rarity === 'epic' || def.rarity === 'legendary') {
      outerHaloMat = new THREE.MeshBasicMaterial({
        color: tierColor,
        transparent: true,
        opacity: def.rarity === 'legendary' ? 0.65 : 0.42,
        blending: THREE.AdditiveBlending,
        depthWrite: false
      });
      outerHalo = new THREE.Mesh(
        new THREE.TorusGeometry(vis.ringRadius + 0.34, 0.04, 6, 28),
        outerHaloMat
      );
      outerHalo.rotation.x = Math.PI * 0.5;
      outerHalo.position.y = 0.34;
      padGroup.add(outerHalo);
    }

    // Inner recharge progress disc (expands from 0 -> 1 while recharging)
    const rechargeMat = new THREE.MeshBasicMaterial({
      color: tierColor,
      transparent: true,
      opacity: 0.22,
      blending: THREE.AdditiveBlending,
      side: THREE.DoubleSide,
      depthWrite: false
    });
    const rechargeDisc = new THREE.Mesh(rechargeDiscGeo, rechargeMat);
    rechargeDisc.rotation.x = -Math.PI * 0.5;
    rechargeDisc.position.y = 0.21;
    rechargeDisc.scale.setScalar(0.01);
    padGroup.add(rechargeDisc);

    // Vertical translucent light beacon
    const beamMat = new THREE.MeshBasicMaterial({
      color: tierColor,
      transparent: true,
      opacity: vis.beamOpacity,
      blending: THREE.AdditiveBlending,
      side: THREE.DoubleSide,
      depthWrite: false
    });
    const beamMesh = new THREE.Mesh(
      new THREE.CylinderGeometry(vis.beamTopR, vis.beamBotR, vis.beamHeight, 10, 1, true),
      beamMat
    );
    beamMesh.position.y = vis.beamHeight * 0.5 + 0.18;
    padGroup.add(beamMesh);

    // Distinct floating 3D category silhouette icon
    const { iconGroup, glowMat, trimMat } = createCategoryIcon(
      THREE,
      def.category,
      tierColor,
      sharedMats
    );
    iconGroup.position.y = vis.floatHeight;
    padGroup.add(iconGroup);

    // Orbiting rarity shards for Rare / Epic / Legendary
    const orbs = [];
    let orbMat = null;
    if (vis.orbCount > 0) {
      orbMat = new THREE.MeshBasicMaterial({
        color: tierColor,
        transparent: true,
        opacity: 0.88,
        blending: THREE.AdditiveBlending,
        depthWrite: false
      });
      for (let k = 0; k < vis.orbCount; k++) {
        const orb = new THREE.Mesh(orbGeo, orbMat);
        padGroup.add(orb);
        orbs.push(orb);
      }
    }

    // Expanding shockwave ring for pickup & respawn feedback
    const shockMat = new THREE.MeshBasicMaterial({
      color: tierColor,
      transparent: true,
      opacity: 0,
      blending: THREE.AdditiveBlending,
      depthWrite: false
    });
    const shockRing = new THREE.Mesh(shockGeo, shockMat);
    shockRing.rotation.x = Math.PI * 0.5;
    shockRing.position.y = 0.45;
    shockRing.visible = false;
    padGroup.add(shockRing);

    rootGroup.add(padGroup);

    entries.push({
      spawn: spawnObj,
      vis,
      phase: i * 0.87,
      padGroup,
      ringMesh,
      ringMat,
      outerHalo,
      outerHaloMat,
      rechargeDisc,
      rechargeMat,
      beamMesh,
      beamMat,
      iconGroup,
      glowMat,
      trimMat,
      orbs,
      orbMat,
      shockRing,
      shockMat,
      shockTimer: 0
    });
  }

  function triggerShockwave(entry) {
    entry.shockTimer = 0.55;
    entry.shockRing.visible = true;
    entry.shockRing.scale.setScalar(0.6);
    entry.shockMat.opacity = 0.9;
  }

  function update(dt, t, playerPos, onPickup) {
    const safeDt = typeof dt === 'number' && Number.isFinite(dt) && dt > 0 ? Math.min(dt, 0.25) : 0;
    const time = typeof t === 'number' && Number.isFinite(t) ? t : 0;
    const pXZ = extractPlayerXZ(playerPos);

    for (let i = 0; i < entries.length; i++) {
      const e = entries[i];
      const sp = e.spawn;
      const vis = e.vis;
      const phase = e.phase;

      // 1. Tick cooldown timer if recharging
      if (sp.remainingSec > 0) {
        sp.remainingSec = Math.max(0, sp.remainingSec - safeDt);
        sp.respawnTimer = sp.remainingSec;
        if (sp.remainingSec <= 0) {
          sp.remainingSec = 0;
          sp.respawnTimer = 0;
          sp.available = true;
          triggerShockwave(e);
        }
      }

      // 2. Check player proximity pickup (2.8 units) when ready
      if (sp.remainingSec <= 0 && pXZ !== null) {
        const dx = pXZ.x - sp.pos[0];
        const dz = pXZ.z - sp.pos[2];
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
      const pulse = 0.5 + 0.5 * Math.sin(time * 3.1 + phase);

      if (isReady) {
        // Full radiant beacon & floating icon
        e.iconGroup.visible = true;
        e.iconGroup.position.y = vis.floatHeight + Math.sin(time * 2.4 + phase) * 0.24;
        e.iconGroup.rotation.y = time * vis.spinSpeed + phase;

        e.glowMat.emissiveIntensity = 1.45 + pulse * 0.65;
        e.trimMat.emissiveIntensity = 0.75 + pulse * 0.35;

        e.beamMesh.visible = true;
        e.beamMat.opacity = vis.beamOpacity * (0.82 + pulse * 0.36);

        e.ringMat.emissiveIntensity = 1.3 + pulse * 0.7;
        e.ringMat.opacity = 0.96;
        e.ringMesh.scale.setScalar(1 + pulse * 0.045);

        e.rechargeDisc.visible = false;

        if (e.outerHalo) {
          e.outerHalo.visible = true;
          e.outerHalo.rotation.z = -time * 1.15 + phase;
          e.outerHalo.position.y = 0.34 + Math.sin(time * 2.1 + phase) * 0.08;
          e.outerHaloMat.opacity = (sp.rarity === 'legendary' ? 0.55 : 0.35) + pulse * 0.22;
        }

        if (e.orbs.length > 0) {
          const orbR = vis.ringRadius * 0.76;
          e.orbMat.opacity = 0.78 + pulse * 0.22;
          for (let k = 0; k < e.orbs.length; k++) {
            const orb = e.orbs[k];
            orb.visible = true;
            const ang = time * 1.9 + phase + (k * Math.PI * 2) / e.orbs.length;
            orb.position.set(
              Math.cos(ang) * orbR,
              vis.floatHeight + Math.sin(time * 3.0 + k * 1.6 + phase) * 0.35,
              Math.sin(ang) * orbR
            );
            orb.rotation.y = time * 2.5 + k;
            orb.rotation.x = time * 1.8 + k;
          }
        }
      } else {
        // Dimmed pad while on respawn cooldown + subtle recharge progress disc
        const progress = sp.timerSec > 0 ? 1 - sp.remainingSec / sp.timerSec : 0;

        e.iconGroup.visible = false;
        e.beamMesh.visible = false;

        e.ringMat.emissiveIntensity = 0.14 + progress * 0.24;
        e.ringMat.opacity = 0.32 + progress * 0.22;
        e.ringMesh.scale.setScalar(0.96);

        e.rechargeDisc.visible = true;
        const discScale = Math.max(0.05, progress * vis.padScale);
        e.rechargeDisc.scale.setScalar(discScale);
        e.rechargeMat.opacity = 0.14 + progress * 0.22;

        if (e.outerHalo) {
          e.outerHalo.visible = false;
        }
        for (let k = 0; k < e.orbs.length; k++) {
          e.orbs[k].visible = false;
        }
      }

      // 4. Animate pickup / respawn shockwave ring
      if (e.shockTimer > 0) {
        e.shockTimer = Math.max(0, e.shockTimer - safeDt);
        const k = 1 - e.shockTimer / 0.55;
        e.shockRing.scale.setScalar(0.6 + k * 2.6);
        e.shockRing.position.y = 0.45 + k * 1.35;
        e.shockMat.opacity = (1 - k) * 0.9;
        if (e.shockTimer <= 0) {
          e.shockRing.visible = false;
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
