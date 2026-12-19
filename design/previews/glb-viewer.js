/*
 * Survival of the Damned — local GLB preview helper
 *
 * Framework-free browser script. It intentionally has no CDN fallback and never
 * imports remote code. Expected local layout (relative to design/previews/):
 *
 *   vendor/three/build/three.module.js
 *   vendor/three/examples/jsm/loaders/GLTFLoader.js
 *   vendor/three/examples/jsm/loaders/DRACOLoader.js
 *   vendor/three/examples/jsm/controls/OrbitControls.js   (optional)
 *   vendor/three/examples/jsm/libs/draco/gltf/            (Draco decoder files)
 *
 * Example import map for the preview page:
 *
 *   <script type="importmap">
 *     {
 *       "imports": {
 *         "three": "./vendor/three/build/three.module.js",
 *         "three/addons/": "./vendor/three/examples/jsm/"
 *       }
 *     }
 *   </script>
 *   <script src="./glb-viewer.js" defer></script>
 *
 * Dynamic import() is used so this remains a plain deferrable script and so a
 * missing/incomplete vendor installation becomes a clean result object instead
 * of preventing the rest of the preview page from running. Modern browsers
 * resolve dynamic bare specifiers through the page import map even when the
 * importing script is classic rather than type="module".
 *
 * Public API exposed as window.SOTDGLBViewer:
 *
 *   renderThumbnail(assetUrl, options) -> Promise<Result>
 *       Also accepts the single-object form renderThumbnail({ url, ...options }).
 *       Renders one transparent PNG/WebP/JPEG data URL on the shared thumbnail
 *       renderer. Result is always resolved (rather than rejected) and is either:
 *         { ok: true, useFallback: false, dataUrl, width, height, ... }
 *       or:
 *         { ok: false, useFallback: true, reason, message, error, dataUrl: null }
 *       Callers can therefore keep existing SVG/vector art whenever ok is false.
 *
 *   createThumbnailQueue(defaultOptions) -> queue
 *       queue.enqueue(assetUrl, options) / queue.add(...) schedules a sequential
 *       thumbnail job and returns the same Result promise shape. Additional
 *       methods: idle(), cancelAll(), dispose(); property: pendingCount.
 *       Cancellation is best-effort for jobs that have not started; it does not
 *       destroy the shared renderer.
 *
 *   createOrbitViewer(container, assetUrl, options) -> promise/controller
 *       Creates one dedicated canvas/renderer for an interactive detail drawer.
 *       The returned object is a promise augmented with the synchronous control
 *       surface: dispose(), resize(), setAccentColor(color), canvas, controls,
 *       ok, status, and ready. Awaiting it yields an equivalent settled facade;
 *       ready itself resolves to the clean Result shape. Always call dispose()
 *       when the drawer closes so its WebGL context can be released.
 *       OrbitControls is used when the optional local module exists; otherwise
 *       equivalent drag/wheel controls are used. When the host already contains
 *       fallback art, successful loading hides (but does not delete) those
 *       sibling elements and dispose() restores them; pass preserveFallback: true
 *       or hideFallbackOnSuccess: false to manage that behavior externally.
 *
 * Useful options (all optional): width, height, pixelRatio, mimeType/format,
 * quality, accentColor/accent, rimColor, fillColor, view, cameraDirection,
 * fitPadding, exposure, timeoutMs, decoderPath, autoRotate, enablePan, damping,
 * recolor, and pose.
 * decoderPath defaults to the same-origin relative directory documented above:
 * vendor/three/examples/jsm/libs/draco/gltf/
 * Override it only with another local same-origin path; cross-origin asset,
 * dependency, and decoder URLs are deliberately blocked.
 */
