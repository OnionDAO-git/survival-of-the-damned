/**
 * Magicka 2-inspired 3D VFX Engine for Three.js.
 *
 * Zero external imports — pass the active THREE namespace and target THREE.Scene
 * into `createVfxEngine(THREE, scene)`.
 *
 * All geometries are shared and all mesh/material instances are object-pooled
 * with bounded caps. Expired effects are automatically removed from the scene
 * and returned to their pools with zero per-frame allocations or memory leaks.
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

  // ---- Scratch math objects (reused to avoid GC churn) ----
  const _up = new THREE.Vector3(0, 1, 0);
  const _dir = new THREE.Vector3();
  const _quat = new THREE.Quaternion();
  const _color = new THREE.Color();
  const _white = new THREE.Color(0xffffff);

  // ---- Shared lightweight geometries ----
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

  // ---- Helpers ----
  function makeAdditiveMaterial(opacity = 1, doubleSide = true) {
    return new THREE.MeshBasicMaterial({
      color: 0xffffff,
      transparent: true,
      opacity,
      blending: THREE.AdditiveBlending,
      depthWrite: false,
      side: doubleSide ? THREE.DoubleSide : THREE.FrontSide,
    });
  }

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

  function resolveColor(color, target, whiteMix = 0) {
    target.set(color !== undefined && color !== null ? color : 0x38bdf8);
    if (whiteMix > 0) {
      target.lerp(_white, whiteMix);
    }
    return target;
  }

  function createPool(maxSize, factory, prewarmCount) {
    const free = [];
    const active = [];
    let totalCreated = 0;

    function acquire() {
      let item;
      if (free.length > 0) {
        item = free.pop();
      } else if (totalCreated < maxSize) {
        item = factory();
        totalCreated += 1;
      } else {
        // Recycle the oldest active effect so memory stays strictly bounded.
        item = active.shift();
        scene.remove(item.object);
      }
      active.push(item);
      scene.add(item.object);
      return item;
    }

    function releaseAt(index) {
      const item = active[index];
      scene.remove(item.object);
      // Swap-remove in O(1)
      const last = active.length - 1;
      if (index !== last) {
        active[index] = active[last];
      }
      active.pop();
      free.push(item);
    }

    for (let i = 0; i < prewarmCount && totalCreated < maxSize; i += 1) {
      free.push(factory());
      totalCreated += 1;
    }

    return { free, active, acquire, releaseAt };
  }

  // ---- Pools ----
  const sparkPool = createPool(
    MAX_SPARKS,
    () => {
      const mat = makeAdditiveMaterial(1, false);
      const mesh = new THREE.Mesh(sparkGeo, mat);
      mesh.frustumCulled = false;
      return {
        object: mesh,
        mat,
        vx: 0,
        vy: 0,
        vz: 0,
        age: 0,
        life: 0.4,
        baseScale: 1,
        gravity: 9.5,
        drag: 3.2,
      };
    },
    32
  );

  const flashPool = createPool(
    MAX_FLASHES,
    () => {
      const mat = makeAdditiveMaterial(0.95, false);
      const mesh = new THREE.Mesh(flashGeo, mat);
      mesh.frustumCulled = false;
      return {
        object: mesh,
        mat,
        age: 0,
        life: 0.18,
        startScale: 0.45,
        endScale: 2.6,
      };
    },
    4
  );

  const runePool = createPool(
    MAX_RUNES,
    () => {
      const group = new THREE.Group();

      const outerMat = makeAdditiveMaterial(1, true);
      const outerMesh = new THREE.Mesh(runeOuterGeo, outerMat);
      outerMesh.frustumCulled = false;

      const hexMatA = makeAdditiveMaterial(0.85, true);
      const hexMeshA = new THREE.Mesh(runeHexGeo, hexMatA);
      hexMeshA.position.y = 0.01;
      hexMeshA.frustumCulled = false;

      const hexMatB = makeAdditiveMaterial(0.75, true);
      const hexMeshB = new THREE.Mesh(runeHexGeo, hexMatB);
      hexMeshB.position.y = 0.015;
      hexMeshB.rotation.y = Math.PI / 6;
      hexMeshB.frustumCulled = false;

      const innerMat = makeAdditiveMaterial(0.22, true);
      const innerMesh = new THREE.Mesh(runeInnerGeo, innerMat);
      innerMesh.position.y = 0.005;
      innerMesh.frustumCulled = false;

      const haloMat = makeAdditiveMaterial(0.42, true);
      const haloMesh = new THREE.Mesh(runeHaloGeo, haloMat);
      haloMesh.position.y = 0.21;
      haloMesh.frustumCulled = false;

      group.add(outerMesh, hexMeshA, hexMeshB, innerMesh, haloMesh);

      return {
        object: group,
        outerMesh,
        outerMat,
        hexMeshA,
        hexMatA,
        hexMeshB,
        hexMatB,
        innerMesh,
        innerMat,
        haloMesh,
        haloMat,
        age: 0,
        life: 0.78,
        maxRadius: 3.0,
        spinSpeed: 1.9,
      };
    },
    4
  );

  const puffPool = createPool(
    MAX_PUFFS,
    () => {
      const mat = makeAdditiveMaterial(0.65, false);
      const mesh = new THREE.Mesh(puffGeo, mat);
      mesh.frustumCulled = false;
      return {
        object: mesh,
        mat,
        vx: 0,
        vy: 0,
        vz: 0,
        rx: 0,
        ry: 0,
        rz: 0,
        age: 0,
        life: 0.34,
        startScale: 0.75,
        endScale: 2.1,
      };
    },
    8
  );

  const dashRingPool = createPool(
    MAX_DASH_RINGS,
    () => {
      const mat = makeAdditiveMaterial(0.7, true);
      const mesh = new THREE.Mesh(dashRingGeo, mat);
      mesh.frustumCulled = false;
      return {
        object: mesh,
        mat,
        age: 0,
        life: 0.26,
        startScale: 0.7,
        endScale: 2.4,
      };
    },
    8
  );

  const _pos = { x: 0, y: 0, z: 0 };

  // ---- Public API ----

  /**
   * Spawn an elemental Magicka 2-style spark burst with a brief hot core flash.
   * @param {THREE.Vector3|{x:number,y:number,z:number}|number[]} pos
   * @param {number|string|THREE.Color} color
   * @param {number} [count=18]
   */
  function spawnBurst(pos, color = 0x38bdf8, count = 18) {
    readPos(pos, _pos);
    const n = Math.max(1, Math.min(64, Math.floor(Number.isFinite(count) ? count : 18)));

    // Central core flash
    const flash = flashPool.acquire();
    flash.age = 0;
    flash.life = 0.17;
    flash.startScale = 0.45;
    flash.endScale = 2.4 + Math.min(1.4, n * 0.03);
    flash.object.position.set(_pos.x, _pos.y + 0.08, _pos.z);
    flash.object.scale.setScalar(flash.startScale);
    flash.mat.color.copy(resolveColor(color, _color, 0.55));
    flash.mat.opacity = 0.95;

    // Radiating directional sparks
    for (let i = 0; i < n; i += 1) {
      const spark = sparkPool.acquire();
      const angle = (Math.PI * 2 * i) / n + (Math.random() - 0.5) * 0.45;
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

      spark.object.position.set(
        _pos.x + (Math.random() - 0.5) * 0.16,
        _pos.y + 0.08 + Math.random() * 0.12,
        _pos.z + (Math.random() - 0.5) * 0.16
      );

      _dir.set(spark.vx, spark.vy, spark.vz).normalize();
      _quat.setFromUnitVectors(_up, _dir);
      spark.object.quaternion.copy(_quat);
      spark.object.scale.set(
        spark.baseScale * 0.5,
        spark.baseScale * 2.1,
        spark.baseScale * 0.5
      );

      const hotMix = 0.15 + Math.random() * 0.4;
      spark.mat.color.copy(resolveColor(color, _color, hotMix));
      spark.mat.opacity = 1;
    }
  }

  /**
   * Spawn a Magicka 2-style expanding arcane rune telegraph ring on the ground.
   * @param {THREE.Vector3|{x:number,y:number,z:number}|number[]} pos
   * @param {number|string|THREE.Color} color
   * @param {number} [maxRadius=3.0]
   */
  function spawnRunePulse(pos, color = 0x38bdf8, maxRadius = 3.0) {
    readPos(pos, _pos);
    const radius = Math.max(0.4, Number.isFinite(maxRadius) ? maxRadius : 3.0);

    const rune = runePool.acquire();
    rune.age = 0;
    rune.life = 0.78;
    rune.maxRadius = radius;
    rune.spinSpeed = 1.85;

    rune.object.position.set(_pos.x, _pos.y + 0.05, _pos.z);
    const initialR = radius * 0.18;
    rune.object.scale.set(initialR, 1, initialR);

    rune.hexMeshA.rotation.y = Math.random() * Math.PI;
    rune.hexMeshB.rotation.y = rune.hexMeshA.rotation.y + Math.PI / 6;
    rune.haloMesh.scale.set(1, 1, 1);
    rune.haloMesh.position.y = 0.21;

    rune.outerMat.color.copy(resolveColor(color, _color, 0.35));
    rune.hexMatA.color.copy(resolveColor(color, _color, 0.18));
    rune.hexMatB.color.copy(resolveColor(color, _color, 0.08));
    rune.innerMat.color.copy(resolveColor(color, _color, 0.0));
    rune.haloMat.color.copy(resolveColor(color, _color, 0.25));

    rune.outerMat.opacity = 0.01;
    rune.hexMatA.opacity = 0.01;
    rune.hexMatB.opacity = 0.01;
    rune.innerMat.opacity = 0.01;
    rune.haloMat.opacity = 0.01;
  }

  /**
   * Spawn a dash afterimage puff with a slip ring and trailing elemental motes.
   * @param {THREE.Vector3|{x:number,y:number,z:number}|number[]} pos
   * @param {number|string|THREE.Color} color
   */
  function spawnDashTrail(pos, color = 0x38bdf8) {
    readPos(pos, _pos);

    // Wispy expanding afterimage puff
    const puff = puffPool.acquire();
    puff.age = 0;
    puff.life = 0.3 + Math.random() * 0.1;
    puff.startScale = 0.68 + Math.random() * 0.22;
    puff.endScale = 1.9 + Math.random() * 0.5;
    puff.vx = (Math.random() - 0.5) * 0.9;
    puff.vy = 0.65 + Math.random() * 0.6;
    puff.vz = (Math.random() - 0.5) * 0.9;
    puff.rx = (Math.random() - 0.5) * 4.5;
    puff.ry = (Math.random() - 0.5) * 4.5;
    puff.rz = (Math.random() - 0.5) * 4.5;

    puff.object.position.set(
      _pos.x + (Math.random() - 0.5) * 0.18,
      _pos.y + 0.28 + Math.random() * 0.15,
      _pos.z + (Math.random() - 0.5) * 0.18
    );
    puff.object.scale.setScalar(puff.startScale);
    puff.mat.color.copy(resolveColor(color, _color, 0.22));
    puff.mat.opacity = 0.62;

    // Ground/air slip ring
    const ring = dashRingPool.acquire();
    ring.age = 0;
    ring.life = 0.25;
    ring.startScale = 0.65;
    ring.endScale = 2.35;
    ring.object.position.set(_pos.x, _pos.y + 0.06, _pos.z);
    ring.object.scale.setScalar(ring.startScale);
    ring.mat.color.copy(resolveColor(color, _color, 0.35));
    ring.mat.opacity = 0.72;

    // 3 lightweight trailing elemental motes
    for (let i = 0; i < 3; i += 1) {
      const spark = sparkPool.acquire();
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

      spark.object.position.set(
        _pos.x + (Math.random() - 0.5) * 0.28,
        _pos.y + 0.18 + Math.random() * 0.25,
        _pos.z + (Math.random() - 0.5) * 0.28
      );
      _dir.set(spark.vx, spark.vy, spark.vz).normalize();
      _quat.setFromUnitVectors(_up, _dir);
      spark.object.quaternion.copy(_quat);
      spark.object.scale.set(
        spark.baseScale * 0.55,
        spark.baseScale * 1.5,
        spark.baseScale * 0.55
      );
      spark.mat.color.copy(resolveColor(color, _color, 0.35));
      spark.mat.opacity = 0.9;
    }
  }

  /**
   * Advance all active VFX by `dt` seconds and automatically remove expired effects.
   * @param {number} dt Delta time in seconds
   */
  function update(dt) {
    if (!Number.isFinite(dt) || dt <= 0) return;
    const step = Math.min(dt, 0.1);

    // 1. Update sparks
    for (let i = sparkPool.active.length - 1; i >= 0; i -= 1) {
      const s = sparkPool.active[i];
      s.age += step;
      if (s.age >= s.life) {
        sparkPool.releaseAt(i);
        continue;
      }

      const t = s.age / s.life;
      const damping = Math.exp(-s.drag * step);
      s.vx *= damping;
      s.vz *= damping;
      s.vy = s.vy * damping - s.gravity * step;

      s.object.position.x += s.vx * step;
      s.object.position.y += s.vy * step;
      s.object.position.z += s.vz * step;

      const speedSq = s.vx * s.vx + s.vy * s.vy + s.vz * s.vz;
      if (speedSq > 1e-4) {
        const invSpeed = 1 / Math.sqrt(speedSq);
        _dir.set(s.vx * invSpeed, s.vy * invSpeed, s.vz * invSpeed);
        _quat.setFromUnitVectors(_up, _dir);
        s.object.quaternion.copy(_quat);
      }

      const shrink = 1 - t * 0.72;
      const stretch = 1.1 + Math.min(1.8, Math.sqrt(speedSq) * 0.25);
      s.object.scale.set(
        s.baseScale * 0.45 * shrink,
        s.baseScale * stretch * shrink,
        s.baseScale * 0.45 * shrink
      );
      s.mat.opacity = Math.pow(1 - t, 1.5);
    }

    // 2. Update core flashes
    for (let i = flashPool.active.length - 1; i >= 0; i -= 1) {
      const f = flashPool.active[i];
      f.age += step;
      if (f.age >= f.life) {
        flashPool.releaseAt(i);
        continue;
      }

      const t = f.age / f.life;
      const easeOut = 1 - Math.pow(1 - t, 3);
      const scale = f.startScale + (f.endScale - f.startScale) * easeOut;
      f.object.scale.setScalar(scale);
      f.mat.opacity = Math.pow(1 - t, 2.0) * 0.95;
    }

    // 3. Update Magicka 2 rune telegraph rings
    for (let i = runePool.active.length - 1; i >= 0; i -= 1) {
      const r = runePool.active[i];
      r.age += step;
      if (r.age >= r.life) {
        runePool.releaseAt(i);
        continue;
      }

      const t = r.age / r.life;
      const easeOut = 1 - Math.pow(1 - t, 3);
      const radius = r.maxRadius * (0.18 + 0.82 * easeOut);

      r.object.scale.set(radius, 1, radius);
      r.hexMeshA.rotation.y += r.spinSpeed * step;
      r.hexMeshB.rotation.y -= r.spinSpeed * 0.75 * step;

      // Vertical halo rises slightly then collapses cleanly
      const haloHeight = Math.max(0.05, 1.0 - t * 0.7);
      r.haloMesh.scale.set(1, haloHeight, 1);
      r.haloMesh.position.y = 0.21 * haloHeight + t * 0.14;

      // Snappy fade-in over first 10%, smooth arcane fade-out afterward
      const fadeIn = t < 0.1 ? t / 0.1 : 1;
      const fadeOut = Math.pow(1 - t, 1.45);
      const alpha = fadeIn * fadeOut;

      r.outerMat.opacity = alpha * 0.98;
      r.hexMatA.opacity = alpha * 0.84;
      r.hexMatB.opacity = alpha * 0.72;
      r.innerMat.opacity = alpha * 0.22;
      r.haloMat.opacity = alpha * 0.42;
    }

    // 4. Update dash afterimage puffs
    for (let i = puffPool.active.length - 1; i >= 0; i -= 1) {
      const p = puffPool.active[i];
      p.age += step;
      if (p.age >= p.life) {
        puffPool.releaseAt(i);
        continue;
      }

      const t = p.age / p.life;
      const easeOut = 1 - (1 - t) * (1 - t);
      p.object.position.x += p.vx * step;
      p.object.position.y += p.vy * step;
      p.object.position.z += p.vz * step;
      p.object.rotation.x += p.rx * step;
      p.object.rotation.y += p.ry * step;
      p.object.rotation.z += p.rz * step;

      const scale = p.startScale + (p.endScale - p.startScale) * easeOut;
      p.object.scale.setScalar(scale);
      p.mat.opacity = Math.pow(1 - t, 1.6) * 0.62;
    }

    // 5. Update dash slip rings
    for (let i = dashRingPool.active.length - 1; i >= 0; i -= 1) {
      const d = dashRingPool.active[i];
      d.age += step;
      if (d.age >= d.life) {
        dashRingPool.releaseAt(i);
        continue;
      }

      const t = d.age / d.life;
      const easeOut = 1 - Math.pow(1 - t, 2.5);
      const scale = d.startScale + (d.endScale - d.startScale) * easeOut;
      d.object.scale.setScalar(scale);
      d.mat.opacity = Math.pow(1 - t, 1.5) * 0.72;
    }
  }

  return {
    spawnBurst,
    spawnRunePulse,
    spawnDashTrail,
    update,
  };
}
