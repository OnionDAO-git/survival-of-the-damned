// Map Agent 9: Sky Dome, Starfield & Rim-Lighting Atmosphere
// Zero imports. Exports buildAtmosphere(THREE, scene).

const MOOD_PRESETS = {
  dusk: {
    zenith: '#070e1f',
    mid: '#13203d',
    horizon: '#283655',
    starOpacity: 0.72,
    discColor: '#ffd4a3',
    discOpacity: 0.9,
    haloColor: '#f59e6c',
    haloOpacity: 0.34,
    coronaOpacity: 0.14,
    discY: 54,
    discScale: 1.05,
    rimColor: '#7dd3fc',
    rimIntensity: 0.95,
  },
  night: {
    zenith: '#020510',
    mid: '#070f24',
    horizon: '#101d38',
    starOpacity: 0.98,
    discColor: '#dbeafe',
    discOpacity: 0.95,
    haloColor: '#93c5fd',
    haloOpacity: 0.38,
    coronaOpacity: 0.16,
    discY: 86,
    discScale: 0.96,
    rimColor: '#93c5fd',
    rimIntensity: 1.15,
  },
  day: {
    zenith: '#3b7fc4',
    mid: '#6ba4d9',
    horizon: '#a6cceb',
    starOpacity: 0.0,
    discColor: '#fffbeb',
    discOpacity: 0.92,
    haloColor: '#fde68a',
    haloOpacity: 0.42,
    coronaOpacity: 0.18,
    discY: 108,
    discScale: 1.12,
    rimColor: '#bae6fd',
    rimIntensity: 0.55,
  },
};

const STAR_PALETTE_HEX = ['#ffffff', '#dbeafe', '#bfdbfe', '#fef3c7', '#e0f2fe'];

function createSeededRandom(seed) {
  let state = seed >>> 0;
  return function next() {
    state = (state * 1664525 + 1013904223) >>> 0;
    return state / 4294967296;
  };
}

function createRadialTexture(THREE, size, stops) {
  if (typeof document === 'undefined') return null;
  const canvas = document.createElement('canvas');
  canvas.width = size;
  canvas.height = size;
  const ctx = canvas.getContext('2d');
  if (!ctx) return null;

  const half = size * 0.5;
  const grad = ctx.createRadialGradient(half, half, 0, half, half, half);
  for (let i = 0; i < stops.length; i++) {
    grad.addColorStop(stops[i][0], stops[i][1]);
  }
  ctx.fillStyle = grad;
  ctx.fillRect(0, 0, size, size);

  const texture = new THREE.CanvasTexture(canvas);
  texture.needsUpdate = true;
  return texture;
}

function colorsClose(a, b) {
  return (
    Math.abs(a.r - b.r) +
    Math.abs(a.g - b.g) +
    Math.abs(a.b - b.b)
  ) < 3e-4;
}

