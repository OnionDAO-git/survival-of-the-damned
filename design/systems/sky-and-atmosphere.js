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

export function buildAtmosphere(THREE, scene) {
  const group = new THREE.Group();
  group.name = 'sky-and-atmosphere';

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

  const skyDome = new THREE.Mesh(new THREE.SphereGeometry(235, 32, 18), skyMat);
  skyDome.name = 'atmosphere-sky-dome';
  skyDome.renderOrder = -3;
  group.add(skyDome);

  // ---------------------------------------------------------
  // 2. Crisp Starfield Dome (400 stars)
  // ---------------------------------------------------------
  const STAR_COUNT = 400;
  const rand = createSeededRandom(90421);
  const starPositions = new Float32Array(STAR_COUNT * 3);
  const starColors = new Float32Array(STAR_COUNT * 3);

  const starPalette = [
    new THREE.Color('#ffffff'),
    new THREE.Color('#dbeafe'),
    new THREE.Color('#bfdbfe'),
    new THREE.Color('#fef3c7'),
    new THREE.Color('#e0f2fe'),
  ];

  for (let i = 0; i < STAR_COUNT; i++) {
    // Upper hemisphere distribution, kept cleanly above horizon
    const u = rand();
    const v = rand();
    const theta = u * Math.PI * 2;
    const minCos = 0.09; // ~5 degrees above horizon
    const cosPhi = minCos + v * (1 - minCos);
    const sinPhi = Math.sqrt(Math.max(0, 1 - cosPhi * cosPhi));
    const radius = 206 + rand() * 18;

    starPositions[i * 3] = Math.cos(theta) * sinPhi * radius;
    starPositions[i * 3 + 1] = cosPhi * radius;
    starPositions[i * 3 + 2] = Math.sin(theta) * sinPhi * radius;

    const baseCol = starPalette[Math.floor(rand() * starPalette.length)];
    const brightness = 0.65 + rand() * 0.35;
    starColors[i * 3] = baseCol.r * brightness;
    starColors[i * 3 + 1] = baseCol.g * brightness;
    starColors[i * 3 + 2] = baseCol.b * brightness;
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
  group.add(starField);

  // ---------------------------------------------------------
  // 3. Subtle Moon / Sun Celestial Disc
  // ---------------------------------------------------------
  const celestialGroup = new THREE.Group();
  celestialGroup.name = 'atmosphere-celestial-disc';
  const celestialAzimuthX = -68;
  const celestialAzimuthZ = -172;
  celestialGroup.position.set(celestialAzimuthX, initial.discY, celestialAzimuthZ);
  celestialGroup.lookAt(0, 0, 0);

  const discMat = new THREE.MeshBasicMaterial({
    color: new THREE.Color(initial.discColor),
    transparent: true,
    opacity: initial.discOpacity,
    fog: false,
    depthWrite: false,
  });
  const discMesh = new THREE.Mesh(new THREE.CircleGeometry(6.8, 32), discMat);
  discMesh.renderOrder = -1;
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
  const haloMesh = new THREE.Mesh(new THREE.CircleGeometry(19, 32), haloMat);
  haloMesh.position.z = -0.15;
  haloMesh.renderOrder = -1;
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
  const coronaMesh = new THREE.Mesh(new THREE.CircleGeometry(34, 32), coronaMat);
  coronaMesh.position.z = -0.3;
  coronaMesh.renderOrder = -1;
  celestialGroup.add(coronaMesh);

  group.add(celestialGroup);

  // ---------------------------------------------------------
  // 4. Shared Cool Rim-Light (opposite main key light at 45, 75, 40)
  // ---------------------------------------------------------
  const rimLight = new THREE.DirectionalLight(initial.rimColor, initial.rimIntensity);
  rimLight.name = 'atmosphere-rim-light';
  rimLight.position.set(-52, 42, -46);
  rimLight.castShadow = false;
  rimLight.target.position.set(0, 0, 0);
  group.add(rimLight);
  group.add(rimLight.target);

  if (scene) {
    scene.add(group);
  }

  // ---------------------------------------------------------
  // 5. Smooth Mood Transition State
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

  let currentHaloOpacity = initial.haloOpacity;
  let currentCoronaOpacity = initial.coronaOpacity;
  let currentDiscY = initial.discY;
  let currentDiscScale = initial.discScale;
  let lastT = null;

  function setMood(moodKey) {
    const preset = MOOD_PRESETS[moodKey] || MOOD_PRESETS.dusk;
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
  }

  function update(t) {
    const time = typeof t === 'number' && Number.isFinite(t) ? t : 0;
    const rawDt = lastT === null ? 1 / 60 : time - lastT;
    lastT = time;
    const dt = rawDt > 0 ? Math.min(rawDt, 0.1) : 1 / 60;
    const alpha = 1 - Math.exp(-dt * 4.5);

    // Smoothly interpolate sky dome gradient
    skyUniforms.uZenithColor.value.lerp(target.zenith, alpha);
    skyUniforms.uMidColor.value.lerp(target.mid, alpha);
    skyUniforms.uHorizonColor.value.lerp(target.horizon, alpha);

    // Smoothly interpolate starfield visibility & gently rotate
    starMat.opacity += (target.starOpacity - starMat.opacity) * alpha;
    starField.visible = starMat.opacity > 0.005;
    starField.rotation.y = time * 0.008;
    starField.rotation.z = Math.sin(time * 0.04) * 0.012;

    // Smoothly interpolate celestial disc & halo
    discMat.color.lerp(target.discColor, alpha);
    discMat.opacity += (target.discOpacity - discMat.opacity) * alpha;
    haloMat.color.lerp(target.haloColor, alpha);
    coronaMat.color.lerp(target.haloColor, alpha);

    currentHaloOpacity += (target.haloOpacity - currentHaloOpacity) * alpha;
    currentCoronaOpacity += (target.coronaOpacity - currentCoronaOpacity) * alpha;
    const pulse = 1 + Math.sin(time * 0.9) * 0.05;
    haloMat.opacity = currentHaloOpacity * pulse;
    coronaMat.opacity = currentCoronaOpacity * (1 + Math.sin(time * 0.6 + 1.1) * 0.06);

    currentDiscY += (target.discY - currentDiscY) * alpha;
    currentDiscScale += (target.discScale - currentDiscScale) * alpha;
    celestialGroup.position.set(celestialAzimuthX, currentDiscY, celestialAzimuthZ);
    celestialGroup.scale.setScalar(currentDiscScale);
    celestialGroup.lookAt(0, 0, 0);

    // Smoothly interpolate cool rim light
    rimLight.color.lerp(target.rimColor, alpha);
    rimLight.intensity += (target.rimIntensity - rimLight.intensity) * alpha;
  }

  return { group, setMood, update };
}
