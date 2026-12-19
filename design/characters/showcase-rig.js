/**
 * Reusable 3D Character Turntable & Rim-Light Rig
 * Stylized RuneScape / Magicka 2 hero showcase for inspecting playable characters.
 *
 * Zero imports — receives THREE and containerEl directly.
 * Exports: createCharacterTurntable(THREE, containerEl)
 *   -> { setCharacter(charFactory, accentColor), dispose() }
 */

const TEXTURE_SLOTS = [
  'map',
  'normalMap',
  'roughnessMap',
  'metalnessMap',
  'emissiveMap',
  'aoMap',
  'alphaMap',
  'bumpMap',
  'envMap',
  'lightMap',
  'displacementMap',
  'specularMap',
];

function disposeMaterial(mat) {
  if (!mat) return;
  for (let i = 0; i < TEXTURE_SLOTS.length; i++) {
    const tex = mat[TEXTURE_SLOTS[i]];
    if (tex && typeof tex.dispose === 'function') {
      tex.dispose();
    }
  }
  if (typeof mat.dispose === 'function') {
    mat.dispose();
  }
}

function disposeObject3D(root) {
  if (!root) return;
  const geometries = new Set();
  const materials = new Set();

  root.traverse((obj) => {
    if (obj.geometry && typeof obj.geometry.dispose === 'function') {
      geometries.add(obj.geometry);
    }
    if (obj.material) {
      if (Array.isArray(obj.material)) {
        for (let i = 0; i < obj.material.length; i++) {
          if (obj.material[i]) materials.add(obj.material[i]);
        }
      } else {
        materials.add(obj.material);
      }
    }
  });

  geometries.forEach((geo) => geo.dispose());
  materials.forEach((mat) => disposeMaterial(mat));
}

function buildRunePedestal(THREE, initialAccent) {
  const pedestal = new THREE.Group();
  pedestal.name = 'RunePedestal';

  const baseStoneMat = new THREE.MeshStandardMaterial({
    color: 0x1d2436,
    roughness: 0.86,
    metalness: 0.14,
    flatShading: true,
  });

  const midStoneMat = new THREE.MeshStandardMaterial({
    color: 0x2b354b,
    roughness: 0.78,
    metalness: 0.16,
    flatShading: true,
  });

  const topStoneMat = new THREE.MeshStandardMaterial({
    color: 0x36435e,
    roughness: 0.72,
    metalness: 0.12,
    flatShading: true,
  });

  const runeGlowMat = new THREE.MeshStandardMaterial({
    color: 0xffffff,
    emissive: new THREE.Color(initialAccent),
    emissiveIntensity: 1.85,
    roughness: 0.3,
    metalness: 0.1,
  });

  const auraMat = new THREE.MeshBasicMaterial({
    color: new THREE.Color(initialAccent),
    transparent: true,
    opacity: 0.28,
    side: THREE.DoubleSide,
    depthWrite: false,
    blending: THREE.AdditiveBlending,
  });

  // Top surface sits cleanly at y = 0 so grounded characters stand flush on stone.
  // 1. Wide beveled foundation plinth
  const basePlinth = new THREE.Mesh(
    new THREE.CylinderGeometry(1.16, 1.3, 0.11, 12),
    baseStoneMat
  );
  basePlinth.position.y = -0.255;
  basePlinth.receiveShadow = true;
  pedestal.add(basePlinth);

  // 2. Main chiseled stone drum
  const midDrum = new THREE.Mesh(
    new THREE.CylinderGeometry(1.02, 1.15, 0.14, 12),
    midStoneMat
  );
  midDrum.position.y = -0.13;
  midDrum.receiveShadow = true;
  pedestal.add(midDrum);

  // 3. Top chamfered stone dais
  const topCap = new THREE.Mesh(
    new THREE.CylinderGeometry(0.9, 1.01, 0.06, 12),
    topStoneMat
  );
  topCap.position.y = -0.03;
  topCap.receiveShadow = true;
  pedestal.add(topCap);

  // 4. Inner recessed rune ring
  const runeRing = new THREE.Mesh(
    new THREE.TorusGeometry(0.81, 0.022, 8, 36),
    runeGlowMat
  );
  runeRing.rotation.x = Math.PI / 2;
  runeRing.position.y = 0.004;
  pedestal.add(runeRing);

  // 5. Outer carved stone lugs & glowing rune sigil inlays (8 radial points)
  const lugGeo = new THREE.BoxGeometry(0.18, 0.09, 0.14);
  const inlayGeo = new THREE.BoxGeometry(0.08, 0.035, 0.05);
  const radialCount = 8;
  for (let i = 0; i < radialCount; i++) {
    const angle = (i / radialCount) * Math.PI * 2;
    const cos = Math.cos(angle);
    const sin = Math.sin(angle);

    const lug = new THREE.Mesh(lugGeo, baseStoneMat);
    lug.position.set(cos * 1.06, -0.12, sin * 1.06);
    lug.rotation.y = -angle + Math.PI / 2;
    lug.receiveShadow = true;
    pedestal.add(lug);

    const inlay = new THREE.Mesh(inlayGeo, runeGlowMat);
    inlay.position.set(cos * 1.115, -0.115, sin * 1.115);
    inlay.rotation.y = -angle + Math.PI / 2;
    pedestal.add(inlay);
  }

  // 6. Subtle arcane outer aura halo
  const auraRing = new THREE.Mesh(
    new THREE.RingGeometry(0.96, 1.18, 36),
    auraMat
  );
  auraRing.rotation.x = -Math.PI / 2;
  auraRing.position.y = -0.195;
  pedestal.add(auraRing);

  return {
    group: pedestal,
    runeGlowMat,
    auraMat,
    auraRing,
  };
}

