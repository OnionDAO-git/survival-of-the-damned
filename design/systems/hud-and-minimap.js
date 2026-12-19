// Map Agent 10: Playable HUD & Interactive Radar Minimap
// Zero imports. Standalone ES module.

const WORLD_RADIUS = 62;
const LOOP_RADIUS = 16.5;
const MOAT_OUTER_RADIUS = 22.0;
const RADAR_SIZE = 116;

const ZONE_META = {
  loop: {
    id: 'loop',
    name: 'Chicago Loop',
    short: 'Loop',
    color: '#38bdf8',
    fill: 'rgba(56, 189, 248, 0.24)',
    hoverFill: 'rgba(56, 189, 248, 0.42)',
    tier: 'Safe Hub'
  },
  snow: {
    id: 'snow',
    name: 'Snow / Whiteout',
    short: 'Snow',
    color: '#93c5fd',
    fill: 'rgba(147, 197, 253, 0.22)',
    hoverFill: 'rgba(147, 197, 253, 0.38)',
    tier: 'Tier II–III'
  },
  wasteland: {
    id: 'wasteland',
    name: 'Radioactive Wasteland',
    short: 'Wasteland',
    color: '#c084fc',
    fill: 'rgba(192, 132, 252, 0.22)',
    hoverFill: 'rgba(192, 132, 252, 0.38)',
    tier: 'Tier III–IV'
  },
  desert: {
    id: 'desert',
    name: 'Sunscorch Desert',
    short: 'Desert',
    color: '#f59e0b',
    fill: 'rgba(245, 158, 11, 0.22)',
    hoverFill: 'rgba(245, 158, 11, 0.38)',
    tier: 'Tier II–III'
  },
  forest: {
    id: 'forest',
    name: 'Forest / Wildlands',
    short: 'Forest',
    color: '#4ade80',
    fill: 'rgba(74, 222, 128, 0.22)',
    hoverFill: 'rgba(74, 222, 128, 0.38)',
    tier: 'Tier I–II'
  }
};

const QUADRANTS = [
  { id: 'snow', start: -Math.PI * 0.75, end: -Math.PI * 0.25 },
  { id: 'wasteland', start: -Math.PI * 0.25, end: Math.PI * 0.25 },
  { id: 'desert', start: Math.PI * 0.25, end: Math.PI * 0.75 },
  { id: 'forest', start: Math.PI * 0.75, end: Math.PI * 1.25 }
];

function clamp(v, min, max) {
  return v < min ? min : v > max ? max : v;
}

function resolveZoneFromPos(x, z) {
  const r = Math.hypot(x, z);
  if (r < MOAT_OUTER_RADIUS) return 'loop';
  if (Math.abs(z) >= Math.abs(x)) {
    return z < 0 ? 'snow' : 'desert';
  }
  return x < 0 ? 'forest' : 'wasteland';
}

function extractPos(state) {
  if (!state) return null;
  const src =
    state.pos ||
    state.position ||
    (state.player && (state.player.pos || state.player.position)) ||
    null;
  if (Array.isArray(src) && src.length >= 3) {
    return { x: Number(src[0]) || 0, z: Number(src[2]) || 0 };
  }
  if (Array.isArray(src) && src.length === 2) {
    return { x: Number(src[0]) || 0, z: Number(src[1]) || 0 };
  }
  if (src && typeof src === 'object') {
    return { x: Number(src.x) || 0, z: Number(src.z) || 0 };
  }
  if (typeof state.x === 'number' && typeof state.z === 'number') {
    return { x: state.x, z: state.z };
  }
  return null;
}

function extractSpawnPos(sp) {
  if (!sp) return null;
  const src = sp.pos || sp.position;
  if (Array.isArray(src) && src.length >= 3) {
    return { x: Number(src[0]) || 0, z: Number(src[2]) || 0 };
  }
  if (Array.isArray(src) && src.length === 2) {
    return { x: Number(src[0]) || 0, z: Number(src[1]) || 0 };
  }
  if (src && typeof src === 'object') {
    return { x: Number(src.x) || 0, z: Number(src.z) || 0 };
  }
  if (typeof sp.x === 'number' && typeof sp.z === 'number') {
    return { x: sp.x, z: sp.z };
  }
  return null;
}