export function buildAtmosphere(THREE, scene) {
  const group = new THREE.Group();
  group.name = 'sky-and-atmosphere';
  group.matrixAutoUpdate = false;
  group.updateMatrix();

  const initial = MOOD_PRESETS.dusk;

  // ---------------------------------------------------------
  // 1. Gradient Sky Dome (fits safely inside camera far=450)
  // ---------------------------------------------------------
  const skyUniforms = {
    uZenithColor: { value: new THREE.Color(initial.zenith) },
    uMidColor: { value: new THREE.Color(initial.mid) },
    uHorizonColor: { value: new THREE.Color(initial.horizon) },
  };

  const skyMat = new THREE.ShaderMaterial({
    uniforms: skyUniforms,
    vertexShader: [
      'varying vec3 vLocalPos;',
      'void main() {',
      '  vLocalPos = normalize(position);',
      '  gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);',
      '}',
    ].join('\n'),
    fragmentShader: [
      'uniform vec3 uZenithColor;',
      'uniform vec3 uMidColor;',
      'uniform vec3 uHorizonColor;',
      'varying vec3 vLocalPos;',
      'void main() {',
      '  float h = clamp(vLocalPos.y, 0.0, 1.0);',
      '  vec3 lower = mix(uHorizonColor, uMidColor, smoothstep(0.0, 0.32, h));',
      '  vec3 col = mix(lower, uZenithColor, smoothstep(0.28, 0.88, h));',
      '  gl_FragColor = vec4(col, 1.0);',
      '}',
    ].join('\n'),
    side: THREE.BackSide,
    depthWrite: false,
    fog: false,
  });

  const skyGeo = new THREE.SphereGeometry(235, 28, 16);
  const skyDome = new THREE.Mesh(skyGeo, skyMat);
  skyDome.name = 'atmosphere-sky-dome';
  skyDome.renderOrder = -3;
  skyDome.matrixAutoUpdate = false;
  skyDome.updateMatrix();
  group.add(skyDome);

  // ---------------------------------------------------------
  // 2. Crisp Starfield Dome (400 stars, zero per-star CPU loop)
  // ---------------------------------------------------------
  const STAR_COUNT = 400;
  const rand = createSeededRandom(90421);
  const starPositions = new Float32Array(STAR_COUNT * 3);
  const starColors = new Float32Array(STAR_COUNT * 3);

  const scratchColor = new THREE.Color();
  const paletteRgb = new Float32Array(STAR_PALETTE_HEX.length * 3);
  for (let i = 0; i < STAR_PALETTE_HEX.length; i++) {
    scratchColor.set(STAR_PALETTE_HEX[i]);
    paletteRgb[i * 3] = scratchColor.r;
    paletteRgb[i * 3 + 1] = scratchColor.g;
    paletteRgb[i * 3 + 2] = scratchColor.b;
  }

  for (let i = 0; i < STAR_COUNT; i++) {
    // Upper hemisphere distribution, kept cleanly above horizon
    const u = rand();
    const v = rand();
    const theta = u * Math.PI * 2;
    const minCos = 0.09; // ~5 degrees above horizon
    const cosPhi = minCos + v * (1 - minCos);
    const sinPhi = Math.sqrt(Math.max(0, 1 - cosPhi * cosPhi));
    const radius = 206 + rand() * 18;
    const base = i * 3;

    starPositions[base] = Math.cos(theta) * sinPhi * radius;
    starPositions[base + 1] = cosPhi * radius;
    starPositions[base + 2] = Math.sin(theta) * sinPhi * radius;

    const palOff = Math.floor(rand() * STAR_PALETTE_HEX.length) * 3;
    const brightness = 0.65 + rand() * 0.35;
    starColors[base] = paletteRgb[palOff] * brightness;
    starColors[base + 1] = paletteRgb[palOff + 1] * brightness;
    starColors[base + 2] = paletteRgb[palOff + 2] * brightness;
  }

  const starGeo = new THREE.BufferGeometry();
  starGeo.setAttribute('position', new THREE.BufferAttribute(starPositions, 3));
  starGeo.setAttribute('color', new THREE.BufferAttribute(starColors, 3));

  const starTex = createRadialTexture(THREE, 32, [
    [0.0, 'rgba(255,255,255,1.0)'],
    [0.35, 'rgba(255,255,255,0.92)'],
    [0.7, 'rgba(220,238,255,0.28)'],
    [1.0, 'rgba(220,238,255,0.0)'],
  ]);

  const starMat = new THREE.PointsMaterial({
    size: 2.35,
    sizeAttenuation: true,
    vertexColors: true,
    map: starTex || null,
    transparent: true,
    opacity: initial.starOpacity,
    depthWrite: false,
    fog: false,
    blending: THREE.AdditiveBlending,
  });

  const starField = new THREE.Points(starGeo, starMat);
  starField.name = 'atmosphere-starfield';
  starField.renderOrder = -2;
  starField.matrixAutoUpdate = false;
  starField.updateMatrix();
  group.add(starField);

  // ---------------------------------------------------------
  // 3. Subtle Moon / Sun Celestial Disc (single shared CircleGeometry)
  // ---------------------------------------------------------
  const celestialGroup = new THREE.Group();
  celestialGroup.name = 'atmosphere-celestial-disc';
  const celestialAzimuthX = -68;
  const celestialAzimuthZ = -172;
  celestialGroup.position.set(celestialAzimuthX, initial.discY, celestialAzimuthZ);
  celestialGroup.scale.setScalar(initial.discScale);
  celestialGroup.lookAt(0, 0, 0);
  celestialGroup.matrixAutoUpdate = false;
  celestialGroup.updateMatrix();

  const unitCircleGeo = new THREE.CircleGeometry(1, 32);

  const discMat = new THREE.MeshBasicMaterial({
    color: new THREE.Color(initial.discColor),
    transparent: true,
    opacity: initial.discOpacity,
    fog: false,
    depthWrite: false,
  });
  const discMesh = new THREE.Mesh(unitCircleGeo, discMat);
  discMesh.scale.set(6.8, 6.8, 1);
  discMesh.renderOrder = -1;
  discMesh.matrixAutoUpdate = false;
  discMesh.updateMatrix();
  celestialGroup.add(discMesh);

  const haloTex = createRadialTexture(THREE, 64, [
    [0.0, 'rgba(255,255,255,0.85)'],
    [0.3, 'rgba(255,255,255,0.42)'],
    [0.65, 'rgba(255,255,255,0.10)'],
    [1.0, 'rgba(255,255,255,0.0)'],
  ]);

  const haloMat = new THREE.MeshBasicMaterial({
    color: new THREE.Color(initial.haloColor),
    map: haloTex || null,
    transparent: true,
    opacity: initial.haloOpacity,
    blending: THREE.AdditiveBlending,
    fog: false,
    depthWrite: false,
  });
  const haloMesh = new THREE.Mesh(unitCircleGeo, haloMat);
  haloMesh.scale.set(19, 19, 1);
  haloMesh.position.z = -0.15;
  haloMesh.renderOrder = -1;
  haloMesh.matrixAutoUpdate = false;
  haloMesh.updateMatrix();
  celestialGroup.add(haloMesh);

  const coronaMat = new THREE.MeshBasicMaterial({
    color: new THREE.Color(initial.haloColor),
    map: haloTex || null,
    transparent: true,
    opacity: initial.coronaOpacity,
    blending: THREE.AdditiveBlending,
    fog: false,
    depthWrite: false,
  });
  const coronaMesh = new THREE.Mesh(unitCircleGeo, coronaMat);
  coronaMesh.scale.set(34, 34, 1);
  coronaMesh.position.z = -0.3;
  coronaMesh.renderOrder = -1;
  coronaMesh.matrixAutoUpdate = false;
  coronaMesh.updateMatrix();
  celestialGroup.add(coronaMesh);

  group.add(celestialGroup);

  // ---------------------------------------------------------
  // 4. Shared Cool Rim-Light (opposite main key light at 45, 75, 40)
  // ---------------------------------------------------------
  const rimLight = new THREE.DirectionalLight(initial.rimColor, initial.rimIntensity);
  rimLight.name = 'atmosphere-rim-light';
  rimLight.position.set(-52, 42, -46);
  rimLight.castShadow = false;
  rimLight.matrixAutoUpdate = false;
  rimLight.updateMatrix();
  rimLight.target.position.set(0, 0, 0);
  rimLight.target.matrixAutoUpdate = false;
  rimLight.target.updateMatrix();
  group.add(rimLight);
  group.add(rimLight.target);

  if (scene) {
    scene.add(group);
  }

  // ---------------------------------------------------------
  // 5. Smooth Mood Transition State (zero-work fast path once settled)
  // ---------------------------------------------------------
  const target = {
    zenith: new THREE.Color(initial.zenith),
    mid: new THREE.Color(initial.mid),
    horizon: new THREE.Color(initial.horizon),
    starOpacity: initial.starOpacity,
    discColor: new THREE.Color(initial.discColor),
    discOpacity: initial.discOpacity,
    haloColor: new THREE.Color(initial.haloColor),
    haloOpacity: initial.haloOpacity,
    coronaOpacity: initial.coronaOpacity,
    discY: initial.discY,
    discScale: initial.discScale,
    rimColor: new THREE.Color(initial.rimColor),
    rimIntensity: initial.rimIntensity,
  };

  let activeMoodKey = 'dusk';
  let moodSettled = true;
  let currentHaloOpacity = initial.haloOpacity;
  let currentCoronaOpacity = initial.coronaOpacity;
  let currentDiscY = initial.discY;
  let currentDiscScale = initial.discScale;
  let lastT = null;
  let disposed = false;

  function syncCelestialTransform() {
    celestialGroup.position.set(celestialAzimuthX, currentDiscY, celestialAzimuthZ);
    celestialGroup.scale.setScalar(currentDiscScale);
    celestialGroup.updateMatrix();
    celestialGroup.lookAt(0, 0, 0);
    celestialGroup.updateMatrix();
  }

  function setMood(moodKey) {
    const resolvedKey = MOOD_PRESETS[moodKey] ? moodKey : 'dusk';
    if (resolvedKey === activeMoodKey && moodSettled) return;
    activeMoodKey = resolvedKey;
    const preset = MOOD_PRESETS[resolvedKey];
    target.zenith.set(preset.zenith);
    target.mid.set(preset.mid);
    target.horizon.set(preset.horizon);
    target.starOpacity = preset.starOpacity;
    target.discColor.set(preset.discColor);
    target.discOpacity = preset.discOpacity;
    target.haloColor.set(preset.haloColor);
    target.haloOpacity = preset.haloOpacity;
    target.coronaOpacity = preset.coronaOpacity;
    target.discY = preset.discY;
    target.discScale = preset.discScale;
    target.rimColor.set(preset.rimColor);
    target.rimIntensity = preset.rimIntensity;
    moodSettled = false;
  }

  function update(t) {
    if (disposed) return;
    const time = typeof t === 'number' && Number.isFinite(t) ? t : 0;
    const isSameTime = lastT !== null && time === lastT;
    const rawDt = lastT === null ? 1 / 60 : time - lastT;
    lastT = time;

    if (!moodSettled) {
      const dt = rawDt > 0 ? Math.min(rawDt, 0.1) : 1 / 60;
      const alpha = 1 - Math.exp(-dt * 4.5);

      // Smoothly interpolate sky dome gradient
      skyUniforms.uZenithColor.value.lerp(target.zenith, alpha);
      skyUniforms.uMidColor.value.lerp(target.mid, alpha);
      skyUniforms.uHorizonColor.value.lerp(target.horizon, alpha);

      // Smoothly interpolate starfield visibility
      starMat.opacity += (target.starOpacity - starMat.opacity) * alpha;
      starField.visible = starMat.opacity > 0.005;

      // Smoothly interpolate celestial disc & halo colors/opacities
      discMat.color.lerp(target.discColor, alpha);
      discMat.opacity += (target.discOpacity - discMat.opacity) * alpha;
      haloMat.color.lerp(target.haloColor, alpha);
      coronaMat.color.lerp(target.haloColor, alpha);

      currentHaloOpacity += (target.haloOpacity - currentHaloOpacity) * alpha;
      currentCoronaOpacity += (target.coronaOpacity - currentCoronaOpacity) * alpha;

      const prevDiscY = currentDiscY;
      const prevDiscScale = currentDiscScale;
      currentDiscY += (target.discY - currentDiscY) * alpha;
      currentDiscScale += (target.discScale - currentDiscScale) * alpha;
      if (
        Math.abs(currentDiscY - prevDiscY) > 1e-5 ||
        Math.abs(currentDiscScale - prevDiscScale) > 1e-5
      ) {
        syncCelestialTransform();
      }

      // Smoothly interpolate cool rim light
      rimLight.color.lerp(target.rimColor, alpha);
      rimLight.intensity += (target.rimIntensity - rimLight.intensity) * alpha;

      // Snap cleanly & enter zero-overhead settled state once converged
      if (
        colorsClose(skyUniforms.uZenithColor.value, target.zenith) &&
        colorsClose(skyUniforms.uMidColor.value, target.mid) &&
        colorsClose(skyUniforms.uHorizonColor.value, target.horizon) &&
        colorsClose(discMat.color, target.discColor) &&
        colorsClose(haloMat.color, target.haloColor) &&
        colorsClose(rimLight.color, target.rimColor) &&
        Math.abs(starMat.opacity - target.starOpacity) < 1e-4 &&
        Math.abs(discMat.opacity - target.discOpacity) < 1e-4 &&
        Math.abs(currentHaloOpacity - target.haloOpacity) < 1e-4 &&
        Math.abs(currentCoronaOpacity - target.coronaOpacity) < 1e-4 &&
        Math.abs(currentDiscY - target.discY) < 1e-3 &&
        Math.abs(currentDiscScale - target.discScale) < 1e-4 &&
        Math.abs(rimLight.intensity - target.rimIntensity) < 1e-4
      ) {
        skyUniforms.uZenithColor.value.copy(target.zenith);
        skyUniforms.uMidColor.value.copy(target.mid);
        skyUniforms.uHorizonColor.value.copy(target.horizon);
        starMat.opacity = target.starOpacity;
        starField.visible = starMat.opacity > 0.005;
        discMat.color.copy(target.discColor);
        discMat.opacity = target.discOpacity;
        haloMat.color.copy(target.haloColor);
        coronaMat.color.copy(target.haloColor);
        currentHaloOpacity = target.haloOpacity;
        currentCoronaOpacity = target.coronaOpacity;
        currentDiscY = target.discY;
        currentDiscScale = target.discScale;
        syncCelestialTransform();
        rimLight.color.copy(target.rimColor);
        rimLight.intensity = target.rimIntensity;
        moodSettled = true;
      }
    } else if (isSameTime) {
      return;
    }

    // Gently rotate starfield only while visible (zero work during daytime)
    if (starField.visible) {
      starField.rotation.y = time * 0.008;
      starField.rotation.z = Math.sin(time * 0.04) * 0.012;
      starField.updateMatrix();
    }

    // Smooth atmospheric halo & corona breathing
    if (currentHaloOpacity > 0) {
      haloMat.opacity = currentHaloOpacity * (1 + Math.sin(time * 0.9) * 0.05);
    }
    if (currentCoronaOpacity > 0) {
      coronaMat.opacity = currentCoronaOpacity * (1 + Math.sin(time * 0.6 + 1.1) * 0.06);
    }
  }

  function dispose() {
    if (disposed) return;
    disposed = true;
    if (group.parent) {
      group.parent.remove(group);
    }
    skyGeo.dispose();
    skyMat.dispose();
    starGeo.dispose();
    starMat.dispose();
    if (starTex) starTex.dispose();
    unitCircleGeo.dispose();
    discMat.dispose();
    haloMat.dispose();
    coronaMat.dispose();
    if (haloTex) haloTex.dispose();
  }

  return { group, setMood, update, dispose };
}
