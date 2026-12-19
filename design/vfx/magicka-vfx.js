/**
 * Magicka 2-inspired 3D VFX Engine for Three.js.
 *
 * Zero external imports — pass the active THREE namespace and target THREE.Scene
 * into `createVfxEngine(THREE, scene)`.
 *
 * GPU-instanced, strictly bounded, zero per-frame allocations:
 * - All 5 VFX layers (sparks, core flashes, arcane rune telegraphs, dash puffs,
 *   and dash slip rings) render through 8 pooled THREE.InstancedMesh batches
 *   sharing 2 lightweight additive ShaderMaterials (max 8 draw calls total vs.
 *   hundreds of per-particle Mesh draw calls).
 * - Zero scene.add/scene.remove churn during gameplay; zero array.shift() O(N)
 *   stalls; partial GPU buffer range uploads only when instances are active.
 * - Exposes `clear()` and `dispose()` for clean GPU geometry/material cleanup.
 */

export function createVfxEngine(THREE, scene) {
  if (!THREE || !scene) {
    throw new Error('createVfxEngine(THREE, scene) requires both THREE and scene.');
  }

  // ---- Pool limits (bounded to guarantee zero unbounded growth) ----
  const MAX_SPARKS = 256;
  const MAX_FLASHES = 32;
  const MAX_RUNES = 32;
  const MAX_PUFFS = 64;
  const MAX_DASH_RINGS = 64;

  // ---- Scratch math objects (hoisted & reused to guarantee zero GC churn) ----
  const _up = new THREE.Vector3(0, 1, 0);
  const _dir = new THREE.Vector3();
  const _posVec = new THREE.Vector3();
  const _scaleVec = new THREE.Vector3();
  const _euler = new THREE.Euler(0, 0, 0, 'XYZ');
  const _quat = new THREE.Quaternion();
  const _mat4 = new THREE.Matrix4();
  const _baseColor = new THREE.Color();
  const _color = new THREE.Color();
  const _white = new THREE.Color(0xffffff);
  const _pos = { x: 0, y: 0, z: 0 };

  // ---- Dedicated static VFX root group (single scene.add, zero graph churn) ----
  const vfxGroup = new THREE.Group();
  vfxGroup.name = 'magicka-vfx-root';
  vfxGroup.matrixAutoUpdate = false;
  vfxGroup.updateMatrix();
  scene.add(vfxGroup);

  // ---- Shared additive instanced shader materials (2 materials total) ----
  const INSTANCED_VERT = [
    'attribute vec4 aColorAlpha;',
    'varying vec4 vColorAlpha;',
    'void main() {',
    '  vColorAlpha = aColorAlpha;',
    '  gl_Position = projectionMatrix * modelViewMatrix * instanceMatrix * vec4(position, 1.0);',
    '}',
  ].join('\n');

  const INSTANCED_FRAG = [
    'varying vec4 vColorAlpha;',
    'void main() {',
    '  gl_FragColor = vColorAlpha;',
    '  #include <tonemapping_fragment>',
    '  #include <colorspace_fragment>',
    '}',
  ].join('\n');

  function makeInstancedAdditiveMaterial(doubleSide) {
    return new THREE.ShaderMaterial({
      vertexShader: INSTANCED_VERT,
      fragmentShader: INSTANCED_FRAG,
      transparent: true,
      blending: THREE.AdditiveBlending,
      depthWrite: false,
      side: doubleSide ? THREE.DoubleSide : THREE.FrontSide,
      toneMapped: true,
      fog: false,
    });
  }

  const frontMat = makeInstancedAdditiveMaterial(false);
  const doubleMat = makeInstancedAdditiveMaterial(true);

  const ownedGeometries = [];
  const ownedMaterials = [frontMat, doubleMat];
  const dynamicUsage = THREE.DynamicDrawUsage !== undefined ? THREE.DynamicDrawUsage : 35048;

  function createInstancedLayer(geometry, material, capacity, name) {
    ownedGeometries.push(geometry);
    const colorAlphaArray = new Float32Array(capacity * 4);
    const colorAlphaAttr = new THREE.InstancedBufferAttribute(colorAlphaArray, 4);
    if (typeof colorAlphaAttr.setUsage === 'function') {
      colorAlphaAttr.setUsage(dynamicUsage);
    }
    geometry.setAttribute('aColorAlpha', colorAlphaAttr);

    const mesh = new THREE.InstancedMesh(geometry, material, capacity);
    mesh.name = name;
    mesh.count = 0;
    mesh.visible = false;
    mesh.frustumCulled = false;
    mesh.matrixAutoUpdate = false;
    mesh.updateMatrix();
    if (mesh.instanceMatrix && typeof mesh.instanceMatrix.setUsage === 'function') {
      mesh.instanceMatrix.setUsage(dynamicUsage);
    }
    vfxGroup.add(mesh);

    return {
      mesh,
      matArr: mesh.instanceMatrix.array,
      matAttr: mesh.instanceMatrix,
      colArr: colorAlphaArray,
      colAttr: colorAlphaAttr,
      capacity,
    };
  }

  // ---- Shared lightweight geometries (one per instanced batch) ----
  const sparkGeo = new THREE.OctahedronGeometry(0.085, 0);
  const flashGeo = new THREE.IcosahedronGeometry(0.24, 1);
  const puffGeo = new THREE.IcosahedronGeometry(0.26, 1);

  const dashRingGeo = new THREE.RingGeometry(0.24, 0.38, 16);
  dashRingGeo.rotateX(-Math.PI / 2);

  const runeOuterGeo = new THREE.RingGeometry(0.86, 1.0, 40);
  runeOuterGeo.rotateX(-Math.PI / 2);

  const runeHexGeo = new THREE.RingGeometry(0.62, 0.72, 6);
  runeHexGeo.rotateX(-Math.PI / 2);

  const runeInnerGeo = new THREE.CircleGeometry(0.88, 32);
  runeInnerGeo.rotateX(-Math.PI / 2);

  const runeHaloGeo = new THREE.CylinderGeometry(0.95, 1.0, 0.42, 32, 1, true);

  const sparkLayer = createInstancedLayer(sparkGeo, frontMat, MAX_SPARKS, 'vfx-sparks');
  const flashLayer = createInstancedLayer(flashGeo, frontMat, MAX_FLASHES, 'vfx-flashes');
  const puffLayer = createInstancedLayer(puffGeo, frontMat, MAX_PUFFS, 'vfx-puffs');
  const dashRingLayer = createInstancedLayer(dashRingGeo, doubleMat, MAX_DASH_RINGS, 'vfx-dash-rings');
  const runeOuterLayer = createInstancedLayer(runeOuterGeo, doubleMat, MAX_RUNES, 'vfx-rune-outer');
  const runeHexLayer = createInstancedLayer(runeHexGeo, doubleMat, MAX_RUNES * 2, 'vfx-rune-hex');
  const runeInnerLayer = createInstancedLayer(runeInnerGeo, doubleMat, MAX_RUNES, 'vfx-rune-inner');
  const runeHaloLayer = createInstancedLayer(runeHaloGeo, doubleMat, MAX_RUNES, 'vfx-rune-halo');

  const allLayers = [
    sparkLayer,
    flashLayer,
    puffLayer,
    dashRingLayer,
    runeOuterLayer,
    runeHexLayer,
    runeInnerLayer,
    runeHaloLayer,
  ];

  // ---- Fast math & buffer upload helpers ----
  function readPos(pos, out) {
    if (!pos) {
      out.x = 0;
      out.y = 0;
      out.z = 0;
      return out;
    }
    if (Array.isArray(pos)) {
      out.x = Number.isFinite(pos[0]) ? pos[0] : 0;
      out.y = Number.isFinite(pos[1]) ? pos[1] : 0;
      out.z = Number.isFinite(pos[2]) ? pos[2] : 0;
      return out;
    }
    out.x = Number.isFinite(pos.x) ? pos.x : 0;
    out.y = Number.isFinite(pos.y) ? pos.y : 0;
    out.z = Number.isFinite(pos.z) ? pos.z : 0;
    return out;
  }

  function resolveBaseColor(color) {
    _baseColor.set(color !== undefined && color !== null ? color : 0x38bdf8);
    return _baseColor;
  }

  function mixWhite(baseColor, whiteMix, target) {
    target.copy(baseColor);
    if (whiteMix > 0) {
      target.lerp(_white, whiteMix);
    }
    return target;
  }

  function writeTranslateScale(arr, idx, px, py, pz, sx, sy, sz) {
    const o = idx * 16;
    arr[o] = sx;
    arr[o + 1] = 0;
    arr[o + 2] = 0;
    arr[o + 3] = 0;
    arr[o + 4] = 0;
    arr[o + 5] = sy;
    arr[o + 6] = 0;
    arr[o + 7] = 0;
    arr[o + 8] = 0;
    arr[o + 9] = 0;
    arr[o + 10] = sz;
    arr[o + 11] = 0;
    arr[o + 12] = px;
    arr[o + 13] = py;
    arr[o + 14] = pz;
    arr[o + 15] = 1;
  }

  function writeTranslateRotYScale(arr, idx, px, py, pz, rotY, sx, sy, sz) {
    const c = Math.cos(rotY);
    const s = Math.sin(rotY);
    const o = idx * 16;
    arr[o] = c * sx;
    arr[o + 1] = 0;
    arr[o + 2] = -s * sx;
    arr[o + 3] = 0;
    arr[o + 4] = 0;
    arr[o + 5] = sy;
    arr[o + 6] = 0;
    arr[o + 7] = 0;
    arr[o + 8] = s * sz;
    arr[o + 9] = 0;
    arr[o + 10] = c * sz;
    arr[o + 11] = 0;
    arr[o + 12] = px;
    arr[o + 13] = py;
    arr[o + 14] = pz;
    arr[o + 15] = 1;
  }

  function writeColorAlpha(arr, idx, r, g, b, a) {
    const o = idx * 4;
    arr[o] = r;
    arr[o + 1] = g;
    arr[o + 2] = b;
    arr[o + 3] = a;
  }

  function markAttrRange(attr, count) {
    if (typeof attr.clearUpdateRanges === 'function') {
      attr.clearUpdateRanges();
      attr.addUpdateRange(0, count);
    }
    attr.needsUpdate = true;
  }

  function syncLayer(layer, activeCount) {
    layer.mesh.count = activeCount;
    const isVis = activeCount > 0;
    layer.mesh.visible = isVis;
    if (isVis) {
      markAttrRange(layer.matAttr, activeCount * 16);
      markAttrRange(layer.colAttr, activeCount * 4);
    }
  }

  // ---- Pre-allocated dense slot pools (zero runtime heap allocations) ----
  const sparks = new Array(MAX_SPARKS);
  for (let i = 0; i < MAX_SPARKS; i += 1) {
    sparks[i] = {
      px: 0, py: 0, pz: 0,
      vx: 0, vy: 0, vz: 0,
      qx: 0, qy: 0, qz: 0, qw: 1,
      r: 1, g: 1, b: 1,
      age: 0,
      life: 0.4,
      baseScale: 1,
      gravity: 9.5,
      drag: 3.2,
    };
  }
  let sparkCount = 0;
  let sparkRecycle = 0;

  const flashes = new Array(MAX_FLASHES);
  for (let i = 0; i < MAX_FLASHES; i += 1) {
    flashes[i] = {
      px: 0, py: 0, pz: 0,
      r: 1, g: 1, b: 1,
      age: 0,
      life: 0.18,
      startScale: 0.45,
      endScale: 2.6,
    };
  }
  let flashCount = 0;
  let flashRecycle = 0;

  const runes = new Array(MAX_RUNES);
  for (let i = 0; i < MAX_RUNES; i += 1) {
    runes[i] = {
      px: 0, py: 0, pz: 0,
      hexRotA: 0,
      hexRotB: Math.PI / 6,
      or: 1, og: 1, ob: 1,
      har: 1, hag: 1, hab: 1,
      hbr: 1, hbg: 1, hbb: 1,
      ir: 1, ig: 1, ib: 1,
      lr: 1, lg: 1, lb: 1,
      age: 0,
      life: 0.78,
      maxRadius: 3.0,
      spinSpeed: 1.85,
    };
  }
  let runeCount = 0;
  let runeRecycle = 0;

  const puffs = new Array(MAX_PUFFS);
  for (let i = 0; i < MAX_PUFFS; i += 1) {
    puffs[i] = {
      px: 0, py: 0, pz: 0,
      vx: 0, vy: 0, vz: 0,
      rotX: 0, rotY: 0, rotZ: 0,
      rx: 0, ry: 0, rz: 0,
      r: 1, g: 1, b: 1,
      age: 0,
      life: 0.34,
      startScale: 0.75,
      endScale: 2.1,
    };
  }
  let puffCount = 0;
  let puffRecycle = 0;

  const dashRings = new Array(MAX_DASH_RINGS);
  for (let i = 0; i < MAX_DASH_RINGS; i += 1) {
    dashRings[i] = {
      px: 0, py: 0, pz: 0,
      r: 1, g: 1, b: 1,
      age: 0,
      life: 0.26,
      startScale: 0.7,
      endScale: 2.4,
    };
  }
  let dashRingCount = 0;
  let dashRingRecycle = 0;

  let disposed = false;

  function acquireSparkIndex() {
    if (sparkCount < MAX_SPARKS) {
      const idx = sparkCount;
      sparkCount += 1;
      return idx;
    }
    const idx = sparkRecycle;
    sparkRecycle = (sparkRecycle + 1) % MAX_SPARKS;
    return idx;
  }

  function acquireFlashIndex() {
    if (flashCount < MAX_FLASHES) {
      const idx = flashCount;
      flashCount += 1;
      return idx;
    }
    const idx = flashRecycle;
    flashRecycle = (flashRecycle + 1) % MAX_FLASHES;
    return idx;
  }

  function acquireRuneIndex() {
    if (runeCount < MAX_RUNES) {
      const idx = runeCount;
      runeCount += 1;
      return idx;
    }
    const idx = runeRecycle;
    runeRecycle = (runeRecycle + 1) % MAX_RUNES;
    return idx;
  }

  function acquirePuffIndex() {
    if (puffCount < MAX_PUFFS) {
      const idx = puffCount;
      puffCount += 1;
      return idx;
    }
    const idx = puffRecycle;
    puffRecycle = (puffRecycle + 1) % MAX_PUFFS;
    return idx;
  }

  function acquireDashRingIndex() {
    if (dashRingCount < MAX_DASH_RINGS) {
      const idx = dashRingCount;
      dashRingCount += 1;
      return idx;
    }
    const idx = dashRingRecycle;
    dashRingRecycle = (dashRingRecycle + 1) % MAX_DASH_RINGS;
    return idx;
  }

  function writeSparkInstance(idx, s, sx, sy, sz, alpha) {
    _posVec.set(s.px, s.py, s.pz);
    _quat.set(s.qx, s.qy, s.qz, s.qw);
    _scaleVec.set(sx, sy, sz);
    _mat4.compose(_posVec, _quat, _scaleVec);
    _mat4.toArray(sparkLayer.matArr, idx * 16);
    writeColorAlpha(sparkLayer.colArr, idx, s.r, s.g, s.b, alpha);
  }

  function writePuffInstance(idx, p, scale, alpha) {
    _posVec.set(p.px, p.py, p.pz);
    _euler.set(p.rotX, p.rotY, p.rotZ, 'XYZ');
    _quat.setFromEuler(_euler);
    _scaleVec.set(scale, scale, scale);
    _mat4.compose(_posVec, _quat, _scaleVec);
    _mat4.toArray(puffLayer.matArr, idx * 16);
    writeColorAlpha(puffLayer.colArr, idx, p.r, p.g, p.b, alpha);
  }

  function writeRuneInstances(idx, r, radius, haloHeight, haloY, alpha) {
    const px = r.px;
    const py = r.py;
    const pz = r.pz;
    writeTranslateScale(runeOuterLayer.matArr, idx, px, py, pz, radius, 1, radius);
    writeColorAlpha(runeOuterLayer.colArr, idx, r.or, r.og, r.ob, alpha * 0.98);

    const hexIdxA = idx * 2;
    const hexIdxB = hexIdxA + 1;
    writeTranslateRotYScale(runeHexLayer.matArr, hexIdxA, px, py + 0.01, pz, r.hexRotA, radius, 1, radius);
    writeColorAlpha(runeHexLayer.colArr, hexIdxA, r.har, r.hag, r.hab, alpha * 0.84);

    writeTranslateRotYScale(runeHexLayer.matArr, hexIdxB, px, py + 0.015, pz, r.hexRotB, radius, 1, radius);
    writeColorAlpha(runeHexLayer.colArr, hexIdxB, r.hbr, r.hbg, r.hbb, alpha * 0.72);

    writeTranslateScale(runeInnerLayer.matArr, idx, px, py + 0.005, pz, radius, 1, radius);
    writeColorAlpha(runeInnerLayer.colArr, idx, r.ir, r.ig, r.ib, alpha * 0.22);

    writeTranslateScale(runeHaloLayer.matArr, idx, px, py + haloY, pz, radius, haloHeight, radius);
    writeColorAlpha(runeHaloLayer.colArr, idx, r.lr, r.lg, r.lb, alpha * 0.42);
  }

  // ---- Public API ----

  /**
   * Spawn an elemental Magicka 2-style spark burst with a brief hot core flash.
   * @param {THREE.Vector3|{x:number,y:number,z:number}|number[]} pos
   * @param {number|string|THREE.Color} color
   * @param {number} [count=18]
   */
  function spawnBurst(pos, color = 0x38bdf8, count = 18) {
    if (disposed) return;
    readPos(pos, _pos);
    const base = resolveBaseColor(color);
    const n = Math.max(1, Math.min(64, Math.floor(Number.isFinite(count) ? count : 18)));

    // Central core flash
    const fIdx = acquireFlashIndex();
    const flash = flashes[fIdx];
    flash.px = _pos.x;
    flash.py = _pos.y + 0.08;
    flash.pz = _pos.z;
    flash.age = 0;
    flash.life = 0.17;
    flash.startScale = 0.45;
    flash.endScale = 2.4 + Math.min(1.4, n * 0.03);
    mixWhite(base, 0.55, _color);
    flash.r = _color.r;
    flash.g = _color.g;
    flash.b = _color.b;

    writeTranslateScale(
      flashLayer.matArr,
      fIdx,
      flash.px,
      flash.py,
      flash.pz,
      flash.startScale,
      flash.startScale,
      flash.startScale
    );
    writeColorAlpha(flashLayer.colArr, fIdx, flash.r, flash.g, flash.b, 0.95);
    syncLayer(flashLayer, flashCount);

    // Radiating directional sparks
    const angleStep = (Math.PI * 2) / n;
    for (let i = 0; i < n; i += 1) {
      const sIdx = acquireSparkIndex();
      const spark = sparks[sIdx];
      const angle = angleStep * i + (Math.random() - 0.5) * 0.45;
      const speed = 2.8 + Math.random() * 5.2;
      const upSpeed = 2.0 + Math.random() * 4.8;

      spark.vx = Math.cos(angle) * speed;
      spark.vy = upSpeed;
      spark.vz = Math.sin(angle) * speed;
      spark.age = 0;
      spark.life = 0.28 + Math.random() * 0.34;
      spark.baseScale = 0.75 + Math.random() * 0.65;
      spark.gravity = 9.5;
      spark.drag = 3.0;

      spark.px = _pos.x + (Math.random() - 0.5) * 0.16;
      spark.py = _pos.y + 0.08 + Math.random() * 0.12;
      spark.pz = _pos.z + (Math.random() - 0.5) * 0.16;

      _dir.set(spark.vx, spark.vy, spark.vz).normalize();
      _quat.setFromUnitVectors(_up, _dir);
      spark.qx = _quat.x;
      spark.qy = _quat.y;
      spark.qz = _quat.z;
      spark.qw = _quat.w;

      const hotMix = 0.15 + Math.random() * 0.4;
      mixWhite(base, hotMix, _color);
      spark.r = _color.r;
      spark.g = _color.g;
      spark.b = _color.b;

      writeSparkInstance(
        sIdx,
        spark,
        spark.baseScale * 0.5,
        spark.baseScale * 2.1,
        spark.baseScale * 0.5,
        1
      );
    }
    syncLayer(sparkLayer, sparkCount);
  }

  /**
   * Spawn a Magicka 2-style expanding arcane rune telegraph ring on the ground.
   * @param {THREE.Vector3|{x:number,y:number,z:number}|number[]} pos
   * @param {number|string|THREE.Color} color
   * @param {number} [maxRadius=3.0]
   */
  function spawnRunePulse(pos, color = 0x38bdf8, maxRadius = 3.0) {
    if (disposed) return;
    readPos(pos, _pos);
    const base = resolveBaseColor(color);
    const radius = Math.max(0.4, Number.isFinite(maxRadius) ? maxRadius : 3.0);

    const rIdx = acquireRuneIndex();
    const rune = runes[rIdx];
    rune.px = _pos.x;
    rune.py = _pos.y + 0.05;
    rune.pz = _pos.z;
    rune.age = 0;
    rune.life = 0.78;
    rune.maxRadius = radius;
    rune.spinSpeed = 1.85;
    rune.hexRotA = Math.random() * Math.PI;
    rune.hexRotB = rune.hexRotA + Math.PI / 6;

    mixWhite(base, 0.35, _color);
    rune.or = _color.r;
    rune.og = _color.g;
    rune.ob = _color.b;

    mixWhite(base, 0.18, _color);
    rune.har = _color.r;
    rune.hag = _color.g;
    rune.hab = _color.b;

    mixWhite(base, 0.08, _color);
    rune.hbr = _color.r;
    rune.hbg = _color.g;
    rune.hbb = _color.b;

    rune.ir = base.r;
    rune.ig = base.g;
    rune.ib = base.b;

    mixWhite(base, 0.25, _color);
    rune.lr = _color.r;
    rune.lg = _color.g;
    rune.lb = _color.b;

    const initialR = radius * 0.18;
    writeRuneInstances(rIdx, rune, initialR, 1, 0.21, 0.01);
    syncLayer(runeOuterLayer, runeCount);
    syncLayer(runeHexLayer, runeCount * 2);
    syncLayer(runeInnerLayer, runeCount);
    syncLayer(runeHaloLayer, runeCount);
  }

  /**
   * Spawn a dash afterimage puff with a slip ring and trailing elemental motes.
   * @param {THREE.Vector3|{x:number,y:number,z:number}|number[]} pos
   * @param {number|string|THREE.Color} color
   */
  function spawnDashTrail(pos, color = 0x38bdf8) {
    if (disposed) return;
    readPos(pos, _pos);
    const base = resolveBaseColor(color);

    // Wispy expanding afterimage puff
    const pIdx = acquirePuffIndex();
    const puff = puffs[pIdx];
    puff.age = 0;
    puff.life = 0.3 + Math.random() * 0.1;
    puff.startScale = 0.68 + Math.random() * 0.22;
    puff.endScale = 1.9 + Math.random() * 0.5;
    puff.vx = (Math.random() - 0.5) * 0.9;
    puff.vy = 0.65 + Math.random() * 0.6;
    puff.vz = (Math.random() - 0.5) * 0.9;
    puff.rotX = 0;
    puff.rotY = 0;
    puff.rotZ = 0;
    puff.rx = (Math.random() - 0.5) * 4.5;
    puff.ry = (Math.random() - 0.5) * 4.5;
    puff.rz = (Math.random() - 0.5) * 4.5;
    puff.px = _pos.x + (Math.random() - 0.5) * 0.18;
    puff.py = _pos.y + 0.28 + Math.random() * 0.15;
    puff.pz = _pos.z + (Math.random() - 0.5) * 0.18;

    mixWhite(base, 0.22, _color);
    puff.r = _color.r;
    puff.g = _color.g;
    puff.b = _color.b;

    writePuffInstance(pIdx, puff, puff.startScale, 0.62);
    syncLayer(puffLayer, puffCount);

    // Ground/air slip ring
    const dIdx = acquireDashRingIndex();
    const ring = dashRings[dIdx];
    ring.age = 0;
    ring.life = 0.25;
    ring.startScale = 0.65;
    ring.endScale = 2.35;
    ring.px = _pos.x;
    ring.py = _pos.y + 0.06;
    ring.pz = _pos.z;

    mixWhite(base, 0.35, _color);
    ring.r = _color.r;
    ring.g = _color.g;
    ring.b = _color.b;

    writeTranslateScale(
      dashRingLayer.matArr,
      dIdx,
      ring.px,
      ring.py,
      ring.pz,
      ring.startScale,
      ring.startScale,
      ring.startScale
    );
    writeColorAlpha(dashRingLayer.colArr, dIdx, ring.r, ring.g, ring.b, 0.72);
    syncLayer(dashRingLayer, dashRingCount);

    // 3 lightweight trailing elemental motes (reuse _color already mixed at 0.35)
    const mr = _color.r;
    const mg = _color.g;
    const mb = _color.b;
    for (let i = 0; i < 3; i += 1) {
      const sIdx = acquireSparkIndex();
      const spark = sparks[sIdx];
      const angle = Math.random() * Math.PI * 2;
      const speed = 0.7 + Math.random() * 1.4;
      spark.vx = Math.cos(angle) * speed;
      spark.vy = 0.8 + Math.random() * 1.4;
      spark.vz = Math.sin(angle) * speed;
      spark.age = 0;
      spark.life = 0.22 + Math.random() * 0.14;
      spark.baseScale = 0.45 + Math.random() * 0.3;
      spark.gravity = 2.5;
      spark.drag = 4.0;
      spark.px = _pos.x + (Math.random() - 0.5) * 0.28;
      spark.py = _pos.y + 0.18 + Math.random() * 0.25;
      spark.pz = _pos.z + (Math.random() - 0.5) * 0.28;

      _dir.set(spark.vx, spark.vy, spark.vz).normalize();
      _quat.setFromUnitVectors(_up, _dir);
      spark.qx = _quat.x;
      spark.qy = _quat.y;
      spark.qz = _quat.z;
      spark.qw = _quat.w;
      spark.r = mr;
      spark.g = mg;
      spark.b = mb;

      writeSparkInstance(
        sIdx,
        spark,
        spark.baseScale * 0.55,
        spark.baseScale * 1.5,
        spark.baseScale * 0.55,
        0.9
      );
    }
    syncLayer(sparkLayer, sparkCount);
  }

  /**
   * Advance all active VFX by `dt` seconds and automatically retire expired effects.
   * @param {number} dt Delta time in seconds
   */
  function update(dt) {
    if (disposed || !Number.isFinite(dt) || dt <= 0) return;
    const step = Math.min(dt, 0.1);

    // 1. Update sparks
    if (sparkCount > 0) {
      let i = 0;
      while (i < sparkCount) {
        const s = sparks[i];
        s.age += step;
        if (s.age >= s.life) {
          sparkCount -= 1;
          if (i !== sparkCount) {
            sparks[i] = sparks[sparkCount];
            sparks[sparkCount] = s;
          }
          continue;
        }

        const t = s.age / s.life;
        const inv = 1 - t;
        const damping = Math.exp(-s.drag * step);
        s.vx *= damping;
        s.vz *= damping;
        s.vy = s.vy * damping - s.gravity * step;

        s.px += s.vx * step;
        s.py += s.vy * step;
        s.pz += s.vz * step;

        const speedSq = s.vx * s.vx + s.vy * s.vy + s.vz * s.vz;
        let speed = 0;
        if (speedSq > 1e-4) {
          speed = Math.sqrt(speedSq);
          const invSpeed = 1 / speed;
          _dir.set(s.vx * invSpeed, s.vy * invSpeed, s.vz * invSpeed);
          _quat.setFromUnitVectors(_up, _dir);
          s.qx = _quat.x;
          s.qy = _quat.y;
          s.qz = _quat.z;
          s.qw = _quat.w;
        }

        const shrink = 1 - t * 0.72;
        const stretch = 1.1 + Math.min(1.8, speed * 0.25);
        const xzScale = s.baseScale * 0.45 * shrink;
        const yScale = s.baseScale * stretch * shrink;
        const alpha = inv * Math.sqrt(inv);

        writeSparkInstance(i, s, xzScale, yScale, xzScale, alpha);
        i += 1;
      }
      syncLayer(sparkLayer, sparkCount);
    }

    // 2. Update core flashes
    if (flashCount > 0) {
      let i = 0;
      while (i < flashCount) {
        const f = flashes[i];
        f.age += step;
        if (f.age >= f.life) {
          flashCount -= 1;
          if (i !== flashCount) {
            flashes[i] = flashes[flashCount];
            flashes[flashCount] = f;
          }
          continue;
        }

        const t = f.age / f.life;
        const inv = 1 - t;
        const invSq = inv * inv;
        const easeOut = 1 - invSq * inv;
        const scale = f.startScale + (f.endScale - f.startScale) * easeOut;

        writeTranslateScale(flashLayer.matArr, i, f.px, f.py, f.pz, scale, scale, scale);
        writeColorAlpha(flashLayer.colArr, i, f.r, f.g, f.b, invSq * 0.95);
        i += 1;
      }
      syncLayer(flashLayer, flashCount);
    }

    // 3. Update Magicka 2 rune telegraph rings
    if (runeCount > 0) {
      let i = 0;
      while (i < runeCount) {
        const r = runes[i];
        r.age += step;
        if (r.age >= r.life) {
          runeCount -= 1;
          if (i !== runeCount) {
            runes[i] = runes[runeCount];
            runes[runeCount] = r;
          }
          continue;
        }

        const t = r.age / r.life;
        const inv = 1 - t;
        const easeOut = 1 - inv * inv * inv;
        const radius = r.maxRadius * (0.18 + 0.82 * easeOut);

        r.hexRotA += r.spinSpeed * step;
        r.hexRotB -= r.spinSpeed * 0.75 * step;

        const haloHeight = Math.max(0.05, 1.0 - t * 0.7);
        const haloY = 0.21 * haloHeight + t * 0.14;

        // Snappy fade-in over first 10%, smooth arcane fade-out afterward
        const fadeIn = t < 0.1 ? t * 10 : 1;
        const fadeOut = inv * Math.sqrt(inv);
        const alpha = fadeIn * fadeOut;

        writeRuneInstances(i, r, radius, haloHeight, haloY, alpha);
        i += 1;
      }
      syncLayer(runeOuterLayer, runeCount);
      syncLayer(runeHexLayer, runeCount * 2);
      syncLayer(runeInnerLayer, runeCount);
      syncLayer(runeHaloLayer, runeCount);
    }

    // 4. Update dash afterimage puffs
    if (puffCount > 0) {
      let i = 0;
      while (i < puffCount) {
        const p = puffs[i];
        p.age += step;
        if (p.age >= p.life) {
          puffCount -= 1;
          if (i !== puffCount) {
            puffs[i] = puffs[puffCount];
            puffs[puffCount] = p;
          }
          continue;
        }

        const t = p.age / p.life;
        const inv = 1 - t;
        const easeOut = 1 - inv * inv;
        p.px += p.vx * step;
        p.py += p.vy * step;
        p.pz += p.vz * step;
        p.rotX += p.rx * step;
        p.rotY += p.ry * step;
        p.rotZ += p.rz * step;

        const scale = p.startScale + (p.endScale - p.startScale) * easeOut;
        const alpha = inv * Math.sqrt(inv) * 0.62;
        writePuffInstance(i, p, scale, alpha);
        i += 1;
      }
      syncLayer(puffLayer, puffCount);
    }

    // 5. Update dash slip rings
    if (dashRingCount > 0) {
      let i = 0;
      while (i < dashRingCount) {
        const d = dashRings[i];
        d.age += step;
        if (d.age >= d.life) {
          dashRingCount -= 1;
          if (i !== dashRingCount) {
            dashRings[i] = dashRings[dashRingCount];
            dashRings[dashRingCount] = d;
          }
          continue;
        }

        const t = d.age / d.life;
        const inv = 1 - t;
        const sqrtInv = Math.sqrt(inv);
        const easeOut = 1 - inv * inv * sqrtInv;
        const scale = d.startScale + (d.endScale - d.startScale) * easeOut;
        const alpha = inv * sqrtInv * 0.72;

        writeTranslateScale(dashRingLayer.matArr, i, d.px, d.py, d.pz, scale, scale, scale);
        writeColorAlpha(dashRingLayer.colArr, i, d.r, d.g, d.b, alpha);
        i += 1;
      }
      syncLayer(dashRingLayer, dashRingCount);
    }
  }

  /**
   * Immediately hide and retire all currently active VFX instances.
   */
  function clear() {
    sparkCount = 0;
    flashCount = 0;
    runeCount = 0;
    puffCount = 0;
    dashRingCount = 0;
    sparkRecycle = 0;
    flashRecycle = 0;
    runeRecycle = 0;
    puffRecycle = 0;
    dashRingRecycle = 0;
    for (let i = 0; i < allLayers.length; i += 1) {
      allLayers[i].mesh.count = 0;
      allLayers[i].mesh.visible = false;
    }
  }

  /**
   * Cleanly detach VFX root from scene and dispose all GPU geometries & materials.
   */
  function dispose() {
    if (disposed) return;
    disposed = true;
    clear();
    if (vfxGroup.parent) {
      vfxGroup.parent.remove(vfxGroup);
    }
    for (let i = 0; i < ownedGeometries.length; i += 1) {
      ownedGeometries[i].dispose();
    }
    for (let i = 0; i < ownedMaterials.length; i += 1) {
      ownedMaterials[i].dispose();
    }
  }

  return {
    spawnBurst,
    spawnRunePulse,
    spawnDashTrail,
    update,
    clear,
    dispose,
  };
}