function extractCanvasHeading(state) {
  if (!state) return -Math.PI / 2;
  const dir = state.dir || state.forward || state.facingVec;
  if (Array.isArray(dir) && dir.length >= 3) {
    const dx = Number(dir[0]) || 0;
    const dz = Number(dir[2]) || 0;
    if (dx * dx + dz * dz > 1e-6) return Math.atan2(dz, dx);
  } else if (dir && typeof dir === 'object' && ('x' in dir || 'z' in dir)) {
    const dx = Number(dir.x) || 0;
    const dz = Number(dir.z) || 0;
    if (dx * dx + dz * dz > 1e-6) return Math.atan2(dz, dx);
  }

  const yaw =
    typeof state.yaw === 'number'
      ? state.yaw
      : typeof state.heading === 'number'
        ? state.heading
        : typeof state.rotation === 'number'
          ? state.rotation
          : typeof state.angle === 'number'
            ? state.angle
            : null;
  if (yaw !== null) {
    // Three.js rotation.y convention: forward (+Z) rotates to (sin(yaw), cos(yaw))
    return Math.atan2(Math.cos(yaw), Math.sin(yaw));
  }

  const vel = state.vel || state.velocity;
  if (vel && typeof vel === 'object') {
    const vx = Number(vel.x) || 0;
    const vz = Number(vel.z) || 0;
    if (vx * vx + vz * vz > 1e-4) return Math.atan2(vz, vx);
  }
  return -Math.PI / 2;
}