export function createCharacterTurntable(THREE, containerEl) {
  const defaultWidth = 336;
  const defaultHeight = 210;

  const getSize = () => ({
    width: Math.max(1, (containerEl && containerEl.clientWidth) || defaultWidth),
    height: Math.max(1, (containerEl && containerEl.clientHeight) || defaultHeight),
  });

  const initialSize = getSize();
  let disposed = false;

  // Renderer
  const renderer = new THREE.WebGLRenderer({
    alpha: true,
    antialias: true,
    powerPreference: 'high-performance',
  });
  renderer.setPixelRatio(Math.min(typeof window !== 'undefined' ? window.devicePixelRatio || 1 : 1, 2));
  renderer.setSize(initialSize.width, initialSize.height, false);
  renderer.setClearColor(0x000000, 0);
  renderer.toneMapping = THREE.ACESFilmicToneMapping;
  renderer.toneMappingExposure = 1.15;
  if (THREE.SRGBColorSpace) {
    renderer.outputColorSpace = THREE.SRGBColorSpace;
  }
  renderer.shadowMap.enabled = true;
  renderer.shadowMap.type = THREE.PCFSoftShadowMap;

  const canvas = renderer.domElement;
  canvas.style.display = 'block';
  canvas.style.width = '100%';
  canvas.style.height = '100%';
  canvas.style.cursor = 'grab';
  canvas.style.touchAction = 'none';

  if (containerEl) {
    containerEl.appendChild(canvas);
  }

  // Scene & Camera
  const scene = new THREE.Scene();

  const camera = new THREE.PerspectiveCamera(
    34,
    initialSize.width / initialSize.height,
    0.1,
    40
  );
  camera.position.set(0, 1.42, 4.35);
  camera.lookAt(0, 0.96, 0);

  // Lighting Rig: Hemisphere fill + Warm Key + Strong Cool Rim + Accent Rim & Pedestal Uplight
  const hemiLight = new THREE.HemisphereLight(0xa5c8ff, 0x1a2033, 0.85);
  scene.add(hemiLight);

  // Warm key light (front-right, casts grounding shadow onto pedestal)
  const keyLight = new THREE.DirectionalLight(0xffddb3, 2.3);
  keyLight.position.set(2.8, 4.4, 3.2);
  keyLight.castShadow = true;
  keyLight.shadow.mapSize.width = 512;
  keyLight.shadow.mapSize.height = 512;
  keyLight.shadow.camera.near = 0.5;
  keyLight.shadow.camera.far = 14;
  keyLight.shadow.camera.left = -2.2;
  keyLight.shadow.camera.right = 2.2;
  keyLight.shadow.camera.top = 2.6;
  keyLight.shadow.camera.bottom = -1.2;
  keyLight.shadow.bias = -0.0005;
  scene.add(keyLight);

  // Strong cool rim light (back-left, carves crisp RuneScape/Magicka 2 silhouette)
  const coolRimLight = new THREE.DirectionalLight(0x5cc8ff, 2.85);
  coolRimLight.position.set(-3.2, 2.8, -3.4);
  scene.add(coolRimLight);

  // Secondary accent rim light (back-right, tints silhouette with character accent)
  const accentRimLight = new THREE.DirectionalLight(0x38bdf8, 1.35);
  accentRimLight.position.set(2.5, 2.1, -2.9);
  scene.add(accentRimLight);

  // Pedestal arcane uplight
  const pedestalLight = new THREE.PointLight(0x38bdf8, 2.2, 4.8, 1.8);
  pedestalLight.position.set(0, 0.22, 0.35);
  scene.add(pedestalLight);

  // Turntable root (pedestal + active character spin together)
  const turntableGroup = new THREE.Group();
  turntableGroup.name = 'CharacterTurntableGroup';
  turntableGroup.rotation.y = -0.35;
  scene.add(turntableGroup);

  const defaultAccent = 0x38bdf8;
  const pedestal = buildRunePedestal(THREE, defaultAccent);
  turntableGroup.add(pedestal.group);

  // Character state
  let currentCharWrapper = null;
  let currentCharInstance = null;
  let currentUpdateFn = null;

  const tmpColor = new THREE.Color(defaultAccent);
  const rimBlendWhite = new THREE.Color(0xdbeafe);

  function applyAccentColor(accentColor) {
    try {
      tmpColor.set(accentColor !== undefined && accentColor !== null ? accentColor : defaultAccent);
    } catch (_) {
      tmpColor.set(defaultAccent);
    }
    pedestal.runeGlowMat.emissive.copy(tmpColor);
    pedestal.auraMat.color.copy(tmpColor);
    pedestalLight.color.copy(tmpColor);
    accentRimLight.color.copy(tmpColor).lerp(rimBlendWhite, 0.25);
  }

  function clearCurrentCharacter() {
    if (currentCharInstance && typeof currentCharInstance.dispose === 'function') {
      try {
        currentCharInstance.dispose();
      } catch (_) {
        // Ignore custom dispose errors; fallback traversal still frees GPU resources
      }
    }
    if (currentCharWrapper) {
      turntableGroup.remove(currentCharWrapper);
      disposeObject3D(currentCharWrapper);
    }
    currentCharWrapper = null;
    currentCharInstance = null;
    currentUpdateFn = null;
  }

  function setCharacter(charFactory, accentColor) {
    if (disposed) return;

    clearCurrentCharacter();
    applyAccentColor(accentColor);

    if (!charFactory) return;

    const instance = typeof charFactory === 'function' ? charFactory(THREE) : charFactory;
    if (!instance) return;

    const charRoot =
      instance.group ||
      instance.mesh ||
      instance.root ||
      instance.model ||
      (instance.isObject3D ? instance : null);

    if (!charRoot) return;

    const updateFn =
      typeof instance.update === 'function'
        ? instance.update.bind(instance)
        : typeof charRoot.update === 'function'
          ? charRoot.update.bind(charRoot)
          : null;

    // Run an initial pose update at t = 0 so bounding box reflects resting stance
    if (updateFn) {
      try {
        updateFn(0, 0);
      } catch (_) {
        // Continue even if character update ignores t = 0
      }
    }

    // Enable shadow casting/receiving across all character meshes
    charRoot.traverse((obj) => {
      if (obj.isMesh) {
        obj.castShadow = true;
        obj.receiveShadow = true;
      }
    });

    const wrapper = new THREE.Group();
    wrapper.name = 'ActiveCharacterWrapper';
    wrapper.add(charRoot);

    // Normalize scale & ground feet flush on the stone pedestal (y = 0)
    // Apply transforms to wrapper so charRoot's own local transforms remain free for update(t)
    wrapper.updateMatrixWorld(true);
    const box = new THREE.Box3().setFromObject(charRoot);
    if (!box.isEmpty()) {
      const size = new THREE.Vector3();
      box.getSize(size);

      const targetHeight = 1.92;
      const scale = size.y > 0.01 ? targetHeight / size.y : 1;
      wrapper.scale.setScalar(scale);

      wrapper.updateMatrixWorld(true);
      const scaledBox = new THREE.Box3().setFromObject(wrapper);
      const scaledCenter = new THREE.Vector3();
      scaledBox.getCenter(scaledCenter);

      wrapper.position.x -= scaledCenter.x;
      wrapper.position.z -= scaledCenter.z;
      wrapper.position.y -= scaledBox.min.y;
    }

    turntableGroup.add(wrapper);
    turntableGroup.rotation.y = -0.35;
    dragVelocity = 0;

    currentCharWrapper = wrapper;
    currentCharInstance = instance;
    currentUpdateFn = updateFn;
  }

  // Pointer drag-to-spin + smooth auto-rotation
  const AUTO_SPIN_SPEED = 0.46; // rad/s
  let isDragging = false;
  let activePointerId = null;
  let lastPointerX = 0;
  let dragVelocity = 0;
  let autoSpinBlend = 1;
  let resumeCooldown = 0;

  function onPointerDown(e) {
    if (e.button !== undefined && e.button !== 0 && e.pointerType === 'mouse') return;
    isDragging = true;
    activePointerId = e.pointerId;
    lastPointerX = e.clientX;
    dragVelocity = 0;
    autoSpinBlend = 0;
    resumeCooldown = 0;
    canvas.style.cursor = 'grabbing';
    try {
      canvas.setPointerCapture(e.pointerId);
    } catch (_) {
      // Ignore if pointer capture is unsupported
    }
  }

  function onPointerMove(e) {
    if (!isDragging || (activePointerId !== null && e.pointerId !== activePointerId)) return;
    const dx = e.clientX - lastPointerX;
    lastPointerX = e.clientX;
    const deltaAngle = dx * 0.012;
    turntableGroup.rotation.y += deltaAngle;
    dragVelocity = deltaAngle * 60; // approx rad/s
  }

  function endDrag(e) {
    if (!isDragging) return;
    if (activePointerId !== null && e && e.pointerId !== undefined && e.pointerId !== activePointerId) {
      return;
    }
    if (activePointerId !== null) {
      try {
        canvas.releasePointerCapture(activePointerId);
      } catch (_) {
        // Ignore if already released
      }
    }
    isDragging = false;
    activePointerId = null;
    resumeCooldown = 1.1;
    canvas.style.cursor = 'grab';
  }

  canvas.addEventListener('pointerdown', onPointerDown);
  canvas.addEventListener('pointermove', onPointerMove);
  canvas.addEventListener('pointerup', endDrag);
  canvas.addEventListener('pointercancel', endDrag);

  // Responsive resizing
  function handleResize() {
    if (disposed) return;
    const { width, height } = getSize();
    camera.aspect = width / height;
    camera.updateProjectionMatrix();
    renderer.setSize(width, height, false);
  }

  let resizeObserver = null;
  if (typeof ResizeObserver !== 'undefined' && containerEl) {
    resizeObserver = new ResizeObserver(handleResize);
    resizeObserver.observe(containerEl);
  } else if (typeof window !== 'undefined') {
    window.addEventListener('resize', handleResize);
  }

  // Animation loop
  let rafId = null;
  let startTime = 0;
  let lastFrameTime = 0;

  function animate(nowMs) {
    if (disposed) return;
    rafId = requestAnimationFrame(animate);

    if (!startTime) {
      startTime = nowMs;
      lastFrameTime = nowMs;
    }

    const t = (nowMs - startTime) * 0.001;
    const dt = Math.min((nowMs - lastFrameTime) * 0.001, 0.1);
    lastFrameTime = nowMs;

    // Turntable rotation: inertia damping after drag, then smooth auto-rotation resume
    if (!isDragging) {
      if (Math.abs(dragVelocity) > 0.001) {
        turntableGroup.rotation.y += dragVelocity * dt;
        dragVelocity *= Math.exp(-4.8 * dt);
      } else {
        dragVelocity = 0;
      }

      if (resumeCooldown > 0) {
        resumeCooldown = Math.max(0, resumeCooldown - dt);
      } else {
        autoSpinBlend = Math.min(1, autoSpinBlend + dt * 1.4);
        turntableGroup.rotation.y += AUTO_SPIN_SPEED * autoSpinBlend * dt;
      }
    }

    // Subtle magical pulse on the stone pedestal runes & uplight
    const pulse = 0.5 + 0.5 * Math.sin(t * 2.4);
    pedestal.runeGlowMat.emissiveIntensity = 1.55 + pulse * 0.65;
    pedestal.auraMat.opacity = 0.2 + pulse * 0.14;
    pedestalLight.intensity = 1.9 + pulse * 0.55;

    // Drive active character idle animation
    if (currentUpdateFn) {
      currentUpdateFn(t, dt);
    }

    renderer.render(scene, camera);
  }

  rafId = requestAnimationFrame(animate);

  function dispose() {
    if (disposed) return;
    disposed = true;

    if (rafId !== null) {
      cancelAnimationFrame(rafId);
      rafId = null;
    }

    if (resizeObserver) {
      resizeObserver.disconnect();
      resizeObserver = null;
    } else if (typeof window !== 'undefined') {
      window.removeEventListener('resize', handleResize);
    }

    canvas.removeEventListener('pointerdown', onPointerDown);
    canvas.removeEventListener('pointermove', onPointerMove);
    canvas.removeEventListener('pointerup', endDrag);
    canvas.removeEventListener('pointercancel', endDrag);

    clearCurrentCharacter();
    disposeObject3D(scene);

    renderer.dispose();
    if (canvas.parentNode) {
      canvas.parentNode.removeChild(canvas);
    }
  }

  return {
    setCharacter,
    dispose,
  };
}