(function exposeSOTDGLBViewer(global) {
  'use strict';

  var DEFAULT_DECODER_PATH = 'vendor/three/examples/jsm/libs/draco/gltf/';
  var DEFAULT_ACCENT = '#8fb3ff';
  var THUMBNAIL_CACHE_LIMIT = 64;
  var THREE_SPECIFIER = 'three';
  var GLTF_LOADER_SPECIFIER = 'three/addons/loaders/GLTFLoader.js';
  var DRACO_LOADER_SPECIFIER = 'three/addons/loaders/DRACOLoader.js';
  var ORBIT_CONTROLS_SPECIFIER = 'three/addons/controls/OrbitControls.js';

  var coreModulesPromise = null;
  var orbitControlsPromise = null;
  var webglSupportCache = null;
  var sharedRendererState = null;
  var sharedRenderChain = Promise.resolve();
  var dracoLoaders = new Map();
  var thumbnailCache = new Map();
  var thumbnailInflight = new Map();

  /* ------------------------------------------------------------------------ */
  /* Small defensive utilities                                                */
  /* ------------------------------------------------------------------------ */

  function isObject(value) {
    return value !== null && typeof value === 'object';
  }

  function optionsObject(value) {
    return isObject(value) ? value : {};
  }

  function finiteOr(value, fallback) {
    var number = Number(value);
    return Number.isFinite(number) ? number : fallback;
  }

  function clamp(value, minimum, maximum) {
    return Math.min(maximum, Math.max(minimum, value));
  }

  function positiveOrNull(value) {
    var number = Number(value);
    return Number.isFinite(number) && number > 0 ? number : null;
  }

  function dimensionOr(value, fallback) {
    return Math.round(clamp(finiteOr(value, fallback), 16, 2048));
  }

  function firstDefined() {
    for (var index = 0; index < arguments.length; index += 1) {
      if (arguments[index] !== undefined && arguments[index] !== null) return arguments[index];
    }
    return undefined;
  }

  function nowMs() {
    if (global.performance && typeof global.performance.now === 'function') {
      return global.performance.now();
    }
    return Date.now();
  }

  function requestFrame(callback) {
    if (typeof global.requestAnimationFrame === 'function') return global.requestAnimationFrame(callback);
    return global.setTimeout(function timeoutFrame() { callback(nowMs()); }, 16);
  }

  function cancelFrame(handle) {
    if (handle === null || handle === undefined) return;
    if (typeof global.cancelAnimationFrame === 'function') global.cancelAnimationFrame(handle);
    else global.clearTimeout(handle);
  }

  function createError(reason, message, cause) {
    var error = new Error(message);
    error.reason = reason;
    if (cause !== undefined) error.cause = cause;
    return error;
  }

  function errorMessage(error, fallback) {
    if (error && typeof error.message === 'string' && error.message) return error.message;
    return fallback || 'Unknown error.';
  }

  function failure(reason, message, cause, extra) {
    var error = createError(reason, message, cause);
    var result = {
      ok: false,
      useFallback: true,
      reason: reason,
      message: message,
      error: error,
      dataUrl: null
    };
    if (isObject(extra)) {
      Object.keys(extra).forEach(function copyExtra(key) {
        if (key !== 'ok' && key !== 'reason' && key !== 'message' && key !== 'error') result[key] = extra[key];
      });
    }
    return result;
  }

  function success(extra) {
    var result = {
      ok: true,
      useFallback: false,
      reason: null,
      message: null,
      error: null
    };
    if (isObject(extra)) {
      Object.keys(extra).forEach(function copyExtra(key) {
        result[key] = extra[key];
      });
    }
    return result;
  }

  function invokeCallback(callback, first, second) {
    if (typeof callback !== 'function') return;
    try {
      callback(first, second);
    } catch (callbackError) {
      if (global.console && typeof global.console.warn === 'function') {
        global.console.warn('SOTDGLBViewer callback failed:', callbackError);
      }
    }
  }

  function normalizeUrlInput(value) {
    if (value === undefined || value === null) return '';
    return String(value).trim();
  }

  function documentBaseUrl() {
    try {
      if (global.document && global.document.baseURI) return global.document.baseURI;
      if (global.location && global.location.href) return global.location.href;
    } catch (ignored) {
      // Fall through to null.
    }
    return null;
  }

  function isLocalUrl(value) {
    var input = normalizeUrlInput(value);
    if (!input) return false;
    if (/^data:/i.test(input) || /^blob:/i.test(input)) return true;

    var base = documentBaseUrl();
    if (!base) return false;

    try {
      var resolved = new URL(input, base);
      var baseUrl = new URL(base);
      if (resolved.protocol === 'data:' || resolved.protocol === 'blob:') return true;
      if (resolved.protocol === 'file:') return true;
      if ((resolved.protocol === 'http:' || resolved.protocol === 'https:') &&
          (baseUrl.protocol === 'http:' || baseUrl.protocol === 'https:')) {
        return resolved.origin === baseUrl.origin;
      }
      return false;
    } catch (ignored) {
      return false;
    }
  }

  function normalizeDecoderPath(value) {
    var input = normalizeUrlInput(value) || DEFAULT_DECODER_PATH;
    return input.charAt(input.length - 1) === '/' ? input : input + '/';
  }

  function normalizeMimeType(value) {
    var input = normalizeUrlInput(value).toLowerCase();
    if (input === 'png' || input === 'image/png') return 'image/png';
    if (input === 'webp' || input === 'image/webp') return 'image/webp';
    if (input === 'jpg' || input === 'jpeg' || input === 'image/jpeg') return 'image/jpeg';
    return 'image/png';
  }

  function parseAspectRatio(value, fallback) {
    if (typeof value === 'string' && value.indexOf('/') > 0) {
      var parts = value.split('/');
      var width = positiveOrNull(parts[0]);
      var height = positiveOrNull(parts[1]);
      if (width && height) return width / height;
    }
    return positiveOrNull(value) || fallback;
  }

  /* ------------------------------------------------------------------------ */
  /* Local module loading                                                     */
  /* ------------------------------------------------------------------------ */

  function importCoreModules() {
    if (!coreModulesPromise) {
      coreModulesPromise = Promise.all([
        import(THREE_SPECIFIER),
        import(GLTF_LOADER_SPECIFIER),
        import(DRACO_LOADER_SPECIFIER)
      ]).then(function validateModules(imported) {
        var THREE = imported[0];
        var GLTFLoader = imported[1] && imported[1].GLTFLoader;
        var DRACOLoader = imported[2] && imported[2].DRACOLoader;
        if (!THREE || !GLTFLoader || !DRACOLoader) {
          throw createError(
            'three-modules-invalid',
            'The local three.js vendor modules loaded but did not expose THREE, GLTFLoader, and DRACOLoader.'
          );
        }
        return {
          THREE: THREE,
          GLTFLoader: GLTFLoader,
          DRACOLoader: DRACOLoader
        };
      }).catch(function resetCoreImport(error) {
        coreModulesPromise = null;
        throw error;
      });
    }
    return coreModulesPromise;
  }

  function importOrbitControls() {
    if (!orbitControlsPromise) {
      orbitControlsPromise = import(ORBIT_CONTROLS_SPECIFIER).then(function readOrbit(module) {
        return module && module.OrbitControls ? module.OrbitControls : null;
      }).catch(function optionalOrbitUnavailable() {
        // OrbitControls is deliberately optional. Reset so a later attempt can
        // retry if the vendor tree is completed while the page is open.
        orbitControlsPromise = null;
        return null;
      });
    }
    return orbitControlsPromise;
  }

  /* ------------------------------------------------------------------------ */
  /* WebGL capability and renderer management                                 */
  /* ------------------------------------------------------------------------ */

  function getWebGLSupport() {
    if (webglSupportCache) return webglSupportCache;

    if (!global.document || typeof global.document.createElement !== 'function') {
      webglSupportCache = {
        ok: false,
        reason: 'dom-unavailable',
        message: 'A DOM is not available in this execution context.'
      };
      return webglSupportCache;
    }

    var gl = null;
    var webgl2 = false;
    try {
      var canvas = global.document.createElement('canvas');
      var attributes = {
        alpha: true,
        antialias: true,
        depth: true,
        stencil: false,
        preserveDrawingBuffer: true,
        failIfMajorPerformanceCaveat: false
      };
      if (typeof canvas.getContext === 'function') {
        gl = canvas.getContext('webgl2', attributes);
        webgl2 = Boolean(gl);
        if (!gl) gl = canvas.getContext('webgl', attributes);
        if (!gl) gl = canvas.getContext('experimental-webgl', attributes);
      }
    } catch (error) {
      webglSupportCache = {
        ok: false,
        reason: 'webgl-unavailable',
        message: errorMessage(error, 'WebGL context creation failed.'),
        error: error
      };
      return webglSupportCache;
    }

    if (!gl) {
      webglSupportCache = {
        ok: false,
        reason: 'webgl-unavailable',
        message: 'WebGL is unavailable or disabled in this browser.'
      };
      return webglSupportCache;
    }

    try {
      var loseContext = gl.getExtension && gl.getExtension('WEBGL_lose_context');
      if (loseContext && typeof loseContext.loseContext === 'function') loseContext.loseContext();
    } catch (ignored) {
      // The probe context is transient even if it cannot be explicitly lost.
    }

    webglSupportCache = {
      ok: true,
      webgl2: webgl2,
      reason: null,
      message: null
    };
    return webglSupportCache;
  }

  function configureRenderer(THREE, renderer, options) {
    if (!renderer) return;
    var settings = optionsObject(options);

    if (THREE.SRGBColorSpace !== undefined && 'outputColorSpace' in renderer) {
      renderer.outputColorSpace = THREE.SRGBColorSpace;
    } else if (THREE.sRGBEncoding !== undefined && 'outputEncoding' in renderer) {
      renderer.outputEncoding = THREE.sRGBEncoding;
    }

    if (THREE.ACESFilmicToneMapping !== undefined) {
      renderer.toneMapping = THREE.ACESFilmicToneMapping;
    }
    renderer.toneMappingExposure = clamp(finiteOr(settings.exposure, 1), 0.1, 4);

    if ('useLegacyLights' in renderer) renderer.useLegacyLights = false;
    else if ('physicallyCorrectLights' in renderer) renderer.physicallyCorrectLights = true;

    renderer.autoClear = true;
    if (typeof renderer.setClearColor === 'function') renderer.setClearColor(0x000000, 0);
  }

  function destroyRenderer(renderer) {
    if (!renderer) return;
    try {
      if (typeof renderer.dispose === 'function') renderer.dispose();
    } catch (ignored) {
      // Disposal must remain best-effort.
    }
    try {
      if (typeof renderer.forceContextLoss === 'function') renderer.forceContextLoss();
    } catch (ignored) {
      // Some three.js versions do not expose forceContextLoss.
    }
  }

  function createSharedRendererState(THREE) {
    var canvas = global.document.createElement('canvas');
    var renderer = new THREE.WebGLRenderer({
      canvas: canvas,
      alpha: true,
      antialias: true,
      depth: true,
      stencil: false,
      preserveDrawingBuffer: true,
      powerPreference: 'high-performance'
    });
    configureRenderer(THREE, renderer, {});

    var state = {
      renderer: renderer,
      canvas: canvas,
      lost: false
    };
    canvas.addEventListener('webglcontextlost', function sharedContextLost(event) {
      if (event && typeof event.preventDefault === 'function') event.preventDefault();
      state.lost = true;
    }, false);
    canvas.addEventListener('webglcontextrestored', function sharedContextRestored() {
      state.lost = false;
      configureRenderer(THREE, renderer, {});
    }, false);
    return state;
  }

  function getSharedRendererState(THREE) {
    if (sharedRendererState && sharedRendererState.lost) {
      destroyRenderer(sharedRendererState.renderer);
      sharedRendererState = null;
    }

    if (!sharedRendererState) {
      try {
        sharedRendererState = createSharedRendererState(THREE);
      } catch (error) {
        throw createError(
          'webgl-renderer-unavailable',
          'The shared WebGL thumbnail renderer could not be created.',
          error
        );
      }
    }
    return sharedRendererState;
  }

  function enqueueSharedRender(task) {
    var resultPromise = sharedRenderChain.then(task, task);
    sharedRenderChain = resultPromise.then(function chainOk() {}, function chainFailed() {});
    return resultPromise;
  }

  /* ------------------------------------------------------------------------ */
  /* Scene, lights, colors, and robust bounding-box framing                   */
  /* ------------------------------------------------------------------------ */

  function makeColor(THREE, value, fallback) {
    try {
      if (value === undefined || value === null || value === '') return new THREE.Color(fallback);
      return new THREE.Color(value);
    } catch (ignored) {
      return new THREE.Color(fallback);
    }
  }

  function mixedColor(THREE, base, target, amount) {
    return base.clone().lerp(makeColor(THREE, target, '#000000'), clamp(finiteOr(amount, 0), 0, 1));
  }

  function applyAssetRecolor(THREE, object, recolor) {
    if (!object || !isObject(recolor)) return 0;
    var skin = makeColor(THREE, recolor.skin, '#b98762');
    var hair = makeColor(THREE, recolor.hair, '#1f2937');
    var primary = makeColor(THREE, recolor.primary, '#334155');
    var secondary = makeColor(THREE, recolor.secondary, '#1e293b');
    var accent = makeColor(THREE, recolor.accent, DEFAULT_ACCENT);
    var exact = {
      skin: skin,
      hair: hair,
      brow: hair,
      shirt: primary,
      pants: secondary,
      cloth: primary,
      clothAlt: secondary,
      clothTrim: accent,
      accent: accent,
      fur: mixedColor(THREE, secondary, '#ffffff', 0.34),
      leather: mixedColor(THREE, secondary, '#000000', 0.12),
      leatherDark: mixedColor(THREE, secondary, '#000000', 0.34),
      shoe: mixedColor(THREE, secondary, '#000000', 0.42),
      shoeTrim: accent,
      shoeSole: mixedColor(THREE, secondary, '#000000', 0.55),
      dark: mixedColor(THREE, secondary, '#000000', 0.5)
    };
    var changed = 0;
    object.traverse(function recolorNode(node) {
      if (!node || !node.material) return;
      var materials = Array.isArray(node.material) ? node.material : [node.material];
      materials.forEach(function recolorMaterial(material) {
        if (!material || !material.color || !material.name) return;
        var nextColor = exact[material.name];
        if (!nextColor && /cloth|fabric|robe|coat|jacket/i.test(material.name)) nextColor = primary;
        if (!nextColor) return;
        material.color.copy(nextColor);
        material.needsUpdate = true;
        changed += 1;
      });
    });
    return changed;
  }

  function rotateBoneByName(object, name, x, y, z) {
    var bone = object && typeof object.getObjectByName === 'function' ? object.getObjectByName(name) : null;
    if (!bone && object && typeof object.getObjectByName === 'function') bone = object.getObjectByName(String(name).replace(/:/g, ''));
    if (!bone || !bone.rotation) return false;
    bone.rotation.x += finiteOr(x, 0);
    bone.rotation.y += finiteOr(y, 0);
    bone.rotation.z += finiteOr(z, 0);
    return true;
  }

  function applyRelaxedPose(object, poseInput) {
    if (!object || poseInput === false) return 0;
    var pose = isObject(poseInput) ? poseInput : {};
    var intensity = clamp(finiteOr(pose.intensity, 1), 0, 1.5);
    if (intensity <= 0) return 0;
    var moved = 0;
    function rotate(name, x, y, z) {
      if (rotateBoneByName(object, name, x * intensity, y * intensity, z * intensity)) moved += 1;
    }

    rotate('mixamorig:LeftShoulder', 0, 0, -0.08);
    rotate('mixamorig:RightShoulder', 0, 0, 0.08);
    rotate('mixamorig:LeftArm', finiteOr(pose.leftArmX, 0), finiteOr(pose.leftArmY, 0), finiteOr(pose.leftArmZ, -1.02));
    rotate('mixamorig:RightArm', finiteOr(pose.rightArmX, 0), finiteOr(pose.rightArmY, 0), finiteOr(pose.rightArmZ, 1.02));
    rotate('mixamorig:LeftForeArm', 0, 0, finiteOr(pose.leftForeArmZ, -0.14));
    rotate('mixamorig:RightForeArm', 0, 0, finiteOr(pose.rightForeArmZ, 0.14));
    rotate('mixamorig:LeftHand', 0, 0, finiteOr(pose.leftHandZ, -0.05));
    rotate('mixamorig:RightHand', 0, 0, finiteOr(pose.rightHandZ, 0.05));
    rotate('mixamorig:LeftUpLeg', 0, 0, finiteOr(pose.leftLegZ, 0.035));
    rotate('mixamorig:RightUpLeg', 0, 0, finiteOr(pose.rightLegZ, -0.035));
    rotate('mixamorig:Head', finiteOr(pose.headX, 0.025), finiteOr(pose.headY, -0.045), finiteOr(pose.headZ, 0));
    if (typeof object.updateMatrixWorld === 'function') object.updateMatrixWorld(true);
    return moved;
  }

  function recolorCacheKey(recolor) {
    if (!isObject(recolor)) return null;
    return [
      recolor.skin || '',
      recolor.hair || '',
      recolor.primary || '',
      recolor.secondary || '',
      recolor.accent || ''
    ];
  }

  function vectorFromArrayOrObject(THREE, value) {
    if (!value) return null;
    var x;
    var y;
    var z;
    if (Array.isArray(value)) {
      x = value[0];
      y = value[1];
      z = value[2];
    } else if (isObject(value)) {
      x = value.x;
      y = value.y;
      z = value.z;
    } else {
      return null;
    }
    if (!Number.isFinite(Number(x)) || !Number.isFinite(Number(y)) || !Number.isFinite(Number(z))) return null;
    return new THREE.Vector3(Number(x), Number(y), Number(z));
  }

  function resolveViewDirection(THREE, options) {
    var settings = optionsObject(options);
    var named = {
      'three-quarter': [1, 0.62, 1.25],
      front: [0, 0.28, 1],
      back: [0, 0.28, -1],
      left: [-1, 0.28, 0],
      right: [1, 0.28, 0],
      side: [1, 0.28, 0],
      top: [0.001, 1, 0.001],
      bottom: [0.001, -1, 0.001]
    };

    var vector = vectorFromArrayOrObject(THREE, settings.cameraDirection);
    var name = null;
    if (!vector && typeof settings.cameraDirection === 'string') name = settings.cameraDirection;
    if (!vector && !name && typeof settings.view === 'string') name = settings.view;
    if (!vector && name && named[name]) vector = vectorFromArrayOrObject(THREE, named[name]);
    if (!vector) vector = vectorFromArrayOrObject(THREE, named['three-quarter']);
    if (!vector || vector.lengthSq() < 1e-10) vector = new THREE.Vector3(1, 0.62, 1.25);
    return vector.normalize();
  }

  function createLightingRig(THREE, scene, options) {
    var settings = optionsObject(options);
    var accentInput = firstDefined(settings.accentColor, settings.accent, DEFAULT_ACCENT);
    var accentLighting = settings.accentLighting !== false;
    var explicitRim = settings.rimColor !== undefined && settings.rimColor !== null;
    var explicitFill = settings.fillColor !== undefined && settings.fillColor !== null;

    var hemisphere = new THREE.HemisphereLight(
      makeColor(THREE, firstDefined(settings.hemisphereSkyColor, '#f7f9ff'), '#f7f9ff'),
      makeColor(THREE, firstDefined(settings.hemisphereGroundColor, '#18202f'), '#18202f'),
      clamp(finiteOr(settings.hemisphereIntensity, 1.15), 0, 8)
    );
    var key = new THREE.DirectionalLight(
      makeColor(THREE, firstDefined(settings.keyColor, '#ffffff'), '#ffffff'),
      clamp(finiteOr(settings.keyIntensity, 2.25), 0, 12)
    );
    var fill = new THREE.DirectionalLight(
      makeColor(
        THREE,
        explicitFill ? settings.fillColor : (accentLighting ? accentInput : '#d7e5ff'),
        '#d7e5ff'
      ),
      clamp(finiteOr(settings.fillIntensity, 0.65), 0, 12)
    );
    var rim = new THREE.DirectionalLight(
      makeColor(
        THREE,
        explicitRim ? settings.rimColor : (accentLighting ? accentInput : DEFAULT_ACCENT),
        DEFAULT_ACCENT
      ),
      clamp(finiteOr(settings.rimIntensity, 2.4), 0, 12)
    );

    scene.add(hemisphere);
    scene.add(key);
    scene.add(key.target);
    scene.add(fill);
    scene.add(fill.target);
    scene.add(rim);
    scene.add(rim.target);

    function positionDirectional(light, center, direction, distance) {
      light.position.copy(center).addScaledVector(direction, distance);
      light.target.position.copy(center);
      light.target.updateMatrixWorld();
    }

    return {
      hemisphere: hemisphere,
      key: key,
      fill: fill,
      rim: rim,
      update: function updateLightRig(center, radius) {
        var distance = Math.max(radius * 4, 1);
        hemisphere.position.copy(center).add(new THREE.Vector3(0, Math.max(radius * 2, 0.5), 0));
        positionDirectional(key, center, new THREE.Vector3(2.8, 3.8, 4.5).normalize(), distance);
        positionDirectional(fill, center, new THREE.Vector3(-3.5, 1.4, 2.2).normalize(), distance);
        positionDirectional(rim, center, new THREE.Vector3(-2.3, 2.8, -4.6).normalize(), distance);
      },
      setAccent: function setAccent(value) {
        var nextAccent = makeColor(THREE, value, accentInput);
        if (!explicitRim) rim.color.copy(nextAccent);
        if (!explicitFill) fill.color.copy(nextAccent);
      }
    };
  }

  function createRenderScene(THREE, options, aspect) {
    var settings = optionsObject(options);
    var scene = new THREE.Scene();
    scene.background = null;
    var fov = clamp(finiteOr(settings.fov, 36), 15, 70);
    var camera = new THREE.PerspectiveCamera(fov, Math.max(aspect || 1, 0.01), 0.01, 100);
    var lights = createLightingRig(THREE, scene, settings);
    return {
      scene: scene,
      camera: camera,
      lights: lights
    };
  }

  function finiteVector(vector) {
    return vector &&
      Number.isFinite(vector.x) &&
      Number.isFinite(vector.y) &&
      Number.isFinite(vector.z);
  }

  function computeBoundingFrame(THREE, object, minimumRadius) {
    object.updateMatrixWorld(true);

    var box = new THREE.Box3();
    var center = new THREE.Vector3();
    var size = new THREE.Vector3();
    var empty = true;

    try {
      box.setFromObject(object);
      empty = typeof box.isEmpty === 'function' ? box.isEmpty() : false;
      if (!empty) {
        box.getCenter(center);
        box.getSize(size);
      }
    } catch (ignored) {
      empty = true;
    }

    var dimensionsValid = finiteVector(center) && finiteVector(size);
    var maxDimension = dimensionsValid ? Math.max(size.x, size.y, size.z) : 0;
    if (!dimensionsValid || !Number.isFinite(maxDimension) || maxDimension <= 0) {
      center.set(0, 0, 0);
      size.set(1, 1, 1);
      maxDimension = 1;
      empty = true;
    }

    var inferredRadius = Math.max(size.length() * 0.5, maxDimension * 0.5);
    var radius = empty
      ? 0.5
      : Math.max(inferredRadius, finiteOr(minimumRadius, 0.0001));

    return {
      box: box,
      center: center,
      size: size,
      radius: radius,
      empty: empty
    };
  }

  function fitDistanceForCamera(camera, radius, padding) {
    var verticalFov = Math.max(1, finiteOr(camera.fov, 36)) * Math.PI / 180;
    var aspect = Math.max(0.01, finiteOr(camera.aspect, 1));
    var horizontalFov = 2 * Math.atan(Math.tan(verticalFov / 2) * aspect);
    var limitingFov = Math.max(0.01, Math.min(verticalFov, horizontalFov));
    var distance = radius / Math.sin(limitingFov / 2);
    return Math.max(distance * clamp(finiteOr(padding, 1.2), 1, 3), radius * 1.05);
  }

  function updateCameraClipping(camera, frame, distance) {
    var frontDistance = Math.max(distance - frame.radius, frame.radius * 0.01, 0.0001);
    camera.near = Math.max(frontDistance * 0.5, frame.radius / 10000, 0.0001);
    camera.far = Math.max(distance + frame.radius * 4 + 1, camera.near * 100);
    if (typeof camera.updateProjectionMatrix === 'function') camera.updateProjectionMatrix();
  }

  function frameCameraOnObject(THREE, camera, object, options) {
    var settings = optionsObject(options);
    var frame = computeBoundingFrame(THREE, object, settings.minimumRadius);
    var direction = resolveViewDirection(THREE, settings);
    var distance = fitDistanceForCamera(camera, frame.radius, firstDefined(settings.fitPadding, 1.2));

    camera.position.copy(frame.center).addScaledVector(direction, distance);
    camera.lookAt(frame.center);
    updateCameraClipping(camera, frame, distance);

    frame.direction = direction.clone();
    frame.distance = distance;
    return frame;
  }

  function refitCameraAlongCurrentDirection(camera, frame, padding) {
    if (!frame) return;
    var direction = camera.position.clone().sub(frame.center);
    if (direction.lengthSq() < 1e-10) direction.copy(frame.direction || { x: 1, y: 0.62, z: 1.25 });
    direction.normalize();
    var distance = fitDistanceForCamera(camera, frame.radius, padding);
    camera.position.copy(frame.center).addScaledVector(direction, distance);
    camera.lookAt(frame.center);
    updateCameraClipping(camera, frame, distance);
    frame.distance = distance;
  }

  /* ------------------------------------------------------------------------ */
  /* GLB loading, local-only guard, and GPU resource disposal                 */
  /* ------------------------------------------------------------------------ */

  function createLocalOnlyManager(THREE) {
    var manager = new THREE.LoadingManager();
    if (typeof manager.setURLModifier === 'function') {
      manager.setURLModifier(function localOnlyUrlModifier(url) {
        if (!isLocalUrl(url)) {
          throw createError(
            'external-url-blocked',
            'Blocked a cross-origin or non-local URL requested by the GLB: ' + normalizeUrlInput(url)
          );
        }
        return url;
      });
    }
    return manager;
  }

  function getDracoLoader(modules, decoderPath) {
    var cached = dracoLoaders.get(decoderPath);
    if (cached) return cached;

    var manager = createLocalOnlyManager(modules.THREE);
    var loader = new modules.DRACOLoader(manager);
    if (typeof loader.setDecoderPath === 'function') loader.setDecoderPath(decoderPath);
    if (typeof loader.setDecoderConfig === 'function') {
      try {
        loader.setDecoderConfig({ type: 'wasm' });
      } catch (ignored) {
        // Older DRACOLoader versions choose their own decoder type.
      }
    }
    dracoLoaders.set(decoderPath, loader);
    return loader;
  }

  function createGLTFLoader(modules, options) {
    var settings = optionsObject(options);
    var decoderPath = normalizeDecoderPath(settings.decoderPath);
    if (!isLocalUrl(decoderPath)) {
      throw createError(
        'external-url-blocked',
        'The Draco decoder path must be a local same-origin directory: ' + decoderPath
      );
    }

    var manager = createLocalOnlyManager(modules.THREE);
    var loader = new modules.GLTFLoader(manager);
    if (typeof loader.setDRACOLoader === 'function') {
      loader.setDRACOLoader(getDracoLoader(modules, decoderPath));
    }
    return loader;
  }

  function loadGLTF(loader, url) {
    if (typeof loader.loadAsync === 'function') return loader.loadAsync(url);
    return new Promise(function loadWithCallbacks(resolve, reject) {
      loader.load(url, resolve, undefined, reject);
    });
  }

  function loadGLTFWithTimeout(loader, url, timeoutMs) {
    var milliseconds = clamp(finiteOr(timeoutMs, 20000), 1000, 120000);
    var timer = null;
    var timeout = new Promise(function timeoutPromise(resolve, reject) {
      timer = global.setTimeout(function onLoadTimeout() {
        reject(createError(
          'load-timeout',
          'Timed out after ' + milliseconds + ' ms while loading the local GLB.'
        ));
      }, milliseconds);
    });

    var loadPromise;
    try {
      loadPromise = loadGLTF(loader, url);
    } catch (synchronousLoadError) {
      loadPromise = Promise.reject(synchronousLoadError);
    }

    return Promise.race([loadPromise, timeout]).then(
      function loaded(gltf) {
        global.clearTimeout(timer);
        return gltf;
      },
      function loadFailed(error) {
        global.clearTimeout(timer);
        throw error;
      }
    );
  }

  function extractGLTFScene(gltf) {
    if (!gltf) return null;
    if (gltf.scene) return gltf.scene;
    if (Array.isArray(gltf.scenes)) {
      for (var index = 0; index < gltf.scenes.length; index += 1) {
        if (gltf.scenes[index]) return gltf.scenes[index];
      }
    }
    return null;
  }

  function disposeTextureSetInMaterial(material) {
    if (!material) return;
    Object.keys(material).forEach(function inspectMaterialKey(key) {
      var value = material[key];
      if (value && value.isTexture && typeof value.dispose === 'function') {
        try {
          value.dispose();
        } catch (ignored) {
          // Texture disposal is best-effort.
        }
      }
    });
  }

  function disposeObject3D(object) {
    if (!object || typeof object.traverse !== 'function') return;
    object.traverse(function disposeNode(node) {
      if (node && node.geometry && typeof node.geometry.dispose === 'function') {
        try {
          node.geometry.dispose();
        } catch (ignored) {
          // Geometry disposal is best-effort.
        }
      }
      if (node && node.material) {
        var materials = Array.isArray(node.material) ? node.material : [node.material];
        materials.forEach(function disposeMaterial(material) {
          disposeTextureSetInMaterial(material);
          if (material && typeof material.dispose === 'function') {
            try {
              material.dispose();
            } catch (ignored) {
              // Material disposal is best-effort.
            }
          }
        });
      }
    });
  }

  function disposeGLTF(gltf) {
    if (!gltf) return;
    if (Array.isArray(gltf.scenes) && gltf.scenes.length) {
      gltf.scenes.forEach(disposeObject3D);
    } else if (gltf.scene) {
      disposeObject3D(gltf.scene);
    }
  }

  function classifyLoadFailure(error) {
    if (error && error.reason === 'load-timeout') return 'load-timeout';
    if (error && error.reason === 'external-url-blocked') return 'external-url-blocked';
    return 'load-failed';
  }

  /* ------------------------------------------------------------------------ */
  /* Sequential thumbnail rendering                                           */
  /* ------------------------------------------------------------------------ */

  function normalizeThumbnailOptions(input) {
    var raw = optionsObject(input);
    var pixelRatio = clamp(finiteOr(raw.pixelRatio, 1), 0.5, 3);
    return {
      width: dimensionOr(raw.width, 256),
      height: dimensionOr(raw.height, 256),
      pixelRatio: pixelRatio,
      mimeType: normalizeMimeType(firstDefined(raw.mimeType, raw.format, 'image/png')),
      quality: clamp(finiteOr(raw.quality, 0.92), 0, 1),
      accentColor: firstDefined(raw.accentColor, raw.accent, DEFAULT_ACCENT),
      rimColor: raw.rimColor,
      fillColor: raw.fillColor,
      accentLighting: raw.accentLighting !== false,
      hemisphereIntensity: raw.hemisphereIntensity,
      keyIntensity: raw.keyIntensity,
      fillIntensity: raw.fillIntensity,
      rimIntensity: raw.rimIntensity,
      view: raw.view,
      cameraDirection: raw.cameraDirection,
      fitPadding: clamp(finiteOr(raw.fitPadding, 1.22), 0.75, 3),
      exposure: clamp(finiteOr(raw.exposure, 1), 0.1, 4),
      fov: clamp(finiteOr(raw.fov, 36), 15, 70),
      decoderPath: normalizeDecoderPath(raw.decoderPath),
      timeoutMs: clamp(finiteOr(firstDefined(raw.timeoutMs, raw.timeout), 20000), 1000, 120000),
      cache: raw.cache !== false,
      minimumRadius: raw.minimumRadius,
      recolor: isObject(raw.recolor) ? raw.recolor : null,
      pose: raw.pose === false ? false : (isObject(raw.pose) ? raw.pose : {})
    };
  }

  function thumbnailCacheKey(assetUrl, options) {
    return JSON.stringify([
      assetUrl,
      options.width,
      options.height,
      options.pixelRatio,
      options.mimeType,
      options.quality,
      options.accentColor,
      options.rimColor,
      options.fillColor,
      options.accentLighting,
      options.view,
      options.cameraDirection,
      options.fitPadding,
      options.exposure,
      options.fov,
      options.decoderPath,
      recolorCacheKey(options.recolor),
      options.pose === false ? 'unposed' : JSON.stringify(options.pose || {})
    ]);
  }

  function cacheThumbnailResult(key, result) {
    if (!result || !result.ok) return;
    if (thumbnailCache.has(key)) thumbnailCache.delete(key);
    thumbnailCache.set(key, result);
    while (thumbnailCache.size > THUMBNAIL_CACHE_LIMIT) {
      var oldestKey = thumbnailCache.keys().next().value;
      thumbnailCache.delete(oldestKey);
    }
  }

  function cachedThumbnailResult(key) {
    var cached = thumbnailCache.get(key);
    if (!cached) return null;
    return Object.assign({}, cached, { fromCache: true });
  }

  function normalizeThumbnailArguments(assetUrl, inputOptions) {
    if (!isObject(assetUrl)) {
      return {
        assetUrl: assetUrl,
        options: inputOptions
      };
    }

    // Accept the ergonomic single-object form as well as the positional form:
    // renderThumbnail({ url, width, height, accent }). This keeps the helper
    // compatible with both common caller styles without requiring a framework.
    var merged = Object.assign({}, assetUrl, optionsObject(inputOptions));
    var url = firstDefined(merged.url, merged.assetUrl, merged.src, merged.href);
    delete merged.url;
    delete merged.assetUrl;
    delete merged.src;
    delete merged.href;
    return {
      assetUrl: url,
      options: merged
    };
  }

  function prepareThumbnailRequest(assetUrl, inputOptions) {
    var normalizedUrl = normalizeUrlInput(assetUrl);
    if (!normalizedUrl) {
      return {
        errorResult: failure('invalid-asset-url', 'renderThumbnail requires a non-empty local GLB URL.')
      };
    }
    if (!isLocalUrl(normalizedUrl)) {
      return {
        errorResult: failure(
          'external-url-blocked',
          'Only same-origin, file, blob, or data GLB URLs are allowed; external network requests are disabled.'
        )
      };
    }

    var normalized = normalizeThumbnailOptions(inputOptions);
    if (!isLocalUrl(normalized.decoderPath)) {
      return {
        errorResult: failure(
          'external-url-blocked',
          'The Draco decoder path must be a local same-origin directory.'
        )
      };
    }

    return {
      assetUrl: normalizedUrl,
      options: normalized,
      key: thumbnailCacheKey(normalizedUrl, normalized)
    };
  }

  function schedulePreparedThumbnail(prepared, cancellationToken, shareInflight) {
    if (prepared.options.cache) {
      var cached = cachedThumbnailResult(prepared.key);
      if (cached) return Promise.resolve(cached);
    }

    if (shareInflight && thumbnailInflight.has(prepared.key)) {
      return thumbnailInflight.get(prepared.key);
    }

    var promise = enqueueSharedRender(function executeThumbnail() {
      if (cancellationToken && cancellationToken.cancelled) {
        return Promise.resolve(failure(
          'thumbnail-cancelled',
          'The thumbnail job was cancelled before rendering started.',
          null,
          { assetUrl: prepared.assetUrl }
        ));
      }
      return renderThumbnailInternal(prepared.assetUrl, prepared.options);
    }).then(
      function thumbnailSettled(result) {
        if (result && result.ok && prepared.options.cache) cacheThumbnailResult(prepared.key, result);
        if (shareInflight) thumbnailInflight.delete(prepared.key);
        return result;
      },
      function thumbnailUnexpected(error) {
        if (shareInflight) thumbnailInflight.delete(prepared.key);
        return failure(
          'thumbnail-unexpected-error',
          'Unexpected thumbnail pipeline failure: ' + errorMessage(error),
          error,
          { assetUrl: prepared.assetUrl }
        );
      }
    );

    if (shareInflight) thumbnailInflight.set(prepared.key, promise);
    return promise;
  }

  async function renderThumbnailInternal(assetUrl, options) {
    var support = getWebGLSupport();
    if (!support.ok) {
      return failure(support.reason, support.message, support.error, { assetUrl: assetUrl });
    }

    var modules;
    try {
      modules = await importCoreModules();
    } catch (moduleError) {
      return failure(
        'three-modules-unavailable',
        'Local three.js modules could not be loaded. Check the import map and vendor/three layout.',
        moduleError,
        { assetUrl: assetUrl }
      );
    }

    var rendererState;
    try {
      rendererState = getSharedRendererState(modules.THREE);
    } catch (rendererError) {
      return failure(
        rendererError.reason || 'webgl-renderer-unavailable',
        errorMessage(rendererError, 'The shared WebGL thumbnail renderer could not be created.'),
        rendererError,
        { assetUrl: assetUrl }
      );
    }

    var THREE = modules.THREE;
    var renderer = rendererState.renderer;
    var width = options.width;
    var height = options.height;
    var aspect = width / Math.max(height, 1);
    var gltf = null;

    try {
      configureRenderer(THREE, renderer, options);
      renderer.setPixelRatio(options.pixelRatio);
      renderer.setSize(width, height, false);
    } catch (resizeError) {
      return failure(
        'renderer-resize-failed',
        'The shared renderer could not be sized for thumbnail output.',
        resizeError,
        { assetUrl: assetUrl, width: width, height: height }
      );
    }

    var loader;
    try {
      loader = createGLTFLoader(modules, options);
    } catch (loaderError) {
      return failure(
        loaderError.reason || 'loader-configuration-failed',
        errorMessage(loaderError, 'The GLTF/DRACO loader could not be configured.'),
        loaderError,
        { assetUrl: assetUrl }
      );
    }

    try {
      gltf = await loadGLTFWithTimeout(loader, assetUrl, options.timeoutMs);
    } catch (loadError) {
      var loadReason = classifyLoadFailure(loadError);
      var loadMessage = loadReason === 'load-timeout'
        ? errorMessage(loadError, 'Timed out while loading the local GLB.')
        : loadReason === 'external-url-blocked'
          ? errorMessage(loadError, 'A cross-origin GLB dependency was blocked.')
          : 'The local GLB could not be loaded or parsed.';
      return failure(loadReason, loadMessage, loadError, { assetUrl: assetUrl });
    }

    try {
      var object = extractGLTFScene(gltf);
      if (!object) {
        return failure('empty-scene', 'The GLB loaded but did not contain a renderable scene.', null, {
          assetUrl: assetUrl
        });
      }
      applyAssetRecolor(THREE, object, options.recolor);
      applyRelaxedPose(object, options.pose);

      var bundle = createRenderScene(THREE, options, aspect);
      bundle.scene.add(object);
      bundle.scene.updateMatrixWorld(true);
      var frame = frameCameraOnObject(THREE, bundle.camera, object, options);
      bundle.lights.update(frame.center, frame.radius);

      renderer.render(bundle.scene, bundle.camera);
      var dataUrl = rendererState.canvas.toDataURL(options.mimeType, options.quality);
      if (typeof dataUrl !== 'string' || dataUrl.indexOf('data:') !== 0) {
        throw createError('thumbnail-readback-failed', 'Canvas readback did not produce a data URL.');
      }

      return success({
        assetUrl: assetUrl,
        dataUrl: dataUrl,
        width: width,
        height: height,
        pixelWidth: rendererState.canvas.width,
        pixelHeight: rendererState.canvas.height,
        pixelRatio: options.pixelRatio,
        mimeType: options.mimeType,
        frame: {
          center: [frame.center.x, frame.center.y, frame.center.z],
          radius: frame.radius,
          distance: frame.distance,
          empty: frame.empty
        },
        fromCache: false
      });
    } catch (renderError) {
      return failure(
        'render-failed',
        'The GLB loaded, but WebGL rendering or canvas readback failed.',
        renderError,
        { assetUrl: assetUrl }
      );
    } finally {
      if (gltf) disposeGLTF(gltf);
    }
  }

  function renderThumbnail(assetUrl, inputOptions) {
    var args = normalizeThumbnailArguments(assetUrl, inputOptions);
    var prepared = prepareThumbnailRequest(args.assetUrl, args.options);
    if (prepared.errorResult) return Promise.resolve(prepared.errorResult);
    return schedulePreparedThumbnail(prepared, null, true);
  }

  function createThumbnailQueue(defaultOptions) {
    var defaults = optionsObject(defaultOptions);
    var pending = new Set();
    var tokens = new Set();
    var disposed = false;

    function enqueue(assetUrl, itemOptions) {
      if (disposed) {
        return Promise.resolve(failure(
          'queue-disposed',
          'This thumbnail queue has been disposed.',
          null,
          { assetUrl: normalizeUrlInput(assetUrl) }
        ));
      }

      var args = normalizeThumbnailArguments(assetUrl, itemOptions);
      var merged = Object.assign({}, defaults, optionsObject(args.options));
      var prepared = prepareThumbnailRequest(args.assetUrl, merged);
      if (prepared.errorResult) return Promise.resolve(prepared.errorResult);

      var token = {
        cancelled: false,
        settled: false
      };
      tokens.add(token);
      var promise = schedulePreparedThumbnail(prepared, token, false);
      pending.add(promise);
      promise.then(function queueSettled() {
        token.settled = true;
        tokens.delete(token);
        pending.delete(promise);
      });
      return promise;
    }

    function cancelAll() {
      var count = 0;
      tokens.forEach(function cancelToken(token) {
        if (!token.settled && !token.cancelled) {
          token.cancelled = true;
          count += 1;
        }
      });
      return count;
    }

    return {
      enqueue: enqueue,
      add: enqueue,
      render: enqueue,
      idle: function idle() {
        return Promise.all(Array.from(pending));
      },
      cancelAll: cancelAll,
      dispose: function disposeQueue() {
        if (disposed) return false;
        disposed = true;
        cancelAll();
        return true;
      },
      get pendingCount() {
        return pending.size;
      },
      get disposed() {
        return disposed;
      }
    };
  }

  /* ------------------------------------------------------------------------ */
  /* Manual orbit fallback                                                    */
  /* ------------------------------------------------------------------------ */

  function createManualOrbitControls(THREE, camera, domElement, frame, options, onInteraction) {
    var settings = optionsObject(options);
    var target = frame.center.clone();
    var spherical = new THREE.Spherical();
    var activePointers = new Map();
    var boundListeners = [];
    var lastPinchDistance = 0;
    var lastUpdateTime = nowMs();
    var disposed = false;

    var rotateSpeed = clamp(finiteOr(settings.rotateSpeed, 1), 0.05, 5) * 0.005;
    var zoomSpeed = clamp(finiteOr(settings.zoomSpeed, 1), 0.05, 5);
    var autoRotate = settings.autoRotate === true;
    var autoRotateSpeed = finiteOr(settings.autoRotateSpeed, 0.8);
    var minimumDistance = Math.max(frame.radius * clamp(finiteOr(settings.minDistanceFactor, 0.45), 0.01, 10), frame.radius / 1000);
    var maximumDistance = Math.max(frame.radius * clamp(finiteOr(settings.maxDistanceFactor, 6), 1, 100), minimumDistance * 1.1);

    function listen(target, type, handler, listenerOptions) {
      target.addEventListener(type, handler, listenerOptions);
      boundListeners.push({
        target: target,
        type: type,
        handler: handler,
        options: listenerOptions
      });
    }

    function syncFromCamera() {
      var offset = camera.position.clone().sub(target);
      if (offset.lengthSq() < 1e-12) offset.set(0, 0, Math.max(frame.radius, 0.0001));
      spherical.setFromVector3(offset);
    }

    function clampSpherical() {
      spherical.radius = clamp(spherical.radius, minimumDistance, maximumDistance);
      spherical.phi = clamp(spherical.phi, 0.05, Math.PI - 0.05);
    }

    function apply() {
      clampSpherical();
      var position = new THREE.Vector3().setFromSpherical(spherical).add(target);
      camera.position.copy(position);
      camera.lookAt(target);
    }

    function markInteraction() {
      if (typeof onInteraction === 'function') onInteraction();
    }

    function pointerDistance() {
      var points = Array.from(activePointers.values());
      if (points.length < 2) return 0;
      var dx = points[0].x - points[1].x;
      var dy = points[0].y - points[1].y;
      return Math.sqrt(dx * dx + dy * dy);
    }

    function onPointerDown(event) {
      if (disposed) return;
      if (typeof event.button === 'number' && event.button !== 0) return;
      activePointers.set(event.pointerId, { x: event.clientX, y: event.clientY });
      try {
        if (typeof domElement.setPointerCapture === 'function') domElement.setPointerCapture(event.pointerId);
      } catch (ignored) {
        // Pointer capture is helpful but not required.
      }
      if (activePointers.size === 2) lastPinchDistance = pointerDistance();
      markInteraction();
      if (typeof event.preventDefault === 'function') event.preventDefault();
    }

    function onPointerMove(event) {
      if (disposed || !activePointers.has(event.pointerId)) return;
      var previous = activePointers.get(event.pointerId);
      var dx = event.clientX - previous.x;
      var dy = event.clientY - previous.y;
      activePointers.set(event.pointerId, { x: event.clientX, y: event.clientY });

      if (activePointers.size === 1) {
        spherical.theta -= dx * rotateSpeed;
        spherical.phi -= dy * rotateSpeed;
      } else if (activePointers.size >= 2) {
        var distance = pointerDistance();
        if (distance > 0 && lastPinchDistance > 0) {
          spherical.radius *= lastPinchDistance / distance;
        }
        lastPinchDistance = distance;
      }
      apply();
      markInteraction();
      if (typeof event.preventDefault === 'function') event.preventDefault();
    }

    function onPointerEnd(event) {
      if (!activePointers.has(event.pointerId)) return;
      activePointers.delete(event.pointerId);
      if (activePointers.size < 2) lastPinchDistance = 0;
      try {
        if (typeof domElement.releasePointerCapture === 'function') domElement.releasePointerCapture(event.pointerId);
      } catch (ignored) {
        // Capture may already have been released.
      }
    }

    function onWheel(event) {
      if (disposed) return;
      var delta = finiteOr(event.deltaY, 0);
      if (event.deltaMode === 1) delta *= 16;
      else if (event.deltaMode === 2) delta *= 120;
      spherical.radius *= Math.exp(delta * 0.001 * zoomSpeed);
      apply();
      markInteraction();
      if (typeof event.preventDefault === 'function') event.preventDefault();
    }

    function onContextMenu(event) {
      if (typeof event.preventDefault === 'function') event.preventDefault();
    }

    syncFromCamera();
    spherical.radius = clamp(spherical.radius, minimumDistance, maximumDistance);

    if (typeof global.PointerEvent !== 'undefined') {
      listen(domElement, 'pointerdown', onPointerDown, false);
      listen(domElement, 'pointermove', onPointerMove, false);
      listen(domElement, 'pointerup', onPointerEnd, false);
      listen(domElement, 'pointercancel', onPointerEnd, false);
    } else {
      // Very old browsers without PointerEvent still get basic mouse orbiting.
      var mouseDown = false;
      var lastMouse = { x: 0, y: 0 };
      listen(domElement, 'mousedown', function mouseDownHandler(event) {
        if (event.button !== 0) return;
        mouseDown = true;
        lastMouse = { x: event.clientX, y: event.clientY };
        markInteraction();
        event.preventDefault();
      }, false);
      listen(global, 'mousemove', function mouseMoveHandler(event) {
        if (!mouseDown || disposed) return;
        spherical.theta -= (event.clientX - lastMouse.x) * rotateSpeed;
        spherical.phi -= (event.clientY - lastMouse.y) * rotateSpeed;
        lastMouse = { x: event.clientX, y: event.clientY };
        apply();
        markInteraction();
      }, false);
      listen(global, 'mouseup', function mouseUpHandler() {
        mouseDown = false;
      }, false);
    }
    listen(domElement, 'wheel', onWheel, { passive: false });
    listen(domElement, 'contextmenu', onContextMenu, false);

    return {
      target: target,
      syncFromCamera: syncFromCamera,
      update: function updateManualOrbit() {
        if (disposed) return false;
        var currentTime = nowMs();
        var deltaSeconds = Math.max(0, (currentTime - lastUpdateTime) / 1000);
        lastUpdateTime = currentTime;
        if (autoRotate && activePointers.size === 0) {
          spherical.theta -= autoRotateSpeed * deltaSeconds;
          apply();
          return true;
        }
        return false;
      },
      dispose: function disposeManualOrbit() {
        if (disposed) return;
        disposed = true;
        boundListeners.forEach(function removeListener(listener) {
          listener.target.removeEventListener(listener.type, listener.handler, listener.options);
        });
        boundListeners.length = 0;
        activePointers.clear();
      }
    };
  }

  /* ------------------------------------------------------------------------ */
  /* Interactive detail-drawer orbit viewer                                   */
  /* ------------------------------------------------------------------------ */

  function resolveContainer(input) {
    if (!global.document) return null;
    if (typeof input === 'string') {
      try {
        return global.document.querySelector(input);
      } catch (ignored) {
        return null;
      }
    }
    if (input && typeof input.appendChild === 'function') return input;
    return null;
  }

  function failedOrbitController(reason, message, cause) {
    var result = failure(reason, message, cause);
    var facade = {
      ok: false,
      status: 'failed',
      reason: reason,
      error: result.error,
      canvas: null,
      controls: null,
      frame: null,
      ready: Promise.resolve(result),
      dispose: function disposeFailedViewer() { return false; },
      resize: function resizeFailedViewer() { return false; },
      setAccentColor: function setAccentFailedViewer() { return false; }
    };
    var promiseController = Promise.resolve(facade);
    Object.defineProperties(promiseController, {
      ok: { value: false, enumerable: true },
      status: { value: 'failed', enumerable: true },
      reason: { value: reason, enumerable: true },
      error: { value: result.error, enumerable: true },
      controls: { value: null, enumerable: true },
      frame: { value: null, enumerable: true },
      canvas: { value: null, enumerable: true },
      ready: { value: facade.ready, enumerable: true },
      dispose: { value: facade.dispose, enumerable: true },
      resize: { value: facade.resize, enumerable: true },
      setAccentColor: { value: facade.setAccentColor, enumerable: true }
    });
    return promiseController;
  }

  function normalizeOrbitOptions(input) {
    var raw = optionsObject(input);
    return {
      width: positiveOrNull(raw.width),
      height: positiveOrNull(raw.height),
      aspectRatio: parseAspectRatio(raw.aspectRatio, 4 / 3),
      pixelRatio: raw.pixelRatio === undefined || raw.pixelRatio === null
        ? null
        : clamp(finiteOr(raw.pixelRatio, 1), 0.5, 3),
      accentColor: firstDefined(raw.accentColor, raw.accent, DEFAULT_ACCENT),
      rimColor: raw.rimColor,
      fillColor: raw.fillColor,
      accentLighting: raw.accentLighting !== false,
      fitPadding: clamp(finiteOr(raw.fitPadding, 1.15), 0.75, 3),
      exposure: clamp(finiteOr(raw.exposure, 1), 0.1, 4),
      fov: clamp(finiteOr(raw.fov, 38), 15, 70),
      decoderPath: normalizeDecoderPath(raw.decoderPath),
      timeoutMs: clamp(finiteOr(firstDefined(raw.timeoutMs, raw.timeout), 20000), 1000, 120000),
      view: raw.view,
      cameraDirection: raw.cameraDirection,
      minimumRadius: raw.minimumRadius,
      autoRotate: raw.autoRotate === true,
      autoRotateSpeed: finiteOr(raw.autoRotateSpeed, 0.8),
      enablePan: raw.enablePan === true,
      damping: raw.damping !== false,
      dampingFactor: clamp(finiteOr(raw.dampingFactor, 0.08), 0.01, 0.5),
      rotateSpeed: clamp(finiteOr(raw.rotateSpeed, 1), 0.05, 5),
      zoomSpeed: clamp(finiteOr(raw.zoomSpeed, 1), 0.05, 5),
      minDistanceFactor: clamp(finiteOr(raw.minDistanceFactor, 0.45), 0.01, 10),
      maxDistanceFactor: clamp(finiteOr(raw.maxDistanceFactor, 6), 1, 100),
      canvasClass: normalizeUrlInput(raw.canvasClass) || 'sotd-glb-orbit-canvas',
      canvasStyle: isObject(raw.canvasStyle) ? raw.canvasStyle : null,
      hideFallbackOnSuccess: raw.hideFallbackOnSuccess !== false && raw.preserveFallback !== true,
      ariaLabel: normalizeUrlInput(firstDefined(raw.ariaLabel, raw.label)) || 'Interactive 3D asset preview',
      recolor: isObject(raw.recolor) ? raw.recolor : null,
      pose: raw.pose === false ? false : (isObject(raw.pose) ? raw.pose : {}),
      onReady: raw.onReady,
      onError: raw.onError
    };
  }

  function measureOrbitSize(container, state, options) {
    var rect = { width: 0, height: 0 };
    try {
      if (container && typeof container.getBoundingClientRect === 'function') rect = container.getBoundingClientRect();
    } catch (ignored) {
      // Fall back below.
    }

    var width = options.width || positiveOrNull(rect.width) || positiveOrNull(container && container.clientWidth) || 320;
    var initialHeight = positiveOrNull(state.initialHeight);
    var currentHeight = state.useOverlayCanvas ? positiveOrNull(rect.height) : null;
    var height = options.height || currentHeight || initialHeight || width / Math.max(options.aspectRatio, 0.01);

    width = Math.round(clamp(width, 16, 2048));
    height = Math.round(clamp(height, 16, 2048));
    return {
      width: width,
      height: height,
      pixelRatio: options.pixelRatio || clamp(finiteOr(global.devicePixelRatio, 1), 0.5, 2.5)
    };
  }

  function renderOrbitFrame(state) {
    if (state.disposed || state.contextLost || !state.renderer || !state.scene || !state.camera) return false;
    state.renderer.render(state.scene, state.camera);
    return true;
  }

  function performOrbitResize(container, state, options, force) {
    if (state.disposed || !state.renderer || !state.camera) return false;
    var size = measureOrbitSize(container, state, options);
    var unchanged = state.width === size.width &&
      state.height === size.height &&
      Math.abs((state.pixelRatio || 0) - size.pixelRatio) < 0.001;
    if (unchanged && !force) return false;

    state.width = size.width;
    state.height = size.height;
    state.pixelRatio = size.pixelRatio;
    state.renderer.setPixelRatio(size.pixelRatio);
    state.renderer.setSize(size.width, size.height, false);
    state.camera.aspect = size.width / Math.max(size.height, 1);
    state.camera.updateProjectionMatrix();

    if (state.frame && !state.userInteracted) {
      refitCameraAlongCurrentDirection(state.camera, state.frame, options.fitPadding);
      if (state.lights) state.lights.update(state.frame.center, state.frame.radius);
      if (state.controls && state.controls.target && typeof state.controls.target.copy === 'function') {
        state.controls.target.copy(state.frame.center);
      }
      if (state.controls && typeof state.controls.syncFromCamera === 'function') state.controls.syncFromCamera();
    }

    try {
      renderOrbitFrame(state);
    } catch (ignored) {
      // The animation loop reports persistent render errors.
    }
    return true;
  }

  function addStateListener(state, target, type, handler, options) {
    target.addEventListener(type, handler, options);
    state.listeners.push({
      target: target,
      type: type,
      handler: handler,
      options: options
    });
  }

  function installOrbitResizeHandling(container, state, options) {
    var scheduled = false;
    var onResize = function onResize() {
      if (state.disposed || scheduled) return;
      scheduled = true;
      requestFrame(function resizeFrame() {
        scheduled = false;
        performOrbitResize(container, state, options, false);
      });
    };

    if (typeof global.ResizeObserver === 'function') {
      var observer = new global.ResizeObserver(onResize);
      observer.observe(container);
      state.cleanupResize = function cleanupResizeObserver() {
        observer.disconnect();
      };
    } else {
      global.addEventListener('resize', onResize, false);
      state.cleanupResize = function cleanupWindowResize() {
        global.removeEventListener('resize', onResize, false);
      };
    }
  }

  function setupOrbitControlsAdapter(state, OrbitControls, options) {
    var frame = state.frame;
    var camera = state.camera;
    var canvas = state.canvas;
    var markInteraction = function markInteraction() {
      state.userInteracted = true;
    };

    if (OrbitControls) {
      try {
        var controls = new OrbitControls(camera, canvas);
        controls.target.copy(frame.center);
        controls.enableDamping = options.damping;
        controls.dampingFactor = options.dampingFactor;
        controls.enablePan = options.enablePan;
        controls.rotateSpeed = options.rotateSpeed;
        controls.zoomSpeed = options.zoomSpeed;
        controls.autoRotate = options.autoRotate;
        controls.autoRotateSpeed = options.autoRotateSpeed;
        controls.minDistance = Math.max(frame.radius * options.minDistanceFactor, frame.radius / 1000);
        controls.maxDistance = Math.max(frame.radius * options.maxDistanceFactor, controls.minDistance * 1.1);
        if (typeof controls.addEventListener === 'function') controls.addEventListener('start', markInteraction);
        if (typeof controls.update === 'function') controls.update();
        return {
          instance: controls,
          type: 'orbit-controls'
        };
      } catch (ignored) {
        // Fall through to the manual implementation.
      }
    }

    return {
      instance: createManualOrbitControls(state.THREE, camera, canvas, frame, options, markInteraction),
      type: 'manual'
    };
  }

  function copyFrame(frame) {
    if (!frame) return null;
    return {
      center: [frame.center.x, frame.center.y, frame.center.z],
      radius: frame.radius,
      distance: frame.distance,
      empty: frame.empty
    };
  }

  async function initializeOrbitViewer(controller, state, container, assetUrl, options) {
    var modules;
    try {
      modules = await importCoreModules();
    } catch (moduleError) {
      return failure(
        'three-modules-unavailable',
        'Local three.js modules could not be loaded. Check the import map and vendor/three layout.',
        moduleError,
        { assetUrl: assetUrl }
      );
    }

    if (state.disposed) {
      return failure('viewer-disposed', 'The orbit viewer was disposed before initialization completed.', null, {
        assetUrl: assetUrl
      });
    }

    state.THREE = modules.THREE;
    var controlsModulePromise = importOrbitControls();

    try {
      state.renderer = new modules.THREE.WebGLRenderer({
        canvas: state.canvas,
        alpha: true,
        antialias: true,
        depth: true,
        stencil: false,
        preserveDrawingBuffer: true,
        powerPreference: 'high-performance'
      });
      configureRenderer(modules.THREE, state.renderer, options);
    } catch (rendererError) {
      return failure(
        'webgl-renderer-unavailable',
        'The dedicated WebGL orbit renderer could not be created.',
        rendererError,
        { assetUrl: assetUrl }
      );
    }

    addStateListener(state, state.canvas, 'webglcontextlost', function orbitContextLost(event) {
      if (event && typeof event.preventDefault === 'function') event.preventDefault();
      state.contextLost = true;
      controller.status = 'context-lost';
    }, false);
    addStateListener(state, state.canvas, 'webglcontextrestored', function orbitContextRestored() {
      state.contextLost = false;
      configureRenderer(modules.THREE, state.renderer, options);
      controller.status = 'ready';
    }, false);

    try {
      var bundle = createRenderScene(modules.THREE, options, 1);
      state.scene = bundle.scene;
      state.camera = bundle.camera;
      state.lights = bundle.lights;
      performOrbitResize(container, state, options, true);

      var loader = createGLTFLoader(modules, options);
      var gltf;
      try {
        gltf = await loadGLTFWithTimeout(loader, assetUrl, options.timeoutMs);
      } catch (loadError) {
        if (loadError && !loadError.reason) loadError.reason = 'load-failed';
        throw loadError;
      }

      if (state.disposed) {
        disposeGLTF(gltf);
        return failure('viewer-disposed', 'The orbit viewer was disposed before the GLB finished loading.', null, {
          assetUrl: assetUrl
        });
      }

      var object = extractGLTFScene(gltf);
      if (!object) {
        disposeGLTF(gltf);
        return failure('empty-scene', 'The GLB loaded but did not contain a renderable scene.', null, {
          assetUrl: assetUrl
        });
      }

      applyAssetRecolor(modules.THREE, object, options.recolor);
      applyRelaxedPose(object, options.pose);
      state.gltf = gltf;
      state.model = object;
      state.scene.add(object);
      state.scene.updateMatrixWorld(true);
      state.frame = frameCameraOnObject(modules.THREE, state.camera, object, options);
      state.lights.update(state.frame.center, state.frame.radius);

      var OrbitControls = await controlsModulePromise;
      var controlsAdapter = setupOrbitControlsAdapter(state, OrbitControls, options);
      state.controls = controlsAdapter.instance;
      state.controlsType = controlsAdapter.type;
      controller.controls = state.controls;
      controller.frame = copyFrame(state.frame);

      installOrbitResizeHandling(container, state, options);
      performOrbitResize(container, state, options, true);
      renderOrbitFrame(state);
      startOrbitAnimationLoop(controller, state, options);

      return success({
        assetUrl: assetUrl,
        width: state.width,
        height: state.height,
        pixelRatio: state.pixelRatio,
        controlsType: state.controlsType,
        frame: copyFrame(state.frame),
        dataUrl: null
      });
    } catch (setupError) {
      var reason = setupError && setupError.reason ? setupError.reason : 'viewer-setup-failed';
      if (reason !== 'load-timeout' && reason !== 'external-url-blocked' && reason !== 'load-failed') {
        reason = 'viewer-setup-failed';
      }
      var message = reason === 'load-timeout'
        ? errorMessage(setupError, 'Timed out while loading the local GLB.')
        : reason === 'external-url-blocked'
          ? errorMessage(setupError, 'A cross-origin GLB dependency or decoder URL was blocked.')
          : reason === 'viewer-setup-failed'
            ? 'The interactive GLB viewer could not be initialized.'
            : 'The local GLB could not be loaded or parsed.';
      return failure(reason, message, setupError, { assetUrl: assetUrl });
    }
  }

  function startOrbitAnimationLoop(controller, state, options) {
    var runtimeErrorReported = false;

    function reportRuntimeError(error) {
      if (runtimeErrorReported) return;
      runtimeErrorReported = true;
      controller.ok = false;
      controller.status = 'render-error';
      var result = failure(
        'render-failed',
        'The interactive WebGL render loop failed.',
        error,
        { assetUrl: state.assetUrl }
      );
      controller.error = result.error;
      invokeCallback(options.onError, result, controller);
    }

    function tick() {
      if (state.disposed) return;
      state.animationFrame = requestFrame(tick);
      if (state.contextLost) return;

      try {
        if (state.controls && typeof state.controls.update === 'function') state.controls.update();
        state.renderer.render(state.scene, state.camera);
      } catch (error) {
        if (state.animationFrame !== null && state.animationFrame !== undefined) cancelFrame(state.animationFrame);
        state.animationFrame = null;
        reportRuntimeError(error);
      }
    }

    state.animationFrame = requestFrame(tick);
  }

  function createOrbitViewer(containerInput, assetUrlInput, inputOptions) {
    var options = normalizeOrbitOptions(inputOptions);
    var container = resolveContainer(containerInput);
    if (!container) {
      return failedOrbitController(
        'invalid-container',
        'createOrbitViewer requires a valid DOM container (or a selector matching one).'
      );
    }

    var assetUrl = normalizeUrlInput(assetUrlInput);
    if (!assetUrl) {
      return failedOrbitController('invalid-asset-url', 'createOrbitViewer requires a non-empty local GLB URL.');
    }
    if (!isLocalUrl(assetUrl)) {
      return failedOrbitController(
        'external-url-blocked',
        'Only same-origin, file, blob, or data GLB URLs are allowed; external network requests are disabled.'
      );
    }
    if (!isLocalUrl(options.decoderPath)) {
      return failedOrbitController(
        'external-url-blocked',
        'The Draco decoder path must be a local same-origin directory.'
      );
    }

    var support = getWebGLSupport();
    if (!support.ok) return failedOrbitController(support.reason, support.message, support.error);

    var initialRect = { width: 0, height: 0 };
    try {
      if (typeof container.getBoundingClientRect === 'function') initialRect = container.getBoundingClientRect();
    } catch (ignored) {
      // Measurement falls back to width-derived dimensions.
    }

    var initialWidth = positiveOrNull(initialRect.width);
    var initialHeight = positiveOrNull(initialRect.height);
    var useOverlayCanvas = Boolean(initialWidth && initialHeight);
    var originalContainerPosition = null;
    var containerPositionChanged = false;
    if (useOverlayCanvas && global.getComputedStyle) {
      try {
        var computedPosition = global.getComputedStyle(container).position;
        if (!computedPosition || computedPosition === 'static') {
          originalContainerPosition = container.style.position || '';
          container.style.position = 'relative';
          containerPositionChanged = true;
        }
      } catch (ignored) {
        // If position cannot be inspected, the absolutely positioned canvas
        // still works whenever the caller has established a containing block.
      }
    }

    var fallbackSiblings = [];
    if (container.children) {
      Array.prototype.forEach.call(container.children, function recordFallbackSibling(element) {
        fallbackSiblings.push({
          element: element,
          visibility: element.style ? element.style.visibility : '',
          ariaHidden: typeof element.getAttribute === 'function' ? element.getAttribute('aria-hidden') : null,
          hiddenByViewer: false
        });
      });
    }

    var canvas = global.document.createElement('canvas');
    canvas.className = options.canvasClass;
    canvas.setAttribute('data-sotd-glb-viewer', '');
    canvas.setAttribute('role', 'img');
    canvas.setAttribute('aria-label', options.ariaLabel);
    canvas.style.display = 'block';
    canvas.style.width = '100%';
    canvas.style.height = useOverlayCanvas ? '100%' : 'auto';
    canvas.style.touchAction = 'none';
    canvas.style.userSelect = 'none';
    canvas.style.webkitUserSelect = 'none';
    canvas.style.background = 'transparent';
    if (useOverlayCanvas) {
      canvas.style.position = 'absolute';
      canvas.style.inset = '0';
      canvas.style.zIndex = '1';
      canvas.style.borderRadius = 'inherit';
    }
    if (options.canvasStyle) {
      Object.keys(options.canvasStyle).forEach(function applyCanvasStyle(key) {
        try {
          canvas.style[key] = options.canvasStyle[key];
        } catch (ignored) {
          // Ignore invalid style properties.
        }
      });
    }

    var state = {
      THREE: null,
      canvas: canvas,
      renderer: null,
      scene: null,
      camera: null,
      lights: null,
      gltf: null,
      model: null,
      controls: null,
      controlsType: null,
      frame: null,
      assetUrl: assetUrl,
      width: 0,
      height: 0,
      pixelRatio: 0,
      initialHeight: initialHeight,
      useOverlayCanvas: useOverlayCanvas,
      fallbackSiblings: fallbackSiblings,
      originalContainerPosition: originalContainerPosition,
      containerPositionChanged: containerPositionChanged,
      userInteracted: false,
      contextLost: false,
      disposed: false,
      listeners: [],
      cleanupResize: null,
      animationFrame: null
    };

    var controller = {
      ok: false,
      status: 'loading',
      reason: null,
      error: null,
      canvas: canvas,
      controls: null,
      frame: null,
      ready: null,
      dispose: null,
      resize: null,
      setAccentColor: null
    };

    function setFallbackSiblingsHidden(hidden) {
      if (!options.hideFallbackOnSuccess) return;
      state.fallbackSiblings.forEach(function updateFallbackSibling(record) {
        var element = record.element;
        if (!element || !element.style) return;
        if (typeof element.hasAttribute === 'function' && element.hasAttribute('data-sotd-keep')) return;
        if (hidden) {
          if (record.hiddenByViewer) return;
          record.hiddenByViewer = true;
          element.style.visibility = 'hidden';
          if (typeof element.setAttribute === 'function') element.setAttribute('aria-hidden', 'true');
        } else if (record.hiddenByViewer) {
          record.hiddenByViewer = false;
          element.style.visibility = record.visibility || '';
          if (typeof element.setAttribute === 'function') {
            if (record.ariaHidden === null && typeof element.removeAttribute === 'function') element.removeAttribute('aria-hidden');
            else if (record.ariaHidden !== null) element.setAttribute('aria-hidden', record.ariaHidden);
          }
        }
      });
    }

    function disposeInternal(finalStatus) {
      if (state.disposed) return false;
      state.disposed = true;

      setFallbackSiblingsHidden(false);
      if (state.containerPositionChanged && container.style.position === 'relative') {
        container.style.position = state.originalContainerPosition || '';
      }

      if (state.animationFrame !== null && state.animationFrame !== undefined) cancelFrame(state.animationFrame);
      state.animationFrame = null;

      if (state.cleanupResize) {
        try {
          state.cleanupResize();
        } catch (ignored) {
          // Resize cleanup is best-effort.
        }
        state.cleanupResize = null;
      }

      if (state.controls && typeof state.controls.dispose === 'function') {
        try {
          state.controls.dispose();
        } catch (ignored) {
          // Controls disposal is best-effort.
        }
      }
      state.controls = null;
      controller.controls = null;

      state.listeners.forEach(function removeStateListener(listener) {
        try {
          listener.target.removeEventListener(listener.type, listener.handler, listener.options);
        } catch (ignored) {
          // Listener removal is best-effort.
        }
      });
      state.listeners.length = 0;

      if (state.gltf) disposeGLTF(state.gltf);
      else if (state.model) disposeObject3D(state.model);
      state.gltf = null;
      state.model = null;

      if (state.renderer) destroyRenderer(state.renderer);
      state.renderer = null;
      state.scene = null;
      state.camera = null;
      state.lights = null;

      if (canvas.parentNode && typeof canvas.parentNode.removeChild === 'function') {
        canvas.parentNode.removeChild(canvas);
      }

      controller.ok = false;
      controller.status = finalStatus || 'disposed';
      return true;
    }

    controller.dispose = function disposeOrbitViewer() {
      return disposeInternal('disposed');
    };
    controller.resize = function resizeOrbitViewer() {
      return performOrbitResize(container, state, options, true);
    };
    controller.setAccentColor = function setAccentColor(color) {
      if (state.disposed || !state.lights) return false;
      options.accentColor = color || options.accentColor;
      state.lights.setAccent(options.accentColor);
      try {
        renderOrbitFrame(state);
      } catch (ignored) {
        return false;
      }
      return true;
    };

    try {
      container.appendChild(canvas);
    } catch (appendError) {
      return failedOrbitController('invalid-container', 'The orbit viewer canvas could not be inserted into the container.', appendError);
    }

    controller.ready = initializeOrbitViewer(controller, state, container, assetUrl, options).then(
      function orbitReady(result) {
        if (result && result.ok) {
          setFallbackSiblingsHidden(true);
          controller.ok = true;
          controller.status = 'ready';
          controller.reason = null;
          controller.error = null;
          invokeCallback(options.onReady, result, controller);
        } else {
          controller.ok = false;
          controller.reason = result ? result.reason : 'viewer-setup-failed';
          controller.error = result ? result.error : null;
          if (controller.reason === 'viewer-disposed') controller.status = 'disposed';
          else controller.status = 'failed';
          if (!state.disposed) disposeInternal('failed');
          if (controller.reason !== 'viewer-disposed') invokeCallback(options.onError, result, controller);
        }
        return result;
      },
      function orbitUnexpected(error) {
        var result = failure(
          'viewer-unexpected-error',
          'Unexpected interactive viewer pipeline failure: ' + errorMessage(error),
          error,
          { assetUrl: assetUrl }
        );
        controller.ok = false;
        controller.status = 'failed';
        controller.reason = result.reason;
        controller.error = result.error;
        if (!state.disposed) disposeInternal('failed');
        invokeCallback(options.onError, result, controller);
        return result;
      }
    );

    // Return a real promise for broad caller compatibility while also
    // attaching the synchronous control surface to that promise. Awaiting (or
    // Promise.resolve(...).then(...)) yields a non-thenable settled facade,
    // avoiding promise/thenable self-resolution recursion. Direct callers can
    // still invoke dispose(), resize(), or inspect canvas immediately.
    var settledFacade = {};
    Object.defineProperties(settledFacade, {
      ok: { get: function getFacadeOk() { return controller.ok; }, enumerable: true },
      status: { get: function getFacadeStatus() { return controller.status; }, enumerable: true },
      reason: { get: function getFacadeReason() { return controller.reason; }, enumerable: true },
      error: { get: function getFacadeError() { return controller.error; }, enumerable: true },
      controls: { get: function getFacadeControls() { return controller.controls; }, enumerable: true },
      frame: { get: function getFacadeFrame() { return controller.frame; }, enumerable: true },
      canvas: { value: canvas, enumerable: true },
      ready: { value: controller.ready, enumerable: true },
      dispose: { value: function facadeDispose() { return controller.dispose(); }, enumerable: true },
      resize: { value: function facadeResize() { return controller.resize(); }, enumerable: true },
      setAccentColor: { value: function facadeSetAccent(color) { return controller.setAccentColor(color); }, enumerable: true }
    });

    var promiseController = controller.ready.then(function settledControllerPromise() {
      return settledFacade;
    });
    Object.defineProperties(promiseController, {
      ok: { get: function getControllerOk() { return controller.ok; }, enumerable: true },
      status: { get: function getControllerStatus() { return controller.status; }, enumerable: true },
      reason: { get: function getControllerReason() { return controller.reason; }, enumerable: true },
      error: { get: function getControllerError() { return controller.error; }, enumerable: true },
      controls: { get: function getControllerControls() { return controller.controls; }, enumerable: true },
      frame: { get: function getControllerFrame() { return controller.frame; }, enumerable: true },
      canvas: { value: canvas, enumerable: true },
      ready: { value: controller.ready, enumerable: true },
      dispose: { value: function promiseDispose() { return controller.dispose(); }, enumerable: true },
      resize: { value: function promiseResize() { return controller.resize(); }, enumerable: true },
      setAccentColor: { value: function promiseSetAccent(color) { return controller.setAccentColor(color); }, enumerable: true }
    });
    return promiseController;
  }

  /* ------------------------------------------------------------------------ */
  /* Public exposure                                                          */
  /* ------------------------------------------------------------------------ */

  var api = Object.freeze({
    createThumbnailQueue: createThumbnailQueue,
    renderThumbnail: renderThumbnail,
    createOrbitViewer: createOrbitViewer
  });

  try {
    Object.defineProperty(global, 'SOTDGLBViewer', {
      value: api,
      writable: true,
      configurable: true
    });
  } catch (ignored) {
    global.SOTDGLBViewer = api;
  }
})(typeof window !== 'undefined' ? window : globalThis);