function injectStyles() {
  if (typeof document === 'undefined') return;
  if (document.getElementById('sotd-playable-hud-styles')) return;

  const style = document.createElement('style');
  style.id = 'sotd-playable-hud-styles';
  style.textContent = `
    .sotd-hud-root {
      position: fixed;
      inset: 0;
      pointer-events: none;
      z-index: 22;
      font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, Inter, sans-serif;
      color: #e8eefc;
    }

    /* Top-left dock below .topbar brand & zone pills */
    .sotd-hud-dock {
      position: fixed;
      top: 72px;
      left: 14px;
      display: flex;
      flex-direction: column;
      align-items: flex-start;
      gap: 10px;
      pointer-events: none;
    }
    .sotd-hud-dock > * {
      pointer-events: auto;
    }

    /* Prominent Play Mode Toggle Button */
    .sotd-hud-play-btn {
      display: inline-flex;
      align-items: center;
      gap: 8px;
      padding: 9px 14px;
      border-radius: 12px;
      border: 1px solid rgba(56, 189, 248, 0.55);
      background: linear-gradient(135deg, rgba(14, 116, 144, 0.88), rgba(15, 23, 42, 0.92));
      color: #f0f9ff;
      font-size: 12px;
      font-weight: 800;
      letter-spacing: 0.06em;
      text-transform: uppercase;
      cursor: pointer;
      backdrop-filter: blur(12px);
      box-shadow: 0 8px 24px rgba(2, 132, 199, 0.28), inset 0 1px 0 rgba(255, 255, 255, 0.16);
      transition: transform 0.16s ease, box-shadow 0.16s ease, background 0.18s ease, border-color 0.18s ease;
    }
    .sotd-hud-play-btn:hover {
      transform: translateY(-1px);
      border-color: rgba(125, 211, 252, 0.85);
      box-shadow: 0 10px 28px rgba(56, 189, 248, 0.38), inset 0 1px 0 rgba(255, 255, 255, 0.22);
    }
    .sotd-hud-play-btn:active {
      transform: translateY(0);
    }
    .sotd-hud-play-btn.is-playing {
      border-color: rgba(244, 63, 94, 0.65);
      background: linear-gradient(135deg, rgba(159, 18, 57, 0.86), rgba(15, 23, 42, 0.92));
      box-shadow: 0 8px 24px rgba(244, 63, 94, 0.28), inset 0 1px 0 rgba(255, 255, 255, 0.14);
      color: #fff1f2;
    }
    .sotd-hud-play-btn.is-playing:hover {
      border-color: rgba(251, 113, 133, 0.9);
      box-shadow: 0 10px 28px rgba(244, 63, 94, 0.4);
    }
    .sotd-hud-play-dot {
      width: 8px;
      height: 8px;
      border-radius: 50%;
      background: #4ade80;
      box-shadow: 0 0 10px #4ade80;
      flex-shrink: 0;
    }
    .sotd-hud-play-btn.is-playing .sotd-hud-play-dot {
      background: #fb7185;
      box-shadow: 0 0 10px #fb7185;
      animation: sotd-hud-pulse 1.3s ease-in-out infinite;
    }

    @keyframes sotd-hud-pulse {
      0%, 100% { opacity: 1; transform: scale(1); }
      50% { opacity: 0.55; transform: scale(0.84); }
    }

    /* Interactive Circular Radar Minimap */
    .sotd-hud-radar-wrap {
      position: relative;
      width: 124px;
      height: 124px;
      padding: 4px;
      border-radius: 50%;
      background: rgba(11, 17, 30, 0.86);
      border: 1px solid rgba(148, 179, 255, 0.24);
      backdrop-filter: blur(12px);
      box-shadow: 0 12px 32px rgba(0, 0, 0, 0.52), inset 0 0 16px rgba(56, 189, 248, 0.08);
      display: flex;
      align-items: center;
      justify-content: center;
      cursor: pointer;
      transition: border-color 0.18s ease, box-shadow 0.18s ease;
    }
    .sotd-hud-radar-wrap:hover {
      border-color: rgba(56, 189, 248, 0.55);
      box-shadow: 0 14px 36px rgba(0, 0, 0, 0.6), 0 0 18px rgba(56, 189, 248, 0.18);
    }
    .sotd-hud-radar-canvas {
      width: 116px !important;
      height: 116px !important;
      border-radius: 50%;
      display: block;
    }
    .sotd-hud-radar-tip {
      position: absolute;
      left: 50%;
      bottom: -24px;
      transform: translateX(-50%);
      padding: 2px 8px;
      border-radius: 999px;
      background: rgba(9, 14, 26, 0.92);
      border: 1px solid rgba(148, 179, 255, 0.25);
      font-size: 10px;
      font-weight: 700;
      letter-spacing: 0.04em;
      text-transform: uppercase;
      color: #dbeafe;
      white-space: nowrap;
      pointer-events: none;
      opacity: 0;
      transition: opacity 0.14s ease;
    }
    .sotd-hud-radar-tip.visible {
      opacity: 1;
    }

    /* Bottom-center Play Mode HUD bar (centered in non-drawer canvas area) */
    .sotd-hud-playbar {
      position: fixed;
      bottom: 62px;
      left: calc((100% - 382px) / 2);
      transform: translate(-50%, 10px);
      display: flex;
      flex-direction: column;
      align-items: center;
      gap: 7px;
      max-width: calc(100% - 416px);
      opacity: 0;
      pointer-events: none;
      transition: opacity 0.2s ease, transform 0.2s ease;
    }
    .sotd-hud-playbar.visible {
      opacity: 1;
      transform: translate(-50%, 0);
      pointer-events: auto;
    }

    .sotd-hud-status-row {
      display: flex;
      align-items: center;
      flex-wrap: wrap;
      justify-content: center;
      gap: 10px;
      padding: 8px 13px;
      border-radius: 14px;
      background: rgba(11, 17, 30, 0.88);
      border: 1px solid rgba(148, 179, 255, 0.22);
      backdrop-filter: blur(14px);
      box-shadow: 0 14px 36px rgba(0, 0, 0, 0.5);
    }

    .sotd-hud-zone-badge {
      display: inline-flex;
      align-items: center;
      gap: 7px;
      padding: 4px 10px;
      border-radius: 999px;
      background: rgba(255, 255, 255, 0.05);
      border: 1px solid rgba(56, 189, 248, 0.45);
      font-size: 11.5px;
      font-weight: 800;
      letter-spacing: 0.03em;
      color: #f8fafc;
      white-space: nowrap;
      cursor: pointer;
    }
    .sotd-hud-zone-dot {
      width: 8px;
      height: 8px;
      border-radius: 50%;
      flex-shrink: 0;
    }

    .sotd-hud-divider {
      width: 1px;
      height: 20px;
      background: rgba(148, 179, 255, 0.18);
    }

    .sotd-hud-weapon {
      display: flex;
      flex-direction: column;
      gap: 1px;
      min-width: 122px;
    }
    .sotd-hud-label {
      font-size: 9.5px;
      font-weight: 700;
      letter-spacing: 0.08em;
      text-transform: uppercase;
      color: #93a4c6;
      line-height: 1;
    }
    .sotd-hud-weapon-name {
      font-size: 12.5px;
      font-weight: 700;
      color: #f8fafc;
      white-space: nowrap;
      overflow: hidden;
      text-overflow: ellipsis;
      max-width: 185px;
    }

    .sotd-hud-dash {
      display: flex;
      flex-direction: column;
      gap: 4px;
      min-width: 112px;
    }
    .sotd-hud-dash-head {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 8px;
    }
    .sotd-hud-dash-state {
      font-size: 9.5px;
      font-weight: 800;
      letter-spacing: 0.06em;
      text-transform: uppercase;
      color: #4ade80;
    }
    .sotd-hud-dash-state.recharging {
      color: #fbbf24;
    }
    .sotd-hud-dash-track {
      width: 112px;
      height: 6px;
      border-radius: 999px;
      background: rgba(148, 163, 184, 0.2);
      overflow: hidden;
      border: 1px solid rgba(148, 179, 255, 0.16);
    }
    .sotd-hud-dash-fill {
      height: 100%;
      width: 100%;
      border-radius: 999px;
      background: linear-gradient(90deg, #38bdf8, #4ade80);
      box-shadow: 0 0 10px rgba(74, 222, 128, 0.55);
      transition: width 0.06s linear;
    }
    .sotd-hud-dash-fill.recharging {
      background: linear-gradient(90deg, #0284c7, #38bdf8);
      box-shadow: 0 0 8px rgba(56, 189, 248, 0.45);
    }

    .sotd-hud-controls {
      display: inline-flex;
      align-items: center;
      gap: 8px;
      padding: 5px 11px;
      border-radius: 999px;
      background: rgba(9, 14, 26, 0.8);
      border: 1px solid rgba(148, 179, 255, 0.16);
      backdrop-filter: blur(10px);
      font-size: 11px;
      color: #93a4c6;
      white-space: nowrap;
    }
    .sotd-hud-controls kbd {
      display: inline-block;
      padding: 1px 5px;
      border-radius: 4px;
      background: rgba(255, 255, 255, 0.09);
      border: 1px solid rgba(255, 255, 255, 0.16);
      color: #f1f5f9;
      font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
      font-size: 10px;
      font-weight: 700;
    }

    @media (max-width: 980px) {
      .sotd-hud-playbar {
        left: 50%;
        max-width: calc(100% - 28px);
      }
    }
  `;
  document.head.appendChild(style);
}

