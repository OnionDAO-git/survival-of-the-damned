// Flowing river and coastal water. All detail is procedural; no remote textures.
// Reflection/refraction targets stay in linear HDR until the final surface pass.
export function createRiverWater(THREE, scene, renderer, terrainHeight, sunlight) {
  const level = -0.10;
  const uniforms = {
    uTime: { value: 0 },
    uReflection: { value: null },
    uRefraction: { value: null },
    uSceneDepth: { value: null },
    uReflectionMatrix: { value: new THREE.Matrix4() },
    uResolution: { value: new THREE.Vector2() },
    uSunDirection: { value: new THREE.Vector3() },
    uSunColor: { value: new THREE.Color() },
    uAmbient: { value: new THREE.Color('#668b9a') },
    uNear: { value: 0.5 },
    uFar: { value: 450 },
  };

  // Match the terrain grid, including its shore slopes. Linear filtering avoids
  // quantized depth bands and lets the shader fade waves as they reach dry land.
  const size = 161;
  const bed = new Float32Array(size * size);
  for (let z = 0; z < size; z++) {
    for (let x = 0; x < size; x++) {
      bed[z * size + x] = terrainHeight(x / (size - 1) * 142 - 71, z / (size - 1) * 142 - 71);
    }
  }
  const bedTexture = new THREE.DataTexture(bed, size, size, THREE.RedFormat, THREE.FloatType);
  bedTexture.minFilter = bedTexture.magFilter = THREE.LinearFilter;
  bedTexture.needsUpdate = true;
  uniforms.uBed = { value: bedTexture };

  // Concentrate vertices in the narrow river rather than subdividing the entire sea.
  const radii = [0, 8, 16];
  for (let r = 16.5; r <= 22.5; r += 0.125) radii.push(r);
  for (let r = 24; r <= 220; r += 4) radii.push(r);
  const segments = 512;
  const positions = [], indices = [];
  for (const r of radii) {
    for (let i = 0; i <= segments; i++) {
      const a = i / segments * Math.PI * 2;
      positions.push(Math.cos(a) * r, level, Math.sin(a) * r);
    }
  }
  for (let row = 0; row < radii.length - 1; row++) {
    for (let i = 0; i < segments; i++) {
      const a = row * (segments + 1) + i, b = a + segments + 1;
      indices.push(a, a + 1, b, a + 1, b + 1, b);
    }
  }
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute('position', new THREE.Float32BufferAttribute(positions, 3));
  geometry.setIndex(indices);
  geometry.computeBoundingSphere();
  geometry.boundingSphere.radius += 0.2;

  const waves = /* glsl */`
    uniform float uTime;
    uniform sampler2D uBed;
    float bedHeight(vec2 p) {
      if (max(abs(p.x), abs(p.y)) > 71.0) return -8.0;
      return texture2D(uBed, ((p + 71.0) / 142.0 * 160.0 + 0.5) / 161.0).r;
    }
    float riverMask(vec2 p) {
      return 1.0 - smoothstep(23.0, 29.0, length(p));
    }
    vec2 flowPosition(vec2 p) {
      // Continuous around the whole moat: no polar-UV seam at the west bank.
      float a = uTime * 0.038 * riverMask(p);
      return mat2(cos(a), -sin(a), sin(a), cos(a)) * p
        - vec2(0.19, 0.11) * uTime * (1.0 - riverMask(p));
    }
    float surfaceHeight(vec2 p) {
      vec2 q = flowPosition(p);
      float wave = sin(dot(q, vec2(1.7, 0.8)) - uTime * 1.3) * 0.028
        + sin(dot(q, vec2(-0.7, 2.4)) - uTime * 1.8) * 0.017
        + sin(dot(q, vec2(3.2, 1.9)) - uTime * 2.1) * 0.009;
      return wave * smoothstep(0.0, 0.45, -0.10 - bedHeight(p));
    }
  `;
  const material = new THREE.ShaderMaterial({
    name: 'Flowing river / reflection / absorption',
    uniforms: THREE.UniformsUtils.merge([THREE.UniformsLib.fog, uniforms]),
    fog: true,
    vertexShader: /* glsl */`
      ${waves}
      varying vec3 vWorld;
      #include <fog_pars_vertex>
      void main() {
        vec3 displaced = position;
        displaced.y += surfaceHeight(position.xz);
        vWorld = (modelMatrix * vec4(displaced, 1.0)).xyz;
        vec4 mvPosition = viewMatrix * vec4(vWorld, 1.0);
        gl_Position = projectionMatrix * mvPosition;
        #include <fog_vertex>
      }
    `,
    fragmentShader: /* glsl */`
      ${waves}
      uniform sampler2D uReflection;
      uniform sampler2D uRefraction;
      uniform sampler2D uSceneDepth;
      uniform mat4 uReflectionMatrix;
      uniform vec2 uResolution;
      uniform vec3 uSunDirection;
      uniform vec3 uSunColor;
      uniform vec3 uAmbient;
      uniform float uNear;
      uniform float uFar;
      varying vec3 vWorld;
      #include <common>
      #include <packing>
      #include <fog_pars_fragment>
      float hash(vec2 p) {
        return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
      }
      float noise(vec2 p) {
        vec2 i = floor(p), f = fract(p);
        f = f * f * (3.0 - 2.0 * f);
        return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x),
                   mix(hash(i + vec2(0, 1)), hash(i + vec2(1)), f.x), f.y);
      }
      float detail(vec2 p) {
        vec2 q = flowPosition(p);
        vec2 warp = vec2(noise(q * 0.7), noise(q * 0.7 + 19.0));
        q += warp * 0.48;
        return noise(q * 5.5 + vec2(uTime * 0.12, -uTime * 0.20)) * 0.020
             + noise(q * 13.0 - uTime * 0.27) * 0.009
             + sin(dot(q, vec2(24.0, 9.0)) - uTime * 3.5) * 0.0018;
      }
      void main() {
        vec2 p = vWorld.xz;
        float depth = max(0.0, vWorld.y - bedHeight(p));
        vec2 q = flowPosition(p);
        // Finite differences include both the moving wave slopes and fine ripples.
        const float e = 0.035;
        float detailFade = 1.0 - smoothstep(25.0, 110.0, distance(cameraPosition, vWorld));
        float dx = surfaceHeight(p + vec2(e, 0)) - surfaceHeight(p - vec2(e, 0))
                 + (detail(p + vec2(e, 0)) - detail(p - vec2(e, 0))) * detailFade;
        float dz = surfaceHeight(p + vec2(0, e)) - surfaceHeight(p - vec2(0, e))
                 + (detail(p + vec2(0, e)) - detail(p - vec2(0, e))) * detailFade;
        vec3 normal = normalize(vec3(-dx / (2.0 * e), 1.0, -dz / (2.0 * e)));
        vec3 view = normalize(cameraPosition - vWorld);
        float ndv = max(dot(normal, view), 0.0);
        // Fresnel for the air/water IOR (1.333), not a metallic blue surface.
        float fresnel = 0.0204 + 0.9796 * pow(1.0 - ndv, 5.0);

        vec2 screen = gl_FragCoord.xy / uResolution;
        vec2 distortion = normal.xz * 0.016 * smoothstep(0.0, 1.0, depth);
        vec2 refractedUv = clamp(screen + distortion, vec2(0.002), vec2(0.998));
        float sceneZ = -perspectiveDepthToViewZ(texture2D(uSceneDepth, refractedUv).x, uNear, uFar);
        float waterZ = -perspectiveDepthToViewZ(gl_FragCoord.z, uNear, uFar);
        // Do not pull an above-water bridge or bank into the underwater image.
        if (sceneZ < waterZ) refractedUv = screen;
        vec3 bottom = texture2D(uRefraction, refractedUv).rgb;
        float opticalDepth = min(depth / max(ndv, 0.24), 9.0);
        // The finite terrain tile ends offshore. Extinguish its contribution
        // gradually before that edge instead of showing a square underwater tile.
        opticalDepth += smoothstep(62.0, 76.0, length(p)) * 16.0;
        vec3 transmission = exp(-vec3(0.85, 0.37, 0.25) * opticalDepth);
        vec3 scatter = vec3(0.025, 0.115, 0.105) * uAmbient;
        // Gentle refracted sunlight on shallow ground, attenuated in deep water.
        float caustic = pow(0.5 + 0.5 * sin(q.x * 13.0 + sin(q.y * 9.0 + uTime)), 9.0)
                      * pow(0.5 + 0.5 * sin(q.y * 11.0 - uTime * 1.7), 5.0);
        bottom *= 1.0 + caustic * 0.35 * exp(-depth * 1.6);
        vec3 underwater = bottom * transmission + scatter * (1.0 - transmission);

        vec4 reflected = uReflectionMatrix * vec4(vWorld.x, -0.10, vWorld.z, 1.0);
        vec2 reflectionUv = reflected.xy / reflected.w;
        reflectionUv += normal.xz * 0.022 / max(0.6, reflected.w * 0.025);
        vec3 reflection = texture2D(uReflection, clamp(reflectionUv, vec2(0.002), vec2(0.998))).rgb;
        vec3 color = mix(underwater, reflection, fresnel);

        // A narrow sun lobe breaks into glints as the ripple normals move.
        vec3 halfVector = normalize(uSunDirection + view);
        float nh = max(dot(normal, halfVector), 0.0);
        float roughness = 0.085;
        float a2 = roughness * roughness;
        float denom = nh * nh * (a2 - 1.0) + 1.0;
        float distribution = a2 / (PI * denom * denom);
        color += uSunColor * min(distribution * 0.018, 2.5)
               * max(dot(normal, uSunDirection), 0.0);

        // Foam only survives in the shallow contact band, in broken drifting patches.
        float shore = (1.0 - smoothstep(0.025, 0.24, depth)) * smoothstep(0.0, 0.035, depth);
        float foamNoise = noise(q * 9.0 + noise(q * 2.7) * 2.0);
        float foam = shore * smoothstep(0.53, 0.77, foamNoise);
        color = mix(color, uAmbient * vec3(0.65, 0.71, 0.67), foam * 0.65);
        gl_FragColor = vec4(color, 1.0);
        #include <tonemapping_fragment>
        #include <colorspace_fragment>
        #include <fog_fragment>
      }
    `,
  });
  // UniformsUtils clones textures: keep one owned bathymetry texture.
  material.uniforms.uBed.value.dispose();
  material.uniforms.uBed.value = bedTexture;
  const u = material.uniforms;
  const mesh = new THREE.Mesh(geometry, material);
  mesh.name = 'flowing-river-and-sea';
  scene.add(mesh);

  const options = { type: THREE.HalfFloatType, minFilter: THREE.LinearFilter, magFilter: THREE.LinearFilter };
  const reflectionTarget = new THREE.WebGLRenderTarget(1, 1, options);
  const refractionTarget = new THREE.WebGLRenderTarget(1, 1, options);
  refractionTarget.depthTexture = new THREE.DepthTexture(1, 1, THREE.UnsignedIntType);
  u.uReflection.value = reflectionTarget.texture;
  u.uRefraction.value = refractionTarget.texture;
  u.uSceneDepth.value = refractionTarget.depthTexture;
  const mirrorCamera = new THREE.PerspectiveCamera();
  const plane = new THREE.Plane();
  const clip = new THREE.Vector4(), corner = new THREE.Vector4();
  const eye = new THREE.Vector3(), direction = new THREE.Vector3(), target = new THREE.Vector3();
  const drawingSize = new THREE.Vector2();
  const viewport = new THREE.Vector4(), scissor = new THREE.Vector4();
  const bias = new THREE.Matrix4().set(
    0.5, 0, 0, 0.5,
    0, 0.5, 0, 0.5,
    0, 0, 0.5, 0.5,
    0, 0, 0, 1,
  );
  const waterNormal = new THREE.Vector3(0, 1, 0);

  function update(time) {
    u.uTime.value = time;
    u.uSunDirection.value.copy(sunlight.position).sub(sunlight.target.position).normalize();
    u.uSunColor.value.copy(sunlight.color).multiplyScalar(sunlight.intensity);
  }

  function render(camera) {
    renderer.getDrawingBufferSize(drawingSize);
    u.uResolution.value.copy(drawingSize);
    // Bounded half-resolution passes: the large map never allocates full-DPR mirrors.
    const scale = Math.min(0.5, 1024 / Math.max(drawingSize.x, drawingSize.y));
    const width = Math.max(1, Math.round(drawingSize.x * scale));
    const height = Math.max(1, Math.round(drawingSize.y * scale));
    if (reflectionTarget.width !== width || reflectionTarget.height !== height) {
      reflectionTarget.setSize(width, height);
      refractionTarget.setSize(width, height);
    }
    camera.updateMatrixWorld();
    u.uNear.value = camera.near;
    u.uFar.value = camera.far;
    eye.setFromMatrixPosition(camera.matrixWorld);
    mirrorCamera.copy(camera);
    mirrorCamera.position.set(eye.x, 2 * level - eye.y, eye.z);
    camera.getWorldDirection(direction);
    direction.y *= -1;
    target.copy(mirrorCamera.position).add(direction);
    mirrorCamera.up.copy(camera.up).transformDirection(camera.matrixWorld);
    mirrorCamera.up.y *= -1;
    mirrorCamera.lookAt(target);
    mirrorCamera.updateMatrixWorld();
    // Retain camera view offsets used by the overview's side panel.
    mirrorCamera.projectionMatrix.copy(camera.projectionMatrix);
    u.uReflectionMatrix.value.copy(bias)
      .multiply(mirrorCamera.projectionMatrix)
      .multiply(mirrorCamera.matrixWorldInverse);
    // Oblique near-plane clipping excludes underwater terrain from the mirror.
    plane.set(waterNormal, -level).applyMatrix4(mirrorCamera.matrixWorldInverse);
    clip.set(plane.normal.x, plane.normal.y, plane.normal.z, plane.constant);
    const m = mirrorCamera.projectionMatrix.elements;
    corner.set((Math.sign(clip.x) + m[8]) / m[0], (Math.sign(clip.y) + m[9]) / m[5], -1, (1 + m[10]) / m[14]);
    clip.multiplyScalar(2 / clip.dot(corner));
    m[2] = clip.x;
    m[6] = clip.y;
    m[10] = clip.z + 1 - 0.003;
    m[14] = clip.w;
    mirrorCamera.projectionMatrixInverse.copy(mirrorCamera.projectionMatrix).invert();

    const previousTarget = renderer.getRenderTarget();
    const previousToneMapping = renderer.toneMapping;
    const previousShadowUpdate = renderer.shadowMap.autoUpdate;
    const previousXr = renderer.xr.enabled;
    const previousScissorTest = renderer.getScissorTest();
    renderer.getViewport(viewport);
    renderer.getScissor(scissor);
    mesh.visible = false;
    renderer.xr.enabled = false;
    renderer.shadowMap.autoUpdate = false;
    renderer.toneMapping = THREE.NoToneMapping;
    renderer.setScissorTest(false);
    try {
      renderer.setRenderTarget(refractionTarget);
      renderer.clear();
      renderer.render(scene, camera);
      renderer.setRenderTarget(reflectionTarget);
      renderer.clear();
      renderer.render(scene, mirrorCamera);
    } finally {
      mesh.visible = true;
      renderer.setRenderTarget(previousTarget);
      renderer.setViewport(viewport);
      renderer.setScissor(scissor);
      renderer.setScissorTest(previousScissorTest);
      renderer.toneMapping = previousToneMapping;
      renderer.shadowMap.autoUpdate = previousShadowUpdate;
      renderer.xr.enabled = previousXr;
    }
  }

  function smooth(a, b, v) {
    const f = Math.max(0, Math.min(1, (v - a) / (b - a)));
    return f * f * (3 - 2 * f);
  }

  function sampleHeight(x, z, time) {
    const river = 1 - smooth(23, 29, Math.hypot(x, z));
    const a = time * 0.038 * river;
    const qx = Math.cos(a) * x + Math.sin(a) * z - 0.19 * time * (1 - river);
    const qz = -Math.sin(a) * x + Math.cos(a) * z - 0.11 * time * (1 - river);
    const wave = Math.sin(qx * 1.7 + qz * 0.8 - time * 1.3) * 0.028
      + Math.sin(qx * -0.7 + qz * 2.4 - time * 1.8) * 0.017
      + Math.sin(qx * 3.2 + qz * 1.9 - time * 2.1) * 0.009;
    return level + wave * smooth(0, 0.45, level - terrainHeight(x, z));
  }

  function setMood(mood) {
    u.uAmbient.value.set(mood === 'night' ? '#496889' : mood === 'day' ? '#c5d8cc' : '#819ba6');
  }

  function dispose() {
    scene.remove(mesh);
    geometry.dispose();
    material.dispose();
    bedTexture.dispose();
    reflectionTarget.dispose();
    refractionTarget.dispose();
  }

  setMood('dusk');
  update(0);
  return { mesh, update, render, sampleHeight, setMood, dispose };
}