export function createPlayableHud(containerEl, onTogglePlay, onSelectZone) {
  injectStyles();

  const host = containerEl || document.body;
  const root = document.createElement('div');
  root.className = 'sotd-hud-root';

  // Top-left dock (below brand): Play toggle + 116x116 circular Radar Minimap
  const dock = document.createElement('div');
  dock.className = 'sotd-hud-dock';

  const playBtn = document.createElement('button');
  playBtn.type = 'button';
  playBtn.className = 'sotd-hud-play-btn';
  playBtn.innerHTML = `<span class="sotd-hud-play-dot"></span><span class="sotd-hud-play-text">PLAY MAP (WASD)</span>`;
  const playBtnText = playBtn.querySelector('.sotd-hud-play-text');

  playBtn.addEventListener('click', () => {
    playBtn.blur();
    if (typeof onTogglePlay === 'function') {
      onTogglePlay();
    }
  });

  const radarWrap = document.createElement('div');
  radarWrap.className = 'sotd-hud-radar-wrap';
  radarWrap.title = 'Click a biome quadrant or Chicago Loop to focus camera';

  const radarCanvas = document.createElement('canvas');
  radarCanvas.className = 'sotd-hud-radar-canvas';
  const dpr = Math.min(window.devicePixelRatio || 1, 2);
  radarCanvas.width = RADAR_SIZE * dpr;
  radarCanvas.height = RADAR_SIZE * dpr;
  const ctx = radarCanvas.getContext('2d');

  const radarTip = document.createElement('div');
  radarTip.className = 'sotd-hud-radar-tip';

  radarWrap.appendChild(radarCanvas);
  radarWrap.appendChild(radarTip);

  dock.appendChild(playBtn);
  dock.appendChild(radarWrap);

  // Bottom-center Play Mode HUD bar
  const playbar = document.createElement('div');
  playbar.className = 'sotd-hud-playbar';

  const statusRow = document.createElement('div');
  statusRow.className = 'sotd-hud-status-row';

  const zoneBadge = document.createElement('button');
  zoneBadge.type = 'button';
  zoneBadge.className = 'sotd-hud-zone-badge';
  zoneBadge.innerHTML = `<span class="sotd-hud-zone-dot"></span><span class="sotd-hud-zone-name">Chicago Loop</span>`;
  const zoneDotEl = zoneBadge.querySelector('.sotd-hud-zone-dot');
  const zoneNameEl = zoneBadge.querySelector('.sotd-hud-zone-name');

  const div1 = document.createElement('div');
  div1.className = 'sotd-hud-divider';

  const weaponBox = document.createElement('div');
  weaponBox.className = 'sotd-hud-weapon';
  weaponBox.innerHTML = `
    <span class="sotd-hud-label">Equipped Weapon</span>
    <span class="sotd-hud-weapon-name">Pulse Sidearm</span>
  `;
  const weaponNameEl = weaponBox.querySelector('.sotd-hud-weapon-name');

  const div2 = document.createElement('div');
  div2.className = 'sotd-hud-divider';

  const dashBox = document.createElement('div');
  dashBox.className = 'sotd-hud-dash';
  dashBox.innerHTML = `
    <div class="sotd-hud-dash-head">
      <span class="sotd-hud-label">Dash</span>
      <span class="sotd-hud-dash-state">READY</span>
    </div>
    <div class="sotd-hud-dash-track">
      <div class="sotd-hud-dash-fill"></div>
    </div>
  `;
  const dashStateEl = dashBox.querySelector('.sotd-hud-dash-state');
  const dashFillEl = dashBox.querySelector('.sotd-hud-dash-fill');

  statusRow.appendChild(zoneBadge);
  statusRow.appendChild(div1);
  statusRow.appendChild(weaponBox);
  statusRow.appendChild(div2);
  statusRow.appendChild(dashBox);

  const controlsHint = document.createElement('div');
  controlsHint.className = 'sotd-hud-controls';
  controlsHint.innerHTML = `<kbd>WASD</kbd> move · <kbd>Space</kbd> dash · <kbd>E / Click</kbd> pulse`;

  playbar.appendChild(statusRow);
  playbar.appendChild(controlsHint);

  root.appendChild(dock);
  root.appendChild(playbar);
  host.appendChild(root);
  // The esports button can wrap onto a second header row. Keep the play
  // controls below the actual header rather than over its click targets.
  const topbar = document.querySelector('.topbar');
  if (topbar) {
    const placeDock = () => { dock.style.top = `${Math.ceil(topbar.getBoundingClientRect().bottom) + 10}px`; };
    placeDock();
    new ResizeObserver(placeDock).observe(topbar);
  }

  // Interactive radar state
  let hoveredZoneId = null;
  let currentZoneId = 'loop';
  let observedMaxDashCd = 1.5;
  let lastPlaying = null;
  let lastZoneKey = '';
  let lastWeaponText = '';

  function getZoneFromRadarEvent(ev) {
    const rect = radarCanvas.getBoundingClientRect();
    const cx = rect.width * 0.5;
    const cy = rect.height * 0.5;
    const dx = ev.clientX - rect.left - cx;
    const dy = ev.clientY - rect.top - cy;
    const maxR = Math.min(cx, cy) - 2;
    const dist = Math.hypot(dx, dy);
    if (dist > maxR) return null;

    const worldX = (dx / maxR) * WORLD_RADIUS;
    const worldZ = (dy / maxR) * WORLD_RADIUS;
    return resolveZoneFromPos(worldX, worldZ);
  }

  radarCanvas.addEventListener('mousemove', (ev) => {
    const zId = getZoneFromRadarEvent(ev);
    hoveredZoneId = zId;
    if (zId && ZONE_META[zId]) {
      radarTip.textContent = ZONE_META[zId].name;
      radarTip.style.borderColor = ZONE_META[zId].color;
      radarTip.classList.add('visible');
    } else {
      radarTip.classList.remove('visible');
    }
  });

  radarCanvas.addEventListener('mouseleave', () => {
    hoveredZoneId = null;
    radarTip.classList.remove('visible');
  });

  radarCanvas.addEventListener('click', (ev) => {
    const zId = getZoneFromRadarEvent(ev);
    if (zId && typeof onSelectZone === 'function') {
      onSelectZone(zId);
    }
  });

  zoneBadge.addEventListener('click', () => {
    zoneBadge.blur();
    if (currentZoneId && typeof onSelectZone === 'function') {
      onSelectZone(currentZoneId);
    }
  });

  function drawRadar(state, spawnPoints) {
    const now = performance.now() * 0.001;
    const half = RADAR_SIZE * 0.5;
    const outerR = half - 3;
    const scale = outerR / WORLD_RADIUS;
    const loopR = LOOP_RADIUS * scale;
    const moatR = MOAT_OUTER_RADIUS * scale;

    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, RADAR_SIZE, RADAR_SIZE);

    ctx.save();
    ctx.beginPath();
    ctx.arc(half, half, outerR, 0, Math.PI * 2);
    ctx.clip();

    // Base radar backdrop
    const bgGrad = ctx.createRadialGradient(half, half, 4, half, half, outerR);
    bgGrad.addColorStop(0, '#0f1b33');
    bgGrad.addColorStop(1, '#070d1a');
    ctx.fillStyle = bgGrad;
    ctx.fillRect(0, 0, RADAR_SIZE, RADAR_SIZE);

    // 4 colored biome quadrants outside the river moat
    for (let i = 0; i < QUADRANTS.length; i++) {
      const q = QUADRANTS[i];
      const meta = ZONE_META[q.id];
      const isHovered = hoveredZoneId === q.id;
      const isCurrent = currentZoneId === q.id;

      ctx.beginPath();
      ctx.arc(half, half, outerR, q.start, q.end, false);
      ctx.arc(half, half, moatR, q.end, q.start, true);
      ctx.closePath();
      ctx.fillStyle = isHovered ? meta.hoverFill : meta.fill;
      ctx.fill();

      if (isCurrent || isHovered) {
        ctx.strokeStyle = meta.color;
        ctx.lineWidth = isHovered ? 1.5 : 1;
        ctx.globalAlpha = isHovered ? 0.85 : 0.45;
        ctx.stroke();
        ctx.globalAlpha = 1;
      }
    }

    // Subtle radar range rings & 45-degree quadrant dividers
    ctx.strokeStyle = 'rgba(148, 179, 255, 0.14)';
    ctx.lineWidth = 0.75;
    [outerR * 0.62, outerR * 0.88].forEach((r) => {
      ctx.beginPath();
      ctx.arc(half, half, r, 0, Math.PI * 2);
      ctx.stroke();
    });

    for (let i = 0; i < 4; i++) {
      const a = Math.PI * 0.25 + i * (Math.PI * 0.5);
      ctx.beginPath();
      ctx.moveTo(half + Math.cos(a) * moatR, half + Math.sin(a) * moatR);
      ctx.lineTo(half + Math.cos(a) * outerR, half + Math.sin(a) * outerR);
      ctx.stroke();
    }

    // Subtle rotating radar sweep cone
    const sweepAngle = (now * 0.9) % (Math.PI * 2);
    ctx.save();
    ctx.translate(half, half);
    ctx.rotate(sweepAngle);
    const sweepGrad = ctx.createLinearGradient(0, 0, outerR, 0);
    sweepGrad.addColorStop(0, 'rgba(56, 189, 248, 0.0)');
    sweepGrad.addColorStop(1, 'rgba(56, 189, 248, 0.13)');
    ctx.beginPath();
    ctx.moveTo(0, 0);
    ctx.arc(0, 0, outerR, -0.35, 0);
    ctx.closePath();
    ctx.fillStyle = sweepGrad;
    ctx.fill();
    ctx.restore();

    // River moat ring
    ctx.beginPath();
    ctx.arc(half, half, moatR, 0, Math.PI * 2);
    ctx.fillStyle = 'rgba(14, 58, 92, 0.92)';
    ctx.fill();
    ctx.strokeStyle = 'rgba(56, 189, 248, 0.42)';
    ctx.lineWidth = 1;
    ctx.stroke();

    // Central Chicago Loop island + elevated "L" ring
    const loopHovered = hoveredZoneId === 'loop';
    ctx.beginPath();
    ctx.arc(half, half, loopR, 0, Math.PI * 2);
    ctx.fillStyle = loopHovered ? 'rgba(56, 189, 248, 0.42)' : 'rgba(30, 58, 95, 0.92)';
    ctx.fill();
    ctx.strokeStyle = '#38bdf8';
    ctx.lineWidth = loopHovered || currentZoneId === 'loop' ? 1.8 : 1.25;
    ctx.stroke();

    // Inner "L" rail ring
    ctx.beginPath();
    ctx.arc(half, half, loopR * 0.62, 0, Math.PI * 2);
    ctx.strokeStyle = 'rgba(125, 211, 252, 0.55)';
    ctx.lineWidth = 0.9;
    ctx.setLineDash([2.5, 2]);
    ctx.stroke();
    ctx.setLineDash([]);

    // 4 fortified bridges (N, S, E, W)
    const bridgeInner = loopR - 1.2;
    const bridgeOuter = moatR + 1.8;
    const bridgeAngles = [0, Math.PI * 0.5, Math.PI, -Math.PI * 0.5];
    for (let i = 0; i < bridgeAngles.length; i++) {
      ctx.save();
      ctx.translate(half, half);
      ctx.rotate(bridgeAngles[i]);
      ctx.fillStyle = '#cbd5e1';
      ctx.fillRect(bridgeInner, -1.9, bridgeOuter - bridgeInner, 3.8);
      ctx.strokeStyle = '#38bdf8';
      ctx.lineWidth = 0.85;
      ctx.strokeRect(bridgeInner, -1.9, bridgeOuter - bridgeInner, 3.8);
      ctx.restore();
    }

    // Glowing power-weapon dots
    if (Array.isArray(spawnPoints)) {
      const pulse = 0.78 + 0.22 * Math.sin(now * 4.2);
      for (let i = 0; i < spawnPoints.length; i++) {
        const sp = spawnPoints[i];
        const p = extractSpawnPos(sp);
        if (!p) continue;
        const sx = half + p.x * scale;
        const sy = half + p.z * scale;
        const color = sp.tierColor || sp.color || '#f43f5e';
        const isUnavailable =
          sp.collected === true ||
          sp.pickedUp === true ||
          sp.available === false ||
          (typeof sp.respawnTimer === 'number' && sp.respawnTimer > 0);

        if (isUnavailable) {
          ctx.beginPath();
          ctx.arc(sx, sy, 2.0, 0, Math.PI * 2);
          ctx.strokeStyle = color;
          ctx.globalAlpha = 0.4;
          ctx.lineWidth = 1;
          ctx.stroke();
          ctx.globalAlpha = 1;
        } else {
          ctx.beginPath();
          ctx.arc(sx, sy, 4.4 * pulse, 0, Math.PI * 2);
          ctx.fillStyle = color;
          ctx.globalAlpha = 0.28;
          ctx.fill();

          ctx.beginPath();
          ctx.arc(sx, sy, 2.2, 0, Math.PI * 2);
          ctx.fillStyle = color;
          ctx.globalAlpha = 1;
          ctx.fill();

          ctx.beginPath();
          ctx.arc(sx, sy, 0.9, 0, Math.PI * 2);
          ctx.fillStyle = '#ffffff';
          ctx.fill();
        }
      }
    }

    // Cardinal micro-labels (N / E / S / W)
    ctx.font = '700 8px -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif';
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillStyle = 'rgba(226, 232, 240, 0.78)';
    ctx.fillText('N', half, 8.5);
    ctx.fillText('S', half, RADAR_SIZE - 8.5);
    ctx.fillText('W', 8.5, half);
    ctx.fillText('E', RADAR_SIZE - 8.5, half);

    // Live player arrow
    const playerPos = extractPos(state);
    if (playerPos) {
      let px = playerPos.x * scale;
      let py = playerPos.z * scale;
      const dist = Math.hypot(px, py);
      const maxDotR = outerR - 5;
      if (dist > maxDotR) {
        px = (px / dist) * maxDotR;
        py = (py / dist) * maxDotR;
      }
      const rx = half + px;
      const ry = half + py;
      const heading = extractCanvasHeading(state);

      // Optional pulse ring feedback
      if (state && (state.pulseActive || state.pulsing || (typeof state.pulseTimer === 'number' && state.pulseTimer > 0))) {
        const ringR = 5 + ((now * 26) % 14);
        ctx.beginPath();
        ctx.arc(rx, ry, ringR, 0, Math.PI * 2);
        ctx.strokeStyle = 'rgba(56, 189, 248, 0.65)';
        ctx.lineWidth = 1.4;
        ctx.stroke();
      }

      ctx.save();
      ctx.translate(rx, ry);
      ctx.rotate(heading);

      // Soft heading cone
      const coneGrad = ctx.createRadialGradient(0, 0, 1, 0, 0, 15);
      coneGrad.addColorStop(0, 'rgba(255, 255, 255, 0.34)');
      coneGrad.addColorStop(1, 'rgba(56, 189, 248, 0)');
      ctx.beginPath();
      ctx.moveTo(0, 0);
      ctx.arc(0, 0, 15, -0.45, 0.45);
      ctx.closePath();
      ctx.fillStyle = coneGrad;
      ctx.fill();

      // Player directional arrow
      ctx.shadowColor = '#38bdf8';
      ctx.shadowBlur = 7;
      ctx.beginPath();
      ctx.moveTo(6.5, 0);
      ctx.lineTo(-4.5, -4.2);
      ctx.lineTo(-2.2, 0);
      ctx.lineTo(-4.5, 4.2);
      ctx.closePath();
      ctx.fillStyle = '#ffffff';
      ctx.fill();
      ctx.strokeStyle = '#0ea5e9';
      ctx.lineWidth = 1;
      ctx.stroke();
      ctx.restore();
    } else {
      // Idle Loop center beacon when no player coords yet
      ctx.beginPath();
      ctx.arc(half, half, 2.4, 0, Math.PI * 2);
      ctx.fillStyle = '#e0f2fe';
      ctx.fill();
    }

    ctx.restore();

    // Crisp outer bezel ring
    ctx.beginPath();
    ctx.arc(half, half, outerR, 0, Math.PI * 2);
    ctx.strokeStyle = 'rgba(148, 179, 255, 0.35)';
    ctx.lineWidth = 1.25;
    ctx.stroke();
  }

  function update(state = {}, spawnPoints = []) {
    const safeState = state || {};
    const isPlaying = Boolean(
      safeState.playing ??
      safeState.isPlaying ??
      safeState.active ??
      safeState.playMode ??
      false
    );

    if (isPlaying !== lastPlaying) {
      lastPlaying = isPlaying;
      playBtn.classList.toggle('is-playing', isPlaying);
      playBtnText.textContent = isPlaying ? 'EXIT PLAY MODE' : 'PLAY MAP (WASD)';
      playbar.classList.toggle('visible', isPlaying);
    }

    // Resolve active zone
    const pos = extractPos(safeState);
    let zoneObj = null;
    const rawZone = safeState.zone ?? safeState.zoneId ?? safeState.currentZone ?? safeState.biome;
    if (typeof rawZone === 'string' && ZONE_META[rawZone]) {
      zoneObj = ZONE_META[rawZone];
    } else if (rawZone && typeof rawZone === 'object') {
      const zId = rawZone.id || (pos ? resolveZoneFromPos(pos.x, pos.z) : 'loop');
      const base = ZONE_META[zId] || ZONE_META.loop;
      zoneObj = {
        id: zId,
        name: rawZone.name || base.name,
        color: rawZone.color || base.color
      };
    } else if (pos) {
      const zId = resolveZoneFromPos(pos.x, pos.z);
      zoneObj = ZONE_META[zId] || ZONE_META.loop;
    } else {
      zoneObj = ZONE_META.loop;
    }

    currentZoneId = zoneObj.id;
    const zoneKey = `${zoneObj.id}|${zoneObj.name}|${zoneObj.color}`;
    if (zoneKey !== lastZoneKey) {
      lastZoneKey = zoneKey;
      zoneNameEl.textContent = zoneObj.name;
      zoneDotEl.style.background = zoneObj.color;
      zoneDotEl.style.boxShadow = `0 0 9px ${zoneObj.color}`;
      zoneBadge.style.borderColor = `${zoneObj.color}88`;
    }

    // Equipped weapon
    const rawWeapon = safeState.weapon ?? safeState.equippedWeapon ?? safeState.weaponName;
    let weaponLabel = 'Pulse Sidearm';
    if (typeof rawWeapon === 'string' && rawWeapon.trim()) {
      weaponLabel = rawWeapon.trim();
    } else if (rawWeapon && typeof rawWeapon === 'object') {
      weaponLabel = rawWeapon.name || rawWeapon.weapon || weaponLabel;
    }
    if (weaponLabel !== lastWeaponText) {
      lastWeaponText = weaponLabel;
      weaponNameEl.textContent = weaponLabel;
      weaponNameEl.title = weaponLabel;
    }

    // Dash cooldown bar (0 = empty/just dashed, 1 = ready)
    let dashFill = 1;
    if (typeof safeState.dashCharge === 'number') {
      dashFill = clamp(safeState.dashCharge, 0, 1);
    } else if (typeof safeState.dashProgress === 'number') {
      dashFill = clamp(safeState.dashProgress, 0, 1);
    } else if (typeof safeState.dashFill === 'number') {
      dashFill = clamp(safeState.dashFill, 0, 1);
    } else if (typeof safeState.dashCooldown === 'number') {
      if (safeState.dashCooldown <= 0.001) {
        dashFill = 1;
      } else {
        const explicitMax = safeState.dashCooldownMax || safeState.dashMaxCooldown;
        if (typeof explicitMax === 'number' && explicitMax > 0) {
          dashFill = clamp(1 - safeState.dashCooldown / explicitMax, 0, 1);
        } else {
          if (safeState.dashCooldown > observedMaxDashCd) {
            observedMaxDashCd = safeState.dashCooldown;
          }
          dashFill = clamp(1 - safeState.dashCooldown / observedMaxDashCd, 0, 1);
        }
      }
    } else if (typeof safeState.dashReady === 'boolean') {
      dashFill = safeState.dashReady ? 1 : 0;
    }

    const dashReady = dashFill >= 0.99;
    dashFillEl.style.width = `${Math.round(dashFill * 100)}%`;
    dashFillEl.classList.toggle('recharging', !dashReady);
    dashStateEl.classList.toggle('recharging', !dashReady);
    dashStateEl.textContent = dashReady ? 'READY' : `${Math.round(dashFill * 100)}%`;

    drawRadar(safeState, spawnPoints);
  }

  // Initial render so the radar minimap is immediately crisp before first update()
  update({ playing: false }, []);

  return { update };
}
