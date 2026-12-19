// Esports Competitive Mode & Shared Team Code Squad Lobby UI
// Zero imports. Standalone ES module.

const STYLE_ID = 'sotd-esports-lobby-styles';
const STORAGE_KEY_ESPORTS = 'sotd_esports_mode';
const STORAGE_KEY_TEAM = 'sotd_team_code';
const STORAGE_KEY_CALLSIGN = 'sotd_player_callsign';
const HUMAN_BADGE_COLOR = '#ef4444';

const CODE_PREFIXES = ['LOOP', 'APEX', 'SNOW', 'DUNE', 'WILD', 'RADS', 'HALO', 'NOVA', 'VEXX', 'IRON'];

const TOURNAMENT_WEAPON_TIMERS = Object.freeze({
  powerWeaponSec: 90,
  heavyAmmoSec: 60,
  overshieldSec: 120
});

function sanitizeTeamCode(raw) {
  if (typeof raw !== 'string') return '';
  return raw
    .toUpperCase()
    .replace(/[^A-Z0-9-]/g, '')
    .replace(/-{2,}/g, '-')
    .replace(/^-+|-+$/g, '')
    .slice(0, 12);
}

function generateTeamCode() {
  const prefix = CODE_PREFIXES[Math.floor(Math.random() * CODE_PREFIXES.length)];
  const num = String(Math.floor(Math.random() * 90) + 10);
  return `${prefix}-${num}`;
}

function formatClock(totalSeconds) {
  const sec = Math.max(0, Math.floor(Number(totalSeconds) || 0));
  const mins = Math.floor(sec / 60);
  const rem = sec % 60;
  return `${String(mins).padStart(2, '0')}:${String(rem).padStart(2, '0')}`;
}

function safeStorageGet(key) {
  try {
    return window.localStorage.getItem(key);
  } catch (_) {
    return null;
  }
}

function safeStorageSet(key, value) {
  try {
    if (value === null || value === undefined || value === '') {
      window.localStorage.removeItem(key);
    } else {
      window.localStorage.setItem(key, String(value));
    }
  } catch (_) {
    // Ignore storage errors in restricted contexts
  }
}

function getOrCreateLocalPeerId() {
  const existing = safeStorageGet(STORAGE_KEY_CALLSIGN);
  if (existing) return existing;
  const tag = `RUNNER-${String(Math.floor(Math.random() * 900) + 100)}`;
  safeStorageSet(STORAGE_KEY_CALLSIGN, tag);
  return tag;
}

function buildShareUrl(teamCode, esportsMode) {
  try {
    const url = new URL(window.location.href);
    if (teamCode) {
      url.searchParams.set('team', teamCode);
    } else {
      url.searchParams.delete('team');
    }
    if (esportsMode) {
      url.searchParams.set('esports', '1');
    } else {
      url.searchParams.delete('esports');
    }
    return url.toString();
  } catch (_) {
    const params = [];
    if (teamCode) params.push(`team=${encodeURIComponent(teamCode)}`);
    if (esportsMode) params.push('esports=1');
    return params.length ? `?${params.join('&')}` : '';
  }
}

function syncBrowserUrl(teamCode, esportsMode) {
  try {
    if (!window.history || typeof window.history.replaceState !== 'function') return;
    const url = new URL(window.location.href);
    if (teamCode) {
      url.searchParams.set('team', teamCode);
    } else {
      url.searchParams.delete('team');
    }
    if (esportsMode) {
      url.searchParams.set('esports', '1');
    } else {
      url.searchParams.delete('esports');
    }
    window.history.replaceState(null, '', url.toString());
  } catch (_) {
    // Ignore in file:// or sandboxed origins
  }
}

function copyTextToClipboard(text) {
  if (navigator.clipboard && typeof navigator.clipboard.writeText === 'function') {
    return navigator.clipboard.writeText(text).then(
      () => true,
      () => fallbackCopyText(text)
    );
  }
  return Promise.resolve(fallbackCopyText(text));
}

function fallbackCopyText(text) {
  try {
    const ta = document.createElement('textarea');
    ta.value = text;
    ta.setAttribute('readonly', '');
    ta.style.position = 'fixed';
    ta.style.opacity = '0';
    ta.style.pointerEvents = 'none';
    document.body.appendChild(ta);
    ta.select();
    const ok = document.execCommand('copy');
    document.body.removeChild(ta);
    return Boolean(ok);
  } catch (_) {
    return false;
  }
}

function injectStyles() {
  if (document.getElementById(STYLE_ID)) return;
  const style = document.createElement('style');
  style.id = STYLE_ID;
  style.textContent = `
    /* Top-bar trigger button */
    .sotd-esp-trigger-wrap {
      position: fixed;
      top: 14px;
      left: 14px;
      z-index: 45;
      pointer-events: auto;
    }

    .sotd-esp-trigger {
      display: inline-flex;
      align-items: center;
      gap: 8px;
      padding: 8px 13px;
      border-radius: 12px;
      border: 1px solid rgba(148, 179, 255, 0.24);
      background: rgba(11, 17, 30, 0.86);
      color: #e8eefc;
      font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, Inter, sans-serif;
      font-size: 11.5px;
      font-weight: 700;
      letter-spacing: 0.08em;
      text-transform: uppercase;
      cursor: pointer;
      backdrop-filter: blur(12px);
      -webkit-backdrop-filter: blur(12px);
      box-shadow: 0 8px 24px rgba(0, 0, 0, 0.36), inset 0 1px 0 rgba(255, 255, 255, 0.08);
      transition: transform 0.16s ease, border-color 0.18s ease, box-shadow 0.18s ease, background 0.18s ease;
      user-select: none;
    }

    .sotd-esp-trigger:hover {
      transform: translateY(-1px);
      border-color: rgba(56, 189, 248, 0.6);
      background: rgba(15, 23, 42, 0.94);
      box-shadow: 0 10px 28px rgba(56, 189, 248, 0.2), inset 0 1px 0 rgba(255, 255, 255, 0.14);
    }

    .sotd-esp-trigger:active {
      transform: translateY(0);
    }

    .sotd-esp-trigger.is-esports-on {
      border-color: rgba(239, 68, 68, 0.62);
      background: linear-gradient(135deg, rgba(127, 29, 29, 0.52), rgba(11, 17, 30, 0.92));
      box-shadow: 0 8px 24px rgba(239, 68, 68, 0.24), inset 0 1px 0 rgba(255, 255, 255, 0.12);
    }

    .sotd-esp-trigger-dot {
      width: 8px;
      height: 8px;
      border-radius: 50%;
      background: #38bdf8;
      box-shadow: 0 0 10px #38bdf8;
      flex-shrink: 0;
    }

    .sotd-esp-trigger.is-esports-on .sotd-esp-trigger-dot {
      background: #ef4444;
      box-shadow: 0 0 12px #ef4444;
      animation: sotd-esp-pulse 1.4s ease-in-out infinite;
    }

    .sotd-esp-trigger-chip {
      padding: 2px 7px;
      border-radius: 999px;
      font-size: 10px;
      font-weight: 800;
      letter-spacing: 0.06em;
      background: rgba(239, 68, 68, 0.18);
      border: 1px solid rgba(239, 68, 68, 0.48);
      color: #fca5a5;
    }

    .sotd-esp-trigger-chip.is-empty {
      display: none;
    }

    /* Live Esports HUD Badge (top-center when Esports Mode is ON) */
    .sotd-esp-hud {
      position: fixed;
      top: 14px;
      left: 50%;
      transform: translateX(-50%);
      z-index: 38;
      display: none;
      align-items: center;
      gap: 10px;
      padding: 7px 14px;
      border-radius: 999px;
      background: rgba(9, 14, 26, 0.88);
      border: 1px solid rgba(239, 68, 68, 0.45);
      backdrop-filter: blur(14px);
      -webkit-backdrop-filter: blur(14px);
      box-shadow: 0 12px 32px rgba(0, 0, 0, 0.48), 0 0 20px rgba(239, 68, 68, 0.14);
      font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, Inter, sans-serif;
      color: #e8eefc;
      pointer-events: auto;
      cursor: pointer;
      user-select: none;
      transition: border-color 0.18s ease, transform 0.18s ease;
    }

    .sotd-esp-hud:hover {
      border-color: rgba(239, 68, 68, 0.8);
    }

    .sotd-esp-hud.is-visible {
      display: inline-flex;
    }

    .sotd-esp-hud-live {
      display: inline-flex;
      align-items: center;
      gap: 6px;
      font-size: 10px;
      font-weight: 800;
      letter-spacing: 0.1em;
      text-transform: uppercase;
      color: #fca5a5;
    }

    .sotd-esp-hud-live-dot {
      width: 7px;
      height: 7px;
      border-radius: 50%;
      background: #ef4444;
      box-shadow: 0 0 10px #ef4444;
      animation: sotd-esp-pulse 1.2s ease-in-out infinite;
    }

    .sotd-esp-hud-sep {
      width: 1px;
      height: 14px;
      background: rgba(148, 179, 255, 0.22);
    }

    .sotd-esp-hud-clock {
      font-variant-numeric: tabular-nums;
      font-size: 13px;
      font-weight: 800;
      letter-spacing: 0.06em;
      color: #f8fafc;
    }

    .sotd-esp-hud-stat {
      display: inline-flex;
      align-items: baseline;
      gap: 4px;
      font-size: 11px;
      color: #93a4c6;
    }

    .sotd-esp-hud-stat strong {
      font-variant-numeric: tabular-nums;
      font-size: 12.5px;
      font-weight: 800;
      color: #38bdf8;
    }

    .sotd-esp-hud-stat.is-obj strong {
      color: #4ade80;
    }

    .sotd-esp-hud-team {
      padding: 2px 7px;
      border-radius: 999px;
      background: rgba(239, 68, 68, 0.16);
      border: 1px solid rgba(239, 68, 68, 0.45);
      color: #fecaca;
      font-size: 10px;
      font-weight: 800;
      letter-spacing: 0.08em;
    }

    /* Glassmorphic Modal Backdrop & Panel */
    .sotd-esp-backdrop {
      position: fixed;
      inset: 0;
      z-index: 90;
      display: none;
      align-items: center;
      justify-content: center;
      padding: 18px;
      background: rgba(4, 8, 18, 0.66);
      backdrop-filter: blur(8px);
      -webkit-backdrop-filter: blur(8px);
      font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, Inter, sans-serif;
      color: #e8eefc;
    }

    .sotd-esp-backdrop.is-open {
      display: flex;
      animation: sotd-esp-fadein 0.16s ease-out;
    }

    .sotd-esp-modal {
      width: 100%;
      max-width: 520px;
      max-height: calc(100vh - 36px);
      display: flex;
      flex-direction: column;
      border-radius: 18px;
      background: linear-gradient(165deg, rgba(13, 21, 38, 0.94), rgba(8, 13, 25, 0.96));
      border: 1px solid rgba(148, 179, 255, 0.24);
      box-shadow: 0 28px 80px rgba(0, 0, 0, 0.72), 0 0 0 1px rgba(56, 189, 248, 0.08) inset;
      overflow: hidden;
    }

    .sotd-esp-header {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 12px;
      padding: 16px 18px 14px;
      border-bottom: 1px solid rgba(148, 179, 255, 0.16);
      background: rgba(255, 255, 255, 0.02);
    }

    .sotd-esp-title-group {
      display: flex;
      flex-direction: column;
      gap: 3px;
    }

    .sotd-esp-eyebrow {
      display: inline-flex;
      align-items: center;
      gap: 6px;
      font-size: 10px;
      font-weight: 800;
      letter-spacing: 0.12em;
      text-transform: uppercase;
      color: #38bdf8;
    }

    .sotd-esp-title {
      font-size: 16px;
      font-weight: 800;
      letter-spacing: 0.02em;
      color: #f8fafc;
      margin: 0;
    }

    .sotd-esp-close {
      width: 32px;
      height: 32px;
      border-radius: 10px;
      border: 1px solid rgba(148, 179, 255, 0.2);
      background: rgba(255, 255, 255, 0.04);
      color: #cbd5e1;
      font-size: 18px;
      line-height: 1;
      cursor: pointer;
      display: inline-flex;
      align-items: center;
      justify-content: center;
      transition: background 0.15s ease, color 0.15s ease, border-color 0.15s ease;
    }

    .sotd-esp-close:hover {
      background: rgba(239, 68, 68, 0.18);
      border-color: rgba(239, 68, 68, 0.5);
      color: #fff;
    }

    .sotd-esp-body {
      padding: 16px 18px 18px;
      overflow-y: auto;
      display: flex;
      flex-direction: column;
      gap: 14px;
    }

    .sotd-esp-card {
      border-radius: 14px;
      padding: 14px;
      background: rgba(15, 23, 42, 0.62);
      border: 1px solid rgba(148, 179, 255, 0.16);
      display: flex;
      flex-direction: column;
      gap: 10px;
    }

    .sotd-esp-card.is-active {
      border-color: rgba(239, 68, 68, 0.45);
      background: linear-gradient(145deg, rgba(69, 10, 10, 0.28), rgba(15, 23, 42, 0.7));
    }

    .sotd-esp-row {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 12px;
    }

    .sotd-esp-section-label {
      font-size: 11px;
      font-weight: 800;
      letter-spacing: 0.1em;
      text-transform: uppercase;
      color: #93a4c6;
    }

    .sotd-esp-mode-title {
      font-size: 14px;
      font-weight: 700;
      color: #f8fafc;
    }

    .sotd-esp-mode-sub {
      font-size: 11.5px;
      color: #93a4c6;
      margin-top: 2px;
      line-height: 1.4;
    }

    /* Switch toggle */
    .sotd-esp-switch {
      position: relative;
      width: 52px;
      height: 28px;
      border-radius: 999px;
      border: 1px solid rgba(148, 179, 255, 0.3);
      background: rgba(30, 41, 59, 0.9);
      cursor: pointer;
      flex-shrink: 0;
      transition: background 0.18s ease, border-color 0.18s ease, box-shadow 0.18s ease;
      padding: 0;
    }

    .sotd-esp-switch::after {
      content: '';
      position: absolute;
      top: 3px;
      left: 3px;
      width: 20px;
      height: 20px;
      border-radius: 50%;
      background: #cbd5e1;
      box-shadow: 0 2px 6px rgba(0, 0, 0, 0.4);
      transition: transform 0.18s ease, background 0.18s ease;
    }

    .sotd-esp-switch.is-on {
      background: rgba(239, 68, 68, 0.85);
      border-color: rgba(252, 165, 165, 0.7);
      box-shadow: 0 0 18px rgba(239, 68, 68, 0.35);
    }

    .sotd-esp-switch.is-on::after {
      transform: translateX(24px);
      background: #ffffff;
    }

    /* Ruleset grid */
    .sotd-esp-rules {
      display: grid;
      grid-template-columns: repeat(2, minmax(0, 1fr));
      gap: 7px;
    }

    .sotd-esp-rule {
      display: flex;
      align-items: center;
      gap: 7px;
      padding: 7px 9px;
      border-radius: 9px;
      background: rgba(7, 11, 20, 0.56);
      border: 1px solid rgba(148, 179, 255, 0.12);
      font-size: 11px;
      color: #93a4c6;
      transition: border-color 0.18s ease, color 0.18s ease;
    }

    .sotd-esp-rule.is-enabled {
      border-color: rgba(56, 189, 248, 0.35);
      color: #e2e8f0;
    }

    .sotd-esp-rule-dot {
      width: 6px;
      height: 6px;
      border-radius: 50%;
      background: #475569;
      flex-shrink: 0;
    }

    .sotd-esp-rule.is-enabled .sotd-esp-rule-dot {
      background: #4ade80;
      box-shadow: 0 0 8px #4ade80;
    }

    .sotd-esp-matchbar {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 10px;
      padding: 8px 10px;
      border-radius: 10px;
      background: rgba(7, 11, 20, 0.65);
      border: 1px solid rgba(148, 179, 255, 0.14);
      font-size: 11.5px;
      color: #93a4c6;
    }

    .sotd-esp-matchbar strong {
      font-variant-numeric: tabular-nums;
      color: #f8fafc;
      font-weight: 800;
    }

    /* Team code controls */
    .sotd-esp-input-row {
      display: flex;
      gap: 8px;
      align-items: stretch;
    }

    .sotd-esp-input {
      flex: 1;
      min-width: 0;
      padding: 10px 12px;
      border-radius: 10px;
      border: 1px solid rgba(148, 179, 255, 0.24);
      background: rgba(7, 11, 20, 0.85);
      color: #f8fafc;
      font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
      font-size: 14px;
      font-weight: 700;
      letter-spacing: 0.1em;
      text-transform: uppercase;
      outline: none;
      transition: border-color 0.16s ease, box-shadow 0.16s ease;
    }

    .sotd-esp-input::placeholder {
      color: #475569;
      letter-spacing: 0.08em;
    }

    .sotd-esp-input:focus {
      border-color: rgba(56, 189, 248, 0.72);
      box-shadow: 0 0 0 3px rgba(56, 189, 248, 0.15);
    }

    .sotd-esp-btn {
      padding: 9px 12px;
      border-radius: 10px;
      border: 1px solid rgba(148, 179, 255, 0.24);
      background: rgba(30, 41, 59, 0.72);
      color: #e2e8f0;
      font-size: 11.5px;
      font-weight: 700;
      letter-spacing: 0.04em;
      cursor: pointer;
      white-space: nowrap;
      transition: background 0.15s ease, border-color 0.15s ease, transform 0.12s ease;
    }

    .sotd-esp-btn:hover {
      background: rgba(51, 65, 85, 0.85);
      border-color: rgba(148, 179, 255, 0.45);
    }

    .sotd-esp-btn:active {
      transform: translateY(1px);
    }

    .sotd-esp-btn.is-primary {
      border-color: rgba(56, 189, 248, 0.65);
      background: linear-gradient(135deg, rgba(14, 116, 144, 0.9), rgba(2, 132, 199, 0.78));
      color: #f0f9ff;
      box-shadow: 0 6px 18px rgba(2, 132, 199, 0.28);
    }

    .sotd-esp-btn.is-primary:hover {
      border-color: rgba(125, 211, 252, 0.9);
      background: linear-gradient(135deg, rgba(14, 116, 144, 1), rgba(14, 165, 233, 0.9));
    }

    .sotd-esp-btn.is-success {
      border-color: rgba(74, 222, 128, 0.65);
      background: rgba(20, 83, 45, 0.75);
      color: #bbf7d0;
    }

    .sotd-esp-actions {
      display: flex;
      gap: 8px;
      flex-wrap: wrap;
    }

    .sotd-esp-actions .sotd-esp-btn {
      flex: 1;
      text-align: center;
    }

    .sotd-esp-status-note {
      font-size: 11px;
      color: #93a4c6;
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 8px;
    }

    .sotd-esp-status-note code {
      font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
      color: #7dd3fc;
      background: rgba(56, 189, 248, 0.1);
      padding: 2px 6px;
      border-radius: 6px;
      font-size: 10.5px;
    }

    /* Squad Roster */
    .sotd-esp-roster-list {
      display: flex;
      flex-direction: column;
      gap: 7px;
    }

    .sotd-esp-member {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 10px;
      padding: 9px 11px;
      border-radius: 11px;
      background: rgba(7, 11, 20, 0.72);
      border: 1px solid rgba(239, 68, 68, 0.28);
    }

    .sotd-esp-member-left {
      display: flex;
      align-items: center;
      gap: 10px;
      min-width: 0;
    }

    .sotd-esp-human-aura {
      width: 11px;
      height: 11px;
      border-radius: 50%;
      background: #ef4444;
      box-shadow: 0 0 0 3px rgba(239, 68, 68, 0.24), 0 0 12px #ef4444;
      flex-shrink: 0;
    }

    .sotd-esp-member-info {
      display: flex;
      flex-direction: column;
      min-width: 0;
    }

    .sotd-esp-member-name {
      font-size: 12.5px;
      font-weight: 700;
      color: #f8fafc;
      white-space: nowrap;
      overflow: hidden;
      text-overflow: ellipsis;
    }

    .sotd-esp-member-meta {
      font-size: 10.5px;
      color: #93a4c6;
    }

    .sotd-esp-member-right {
      display: flex;
      align-items: center;
      gap: 8px;
      flex-shrink: 0;
    }

    .sotd-esp-member-stats {
      font-variant-numeric: tabular-nums;
      font-size: 11px;
      color: #cbd5e1;
      font-weight: 600;
    }

    .sotd-esp-human-badge {
      display: inline-flex;
      align-items: center;
      gap: 5px;
      padding: 3px 8px;
      border-radius: 999px;
      background: rgba(239, 68, 68, 0.18);
      border: 1px solid #ef4444;
      color: #fecaca;
      font-size: 9.5px;
      font-weight: 800;
      letter-spacing: 0.08em;
      text-transform: uppercase;
    }

    .sotd-esp-human-badge-dot {
      width: 6px;
      height: 6px;
      border-radius: 50%;
      background: #ef4444;
      box-shadow: 0 0 8px #ef4444;
    }

    .sotd-esp-roster-empty {
      padding: 10px 12px;
      border-radius: 10px;
      border: 1px dashed rgba(148, 179, 255, 0.22);
      background: rgba(7, 11, 20, 0.42);
      font-size: 11.5px;
      color: #93a4c6;
      text-align: center;
      line-height: 1.45;
    }

    @keyframes sotd-esp-pulse {
      0%, 100% { opacity: 1; transform: scale(1); }
      50% { opacity: 0.55; transform: scale(0.84); }
    }

    @keyframes sotd-esp-fadein {
      from { opacity: 0; }
      to { opacity: 1; }
    }

    @media (max-width: 560px) {
      .sotd-esp-rules {
        grid-template-columns: 1fr;
      }
      .sotd-esp-input-row {
        flex-direction: column;
      }
      .sotd-esp-hud {
        max-width: calc(100vw - 24px);
        flex-wrap: wrap;
        justify-content: center;
        border-radius: 14px;
      }
    }
  `;
  document.head.appendChild(style);
}

function readInitialConfig() {
  const storedEsports = safeStorageGet(STORAGE_KEY_ESPORTS);
  const storedTeam = sanitizeTeamCode(safeStorageGet(STORAGE_KEY_TEAM) || '');

  let esportsMode = storedEsports === '1' || storedEsports === 'true';
  let teamCode = storedTeam;

  try {
    const params = new URLSearchParams(window.location.search || '');
    if (params.has('team')) {
      const urlTeam = sanitizeTeamCode(params.get('team') || '');
      teamCode = urlTeam;
      safeStorageSet(STORAGE_KEY_TEAM, teamCode);
    }
    if (params.has('esports')) {
      const rawEsports = (params.get('esports') || '').toLowerCase();
      esportsMode = rawEsports === '1' || rawEsports === 'true' || rawEsports === 'on';
      safeStorageSet(STORAGE_KEY_ESPORTS, esportsMode ? '1' : '0');
    }
  } catch (_) {
    // Ignore URL parsing errors
  }

  return { esportsMode, teamCode };
}

export function createEsportsLobby(containerEl, onConfigChange) {
  injectStyles();

  const rootTarget = containerEl && containerEl.nodeType === 1 ? containerEl : document.body;
  const overlayHost = document.body || rootTarget;
  const localPeerId = getOrCreateLocalPeerId();
  const initial = readInitialConfig();

  const state = {
    isOpen: false,
    esportsMode: initial.esportsMode,
    teamCode: initial.teamCode,
    kills: 0,
    deaths: 0,
    objectives: 0,
    zone: 'Chicago Loop',
    weapon: '',
    matchSeconds: 0,
    externalClockSynced: false,
    nextPowerWeaponSec: TOURNAMENT_WEAPON_TIMERS.powerWeaponSec,
    externalRoster: null,
    peerRoster: new Map()
  };

  let clockInterval = null;
  let heartbeatInterval = null;
  let copyFeedbackTimer = null;
  let channel = null;

  // --- DOM Construction ---

  // 1. Top-bar Trigger Button
  const triggerBtn = document.createElement('button');
  triggerBtn.type = 'button';
  triggerBtn.className = 'sotd-esp-trigger';
  triggerBtn.setAttribute('aria-haspopup', 'dialog');
  triggerBtn.setAttribute('aria-expanded', 'false');

  const triggerDot = document.createElement('span');
  triggerDot.className = 'sotd-esp-trigger-dot';

  const triggerLabel = document.createElement('span');
  triggerLabel.textContent = 'ESPORTS · TEAM';

  const triggerChip = document.createElement('span');
  triggerChip.className = 'sotd-esp-trigger-chip is-empty';

  triggerBtn.appendChild(triggerDot);
  triggerBtn.appendChild(triggerLabel);
  triggerBtn.appendChild(triggerChip);

  if (rootTarget.classList && rootTarget.classList.contains('topbar')) {
    rootTarget.appendChild(triggerBtn);
  } else {
    const existingTopbar = rootTarget.querySelector ? rootTarget.querySelector('.topbar') : null;
    if (existingTopbar) {
      existingTopbar.appendChild(triggerBtn);
    } else {
      const wrap = document.createElement('div');
      wrap.className = 'sotd-esp-trigger-wrap';
      wrap.appendChild(triggerBtn);
      rootTarget.appendChild(wrap);
    }
  }

  // 2. Live Esports HUD Badge
  const hudBadge = document.createElement('div');
  hudBadge.className = 'sotd-esp-hud';
  hudBadge.title = 'Click to open Esports & Squad Lobby';

  const hudLive = document.createElement('span');
  hudLive.className = 'sotd-esp-hud-live';
  const hudLiveDot = document.createElement('span');
  hudLiveDot.className = 'sotd-esp-hud-live-dot';
  const hudLiveText = document.createElement('span');
  hudLiveText.textContent = 'ESPORTS';
  hudLive.appendChild(hudLiveDot);
  hudLive.appendChild(hudLiveText);

  const hudSep1 = document.createElement('span');
  hudSep1.className = 'sotd-esp-hud-sep';

  const hudClock = document.createElement('span');
  hudClock.className = 'sotd-esp-hud-clock';
  hudClock.textContent = '00:00';

  const hudSep2 = document.createElement('span');
  hudSep2.className = 'sotd-esp-hud-sep';

  const hudKillsWrap = document.createElement('span');
  hudKillsWrap.className = 'sotd-esp-hud-stat';
  const hudKillsVal = document.createElement('strong');
  hudKillsVal.textContent = '0';
  hudKillsWrap.appendChild(document.createTextNode('KILLS '));
  hudKillsWrap.appendChild(hudKillsVal);

  const hudObjWrap = document.createElement('span');
  hudObjWrap.className = 'sotd-esp-hud-stat is-obj';
  const hudObjVal = document.createElement('strong');
  hudObjVal.textContent = '0';
  hudObjWrap.appendChild(document.createTextNode('OBJ '));
  hudObjWrap.appendChild(hudObjVal);

  const hudTeamPill = document.createElement('span');
  hudTeamPill.className = 'sotd-esp-hud-team';
  hudTeamPill.style.display = 'none';

  hudBadge.appendChild(hudLive);
  hudBadge.appendChild(hudSep1);
  hudBadge.appendChild(hudClock);
  hudBadge.appendChild(hudSep2);
  hudBadge.appendChild(hudKillsWrap);
  hudBadge.appendChild(hudObjWrap);
  hudBadge.appendChild(hudTeamPill);
  overlayHost.appendChild(hudBadge);

  // 3. Glassmorphic Modal
  const backdrop = document.createElement('div');
  backdrop.className = 'sotd-esp-backdrop';
  backdrop.setAttribute('role', 'dialog');
  backdrop.setAttribute('aria-modal', 'true');
  backdrop.setAttribute('aria-hidden', 'true');

  const modal = document.createElement('div');
  modal.className = 'sotd-esp-modal';

  // Modal Header
  const header = document.createElement('div');
  header.className = 'sotd-esp-header';

  const titleGroup = document.createElement('div');
  titleGroup.className = 'sotd-esp-title-group';
  const eyebrow = document.createElement('span');
  eyebrow.className = 'sotd-esp-eyebrow';
  eyebrow.textContent = 'COMPETITIVE & SQUAD SYNC';
  const titleEl = document.createElement('h2');
  titleEl.className = 'sotd-esp-title';
  titleEl.textContent = 'Esports Mode & Team Lobby';
  titleGroup.appendChild(eyebrow);
  titleGroup.appendChild(titleEl);

  const closeBtn = document.createElement('button');
  closeBtn.type = 'button';
  closeBtn.className = 'sotd-esp-close';
  closeBtn.setAttribute('aria-label', 'Close Esports Lobby');
  closeBtn.textContent = '×';

  header.appendChild(titleGroup);
  header.appendChild(closeBtn);

  // Modal Body
  const body = document.createElement('div');
  body.className = 'sotd-esp-body';

  // Section 1: Esports Mode Card
  const esportsCard = document.createElement('div');
  esportsCard.className = 'sotd-esp-card';

  const esportsTopRow = document.createElement('div');
  esportsTopRow.className = 'sotd-esp-row';

  const esportsTextWrap = document.createElement('div');
  const esportsTitle = document.createElement('div');
  esportsTitle.className = 'sotd-esp-mode-title';
  esportsTitle.textContent = 'Esports Tournament Ruleset';
  const esportsSub = document.createElement('div');
  esportsSub.className = 'sotd-esp-mode-sub';
  esportsSub.textContent = 'Deterministic competitive match rules with live HUD telemetry.';
  esportsTextWrap.appendChild(esportsTitle);
  esportsTextWrap.appendChild(esportsSub);

  const esportsToggle = document.createElement('button');
  esportsToggle.type = 'button';
  esportsToggle.className = 'sotd-esp-switch';
  esportsToggle.setAttribute('role', 'switch');
  esportsToggle.setAttribute('aria-checked', 'false');
  esportsToggle.setAttribute('aria-label', 'Toggle Esports Mode');

  esportsTopRow.appendChild(esportsTextWrap);
  esportsTopRow.appendChild(esportsToggle);

  const rulesGrid = document.createElement('div');
  rulesGrid.className = 'sotd-esp-rules';

  const ruleDefs = [
    'Fixed Halo-style weapon timers (60s / 90s / 120s)',
    'Zero RNG variance (deterministic tables)',
    'Live match clock & Kill/Obj HUD badge',
    'Friendly-fire OFF for squadmates'
  ];
  const ruleEls = ruleDefs.map((label) => {
    const item = document.createElement('div');
    item.className = 'sotd-esp-rule';
    const dot = document.createElement('span');
    dot.className = 'sotd-esp-rule-dot';
    const text = document.createElement('span');
    text.textContent = label;
    item.appendChild(dot);
    item.appendChild(text);
    rulesGrid.appendChild(item);
    return item;
  });

  const matchBar = document.createElement('div');
  matchBar.className = 'sotd-esp-matchbar';
  const matchClockCell = document.createElement('span');
  matchClockCell.appendChild(document.createTextNode('Match Clock: '));
  const matchClockVal = document.createElement('strong');
  matchClockVal.textContent = '00:00';
  matchClockCell.appendChild(matchClockVal);

  const powerTimerCell = document.createElement('span');
  powerTimerCell.appendChild(document.createTextNode('Next Power Weapon: '));
  const powerTimerVal = document.createElement('strong');
  powerTimerVal.textContent = '01:30';
  powerTimerCell.appendChild(powerTimerVal);

  matchBar.appendChild(matchClockCell);
  matchBar.appendChild(powerTimerCell);

  esportsCard.appendChild(esportsTopRow);
  esportsCard.appendChild(rulesGrid);
  esportsCard.appendChild(matchBar);

  // Section 2: Team Code Card
  const teamCard = document.createElement('div');
  teamCard.className = 'sotd-esp-card';

  const teamHeaderRow = document.createElement('div');
  teamHeaderRow.className = 'sotd-esp-row';
  const teamSectionLabel = document.createElement('span');
  teamSectionLabel.className = 'sotd-esp-section-label';
  teamSectionLabel.textContent = 'Shared Team Code';
  const teamActiveStatus = document.createElement('span');
  teamActiveStatus.className = 'sotd-esp-status-note';
  teamHeaderRow.appendChild(teamSectionLabel);
  teamHeaderRow.appendChild(teamActiveStatus);

  const inputRow = document.createElement('div');
  inputRow.className = 'sotd-esp-input-row';

  const codeInput = document.createElement('input');
  codeInput.type = 'text';
  codeInput.className = 'sotd-esp-input';
  codeInput.placeholder = 'LOOP-07';
  codeInput.maxLength = 12;
  codeInput.autocomplete = 'off';
  codeInput.spellcheck = false;
  codeInput.setAttribute('aria-label', 'Team Code');

  const joinBtn = document.createElement('button');
  joinBtn.type = 'button';
  joinBtn.className = 'sotd-esp-btn is-primary';
  joinBtn.textContent = 'Join Team';

  inputRow.appendChild(codeInput);
  inputRow.appendChild(joinBtn);

  const actionRow = document.createElement('div');
  actionRow.className = 'sotd-esp-actions';

  const generateBtn = document.createElement('button');
  generateBtn.type = 'button';
  generateBtn.className = 'sotd-esp-btn';
  generateBtn.textContent = 'Generate';

  const copyLinkBtn = document.createElement('button');
  copyLinkBtn.type = 'button';
  copyLinkBtn.className = 'sotd-esp-btn';
  copyLinkBtn.textContent = 'Copy Link';

  actionRow.appendChild(generateBtn);
  actionRow.appendChild(copyLinkBtn);

  const linkPreview = document.createElement('div');
  linkPreview.className = 'sotd-esp-status-note';
  const linkPreviewText = document.createElement('span');
  linkPreviewText.textContent = 'Invite param:';
  const linkPreviewCode = document.createElement('code');
  linkPreviewCode.textContent = '?team=LOOP-07&esports=1';
  linkPreview.appendChild(linkPreviewText);
  linkPreview.appendChild(linkPreviewCode);

  teamCard.appendChild(teamHeaderRow);
  teamCard.appendChild(inputRow);
  teamCard.appendChild(actionRow);
  teamCard.appendChild(linkPreview);

  // Section 3: Live Squad Roster Card
  const rosterCard = document.createElement('div');
  rosterCard.className = 'sotd-esp-card';

  const rosterHeaderRow = document.createElement('div');
  rosterHeaderRow.className = 'sotd-esp-row';
  const rosterLabel = document.createElement('span');
  rosterLabel.className = 'sotd-esp-section-label';
  rosterLabel.textContent = 'Live Squad Roster';
  const rosterCountEl = document.createElement('span');
  rosterCountEl.className = 'sotd-esp-status-note';
  rosterHeaderRow.appendChild(rosterLabel);
  rosterHeaderRow.appendChild(rosterCountEl);

  const rosterList = document.createElement('div');
  rosterList.className = 'sotd-esp-roster-list';

  rosterCard.appendChild(rosterHeaderRow);
  rosterCard.appendChild(rosterList);

  body.appendChild(esportsCard);
  body.appendChild(teamCard);
  body.appendChild(rosterCard);

  modal.appendChild(header);
  modal.appendChild(body);
  backdrop.appendChild(modal);
  overlayHost.appendChild(backdrop);

  // --- Cross-tab Squad Sync (BroadcastChannel) ---
  function setupPeerChannel() {
    if (channel) {
      try {
        channel.close();
      } catch (_) {}
      channel = null;
    }
    state.peerRoster.clear();

    if (!state.teamCode || typeof window.BroadcastChannel !== 'function') {
      return;
    }

    try {
      channel = new window.BroadcastChannel(`sotd-squad-${state.teamCode}`);
      channel.onmessage = (ev) => {
        const msg = ev && ev.data;
        if (!msg || !msg.peerId || msg.peerId === localPeerId) return;
        if (msg.type === 'leave') {
          state.peerRoster.delete(msg.peerId);
          renderRoster();
          return;
        }
        if (msg.type === 'heartbeat' || msg.type === 'hello') {
          const prevPeer = state.peerRoster.get(msg.peerId);
          const nextPeer = {
            id: msg.peerId,
            name: msg.name || msg.peerId,
            kills: Number(msg.kills) || 0,
            objectives: Number(msg.objectives) || 0,
            zone: msg.zone || 'Chicago Loop',
            weapon: typeof msg.weapon === 'string' ? msg.weapon : '',
            isHuman: true,
            isLocal: false,
            lastSeen: Date.now()
          };
          const peerChanged = !prevPeer ||
            prevPeer.name !== nextPeer.name ||
            prevPeer.kills !== nextPeer.kills ||
            prevPeer.objectives !== nextPeer.objectives ||
            prevPeer.zone !== nextPeer.zone ||
            prevPeer.weapon !== nextPeer.weapon;
          state.peerRoster.set(msg.peerId, nextPeer);
          if (msg.type === 'hello') {
            broadcastPeer('heartbeat');
          }
          if (peerChanged) {
            renderRoster();
          }
        }
      };
      broadcastPeer('hello');
    } catch (_) {
      channel = null;
    }
  }

  function broadcastPeer(type) {
    if (!channel || !state.teamCode) return;
    try {
      channel.postMessage({
        type,
        peerId: localPeerId,
        name: localPeerId,
        kills: state.kills,
        objectives: state.objectives,
        zone: state.zone,
        weapon: state.weapon,
        teamCode: state.teamCode
      });
    } catch (_) {
      // Ignore closed channel errors
    }
  }

  function pruneStalePeers() {
    const now = Date.now();
    let changed = false;
    for (const [id, peer] of state.peerRoster.entries()) {
      if (now - (peer.lastSeen || 0) > 12000) {
        state.peerRoster.delete(id);
        changed = true;
      }
    }
    if (changed) renderRoster();
  }

  // --- Match Clock ---
  function startClock() {
    if (clockInterval) return;
    clockInterval = window.setInterval(() => {
      if (!state.esportsMode) return;
      if (!state.externalClockSynced) {
        state.matchSeconds += 1;
        const cycle = TOURNAMENT_WEAPON_TIMERS.powerWeaponSec;
        const rem = cycle - (state.matchSeconds % cycle);
        state.nextPowerWeaponSec = rem === cycle ? cycle : rem;
        renderClockAndStats();
      }
    }, 1000);
  }

  function stopClock() {
    if (clockInterval) {
      window.clearInterval(clockInterval);
      clockInterval = null;
    }
  }

  // --- Config & Notification ---
  function getActiveSquadMembers() {
    const members = [];

    if (Array.isArray(state.externalRoster) && state.externalRoster.length > 0) {
      let hasLocal = false;
      for (const entry of state.externalRoster) {
        if (!entry || typeof entry !== 'object') continue;
        const isLocal = Boolean(entry.isLocal);
        if (isLocal) hasLocal = true;
        members.push({
          id: entry.id || entry.name || 'teammate',
          name: String(entry.name || 'Human Runner'),
          role: entry.role || (isLocal ? 'You · Squad Leader' : 'Human Teammate'),
          kills: Number(entry.kills) || 0,
          objectives: Number(entry.objectives ?? entry.captures ?? 0) || 0,
          zone: entry.zone ? String(entry.zone) : state.zone,
          weapon: entry.weapon ? String(entry.weapon) : (isLocal ? state.weapon : ''),
          isLocal,
          isHuman: entry.isHuman !== false
        });
      }
      if (!hasLocal) {
        members.unshift({
          id: localPeerId,
          name: `${localPeerId} (You)`,
          role: state.teamCode ? `Squad ${state.teamCode}` : 'Solo Runner',
          kills: state.kills,
          objectives: state.objectives,
          zone: state.zone,
          weapon: state.weapon,
          isLocal: true,
          isHuman: true
        });
      }
      return members;
    }

    members.push({
      id: localPeerId,
      name: `${localPeerId} (You)`,
      role: state.teamCode ? `Squad Leader · ${state.teamCode}` : 'Solo Runner',
      kills: state.kills,
      objectives: state.objectives,
      zone: state.zone,
      weapon: state.weapon,
      isLocal: true,
      isHuman: true
    });

    for (const peer of state.peerRoster.values()) {
      members.push({
        id: peer.id,
        name: peer.name,
        role: `Synced Teammate · ${state.teamCode}`,
        kills: peer.kills,
        objectives: peer.objectives,
        zone: peer.zone,
        weapon: peer.weapon || '',
        isLocal: false,
        isHuman: true
      });
    }

    return members;
  }

  function getConfig() {
    const squadMembers = getActiveSquadMembers();
    return {
      esportsMode: state.esportsMode,
      teamCode: state.teamCode,
      friendlyFire: !state.esportsMode,
      deterministicTimers: state.esportsMode,
      zeroRngVariance: state.esportsMode,
      humanBadgeColor: HUMAN_BADGE_COLOR,
      squadCount: squadMembers.length,
      shareUrl: buildShareUrl(state.teamCode, state.esportsMode),
      ruleset: {
        name: state.esportsMode ? 'Tournament Competitive' : 'Standard Survival',
        weaponTimers: { ...TOURNAMENT_WEAPON_TIMERS },
        rngVariance: state.esportsMode ? 0 : 1,
        friendlyFire: !state.esportsMode,
        matchClockEnabled: state.esportsMode,
        hudBadgeEnabled: state.esportsMode
      }
    };
  }

  function emitConfigChange() {
    safeStorageSet(STORAGE_KEY_ESPORTS, state.esportsMode ? '1' : '0');
    safeStorageSet(STORAGE_KEY_TEAM, state.teamCode);
    syncBrowserUrl(state.teamCode, state.esportsMode);
    if (typeof onConfigChange === 'function') {
      try {
        onConfigChange(getConfig());
      } catch (err) {
        // Keep UI responsive even if consumer callback throws
        console.error('[esports-lobby] onConfigChange error:', err);
      }
    }
  }

  // --- Rendering (Cached DOM text writes to prevent 60fps DOM thrashing) ---
  const renderedCache = {
    matchSeconds: -1,
    nextPowerWeaponSec: -1,
    kills: -1,
    objectives: -1,
    hudClock: hudClock.textContent,
    matchClock: matchClockVal.textContent,
    powerTimer: powerTimerVal.textContent,
    hudKills: hudKillsVal.textContent,
    hudObj: hudObjVal.textContent,
    triggerChip: triggerChip.textContent,
    hudTeamPill: hudTeamPill.textContent,
    linkPreview: linkPreviewCode.textContent,
    teamActiveStatus: teamActiveStatus.textContent,
    rosterCount: rosterCountEl.textContent,
    rosterHint: null
  };
  const rosterRowCache = [];
  let rosterHintEl = null;

  function setCachedText(el, cacheKey, nextText) {
    if (renderedCache[cacheKey] !== nextText) {
      renderedCache[cacheKey] = nextText;
      el.textContent = nextText;
    }
  }

  function renderClockAndStats() {
    if (renderedCache.matchSeconds !== state.matchSeconds) {
      renderedCache.matchSeconds = state.matchSeconds;
      const formattedClock = formatClock(state.matchSeconds);
      setCachedText(hudClock, 'hudClock', formattedClock);
      setCachedText(matchClockVal, 'matchClock', formattedClock);
    }

    if (renderedCache.nextPowerWeaponSec !== state.nextPowerWeaponSec) {
      renderedCache.nextPowerWeaponSec = state.nextPowerWeaponSec;
      const formattedPower = formatClock(state.nextPowerWeaponSec);
      setCachedText(powerTimerVal, 'powerTimer', formattedPower);
    }

    if (renderedCache.kills !== state.kills) {
      renderedCache.kills = state.kills;
      setCachedText(hudKillsVal, 'hudKills', String(state.kills));
    }

    if (renderedCache.objectives !== state.objectives) {
      renderedCache.objectives = state.objectives;
      setCachedText(hudObjVal, 'hudObj', String(state.objectives));
    }
  }

  function buildMemberMetaText(member) {
    return member.weapon
      ? `${member.role} · ${member.zone} · ${member.weapon}`
      : `${member.role} · ${member.zone}`;
  }

  function createRosterRow(member, metaText, statsText, badgeLabel) {
    const row = document.createElement('div');
    row.className = 'sotd-esp-member';

    const left = document.createElement('div');
    left.className = 'sotd-esp-member-left';

    const aura = document.createElement('span');
    aura.className = 'sotd-esp-human-aura';
    aura.title = 'Red Human Aura (#ef4444)';

    const info = document.createElement('div');
    info.className = 'sotd-esp-member-info';
    const nameEl = document.createElement('span');
    nameEl.className = 'sotd-esp-member-name';
    nameEl.textContent = member.name;
    const metaEl = document.createElement('span');
    metaEl.className = 'sotd-esp-member-meta';
    metaEl.textContent = metaText;
    info.appendChild(nameEl);
    info.appendChild(metaEl);

    left.appendChild(aura);
    left.appendChild(info);

    const right = document.createElement('div');
    right.className = 'sotd-esp-member-right';

    const statsEl = document.createElement('span');
    statsEl.className = 'sotd-esp-member-stats';
    statsEl.textContent = statsText;

    const badge = document.createElement('span');
    badge.className = 'sotd-esp-human-badge';
    const badgeDot = document.createElement('span');
    badgeDot.className = 'sotd-esp-human-badge-dot';
    const badgeText = document.createElement('span');
    badgeText.textContent = badgeLabel;
    badge.appendChild(badgeDot);
    badge.appendChild(badgeText);

    right.appendChild(statsEl);
    right.appendChild(badge);

    row.appendChild(left);
    row.appendChild(right);

    return {
      id: member.id,
      row,
      nameEl,
      metaEl,
      statsEl,
      badgeText,
      name: member.name,
      meta: metaText,
      stats: statsText,
      badge: badgeLabel
    };
  }

  function renderRoster() {
    const members = getActiveSquadMembers();
    const nextCountText = state.teamCode
      ? `${members.length} Human${members.length === 1 ? '' : 's'} · ${state.teamCode}`
      : 'Solo · Enter a Team Code to link squad';

    setCachedText(rosterCountEl, 'rosterCount', nextCountText);

    const nextHintText = state.teamCode && members.length === 1
      ? `Awaiting human teammates on ${state.teamCode}. Share your Copy Link (?team=${state.teamCode}&esports=1) so squadmates spawn with the matching red human badge.`
      : null;

    // Fast path: patch existing row text nodes in place when squad member IDs are unchanged
    let canPatchInPlace = rosterRowCache.length === members.length;
    if (canPatchInPlace) {
      for (let i = 0; i < members.length; i++) {
        if (rosterRowCache[i].id !== members[i].id) {
          canPatchInPlace = false;
          break;
        }
      }
    }

    if (canPatchInPlace) {
      for (let i = 0; i < members.length; i++) {
        const member = members[i];
        const cached = rosterRowCache[i];
        const metaText = buildMemberMetaText(member);
        const statsText = `${member.kills}K · ${member.objectives}O`;
        const badgeLabel = member.isLocal ? 'HUMAN · YOU' : 'HUMAN';

        if (cached.name !== member.name) {
          cached.name = member.name;
          cached.nameEl.textContent = member.name;
        }
        if (cached.meta !== metaText) {
          cached.meta = metaText;
          cached.metaEl.textContent = metaText;
        }
        if (cached.stats !== statsText) {
          cached.stats = statsText;
          cached.statsEl.textContent = statsText;
        }
        if (cached.badge !== badgeLabel) {
          cached.badge = badgeLabel;
          cached.badgeText.textContent = badgeLabel;
        }
      }

      if (renderedCache.rosterHint !== nextHintText) {
        renderedCache.rosterHint = nextHintText;
        if (nextHintText) {
          if (!rosterHintEl) {
            rosterHintEl = document.createElement('div');
            rosterHintEl.className = 'sotd-esp-roster-empty';
            rosterList.appendChild(rosterHintEl);
          }
          rosterHintEl.textContent = nextHintText;
        } else if (rosterHintEl) {
          if (rosterHintEl.parentNode === rosterList) {
            rosterList.removeChild(rosterHintEl);
          }
          rosterHintEl = null;
        }
      }
      return;
    }

    // Structural rebuild using a DocumentFragment for a single DOM commit
    rosterRowCache.length = 0;
    rosterHintEl = null;
    const frag = document.createDocumentFragment();

    for (let i = 0; i < members.length; i++) {
      const member = members[i];
      const metaText = buildMemberMetaText(member);
      const statsText = `${member.kills}K · ${member.objectives}O`;
      const badgeLabel = member.isLocal ? 'HUMAN · YOU' : 'HUMAN';
      const entry = createRosterRow(member, metaText, statsText, badgeLabel);
      rosterRowCache.push(entry);
      frag.appendChild(entry.row);
    }

    renderedCache.rosterHint = nextHintText;
    if (nextHintText) {
      rosterHintEl = document.createElement('div');
      rosterHintEl.className = 'sotd-esp-roster-empty';
      rosterHintEl.textContent = nextHintText;
      frag.appendChild(rosterHintEl);
    }

    rosterList.textContent = '';
    rosterList.appendChild(frag);
  }

  function renderUI() {
    // Trigger button state
    triggerBtn.classList.toggle('is-esports-on', state.esportsMode);
    if (state.teamCode) {
      setCachedText(triggerChip, 'triggerChip', state.teamCode);
      triggerChip.classList.remove('is-empty');
    } else if (state.esportsMode) {
      setCachedText(triggerChip, 'triggerChip', 'LIVE');
      triggerChip.classList.remove('is-empty');
    } else {
      setCachedText(triggerChip, 'triggerChip', '');
      triggerChip.classList.add('is-empty');
    }

    // HUD badge visibility
    hudBadge.classList.toggle('is-visible', state.esportsMode);
    if (state.teamCode) {
      setCachedText(hudTeamPill, 'hudTeamPill', state.teamCode);
      hudTeamPill.style.display = 'inline-flex';
    } else {
      hudTeamPill.style.display = 'none';
    }

    // Esports card & toggle
    esportsCard.classList.toggle('is-active', state.esportsMode);
    esportsToggle.classList.toggle('is-on', state.esportsMode);
    esportsToggle.setAttribute('aria-checked', state.esportsMode ? 'true' : 'false');
    for (const ruleEl of ruleEls) {
      ruleEl.classList.toggle('is-enabled', state.esportsMode);
    }

    // Team section
    const previewCode = sanitizeTeamCode(codeInput.value) || state.teamCode || 'LOOP-07';
    setCachedText(linkPreviewCode, 'linkPreview', `?team=${previewCode}&esports=1`);
    setCachedText(
      teamActiveStatus,
      'teamActiveStatus',
      state.teamCode ? `Active Squad: ${state.teamCode}` : 'Not in a team'
    );

    renderClockAndStats();
    renderRoster();
  }

  // --- Modal Controls ---
  function open() {
    if (state.isOpen) return;
    state.isOpen = true;
    codeInput.value = state.teamCode;
    renderUI();
    backdrop.classList.add('is-open');
    backdrop.setAttribute('aria-hidden', 'false');
    triggerBtn.setAttribute('aria-expanded', 'true');
  }

  function close() {
    if (!state.isOpen) return;
    state.isOpen = false;
    backdrop.classList.remove('is-open');
    backdrop.setAttribute('aria-hidden', 'true');
    triggerBtn.setAttribute('aria-expanded', 'false');
  }

  function toggle() {
    if (state.isOpen) close();
    else open();
  }

  // --- Actions ---
  function setEsportsMode(nextMode) {
    const enabled = Boolean(nextMode);
    if (state.esportsMode === enabled) return;
    state.esportsMode = enabled;
    if (enabled) {
      state.matchSeconds = 0;
      state.externalClockSynced = false;
      state.nextPowerWeaponSec = TOURNAMENT_WEAPON_TIMERS.powerWeaponSec;
      startClock();
    } else {
      stopClock();
    }
    renderUI();
    emitConfigChange();
  }

  function commitTeamCode(rawCode) {
    const cleaned = sanitizeTeamCode(rawCode);
    codeInput.value = cleaned;
    if (cleaned === state.teamCode) {
      renderUI();
      return;
    }
    if (channel) broadcastPeer('leave');
    state.teamCode = cleaned;
    setupPeerChannel();
    renderUI();
    emitConfigChange();
  }

  function hasExternalRosterChanged(prev, next) {
    if (prev === next) return false;
    if (!Array.isArray(prev) || !Array.isArray(next)) return true;
    if (prev.length !== next.length) return true;
    for (let i = 0; i < next.length; i++) {
      const a = prev[i];
      const b = next[i];
      if (a === b) continue;
      if (!a || !b || typeof a !== 'object' || typeof b !== 'object') return true;
      if (
        a.id !== b.id ||
        a.name !== b.name ||
        a.role !== b.role ||
        a.kills !== b.kills ||
        a.objectives !== b.objectives ||
        a.captures !== b.captures ||
        a.zone !== b.zone ||
        a.weapon !== b.weapon ||
        a.isLocal !== b.isLocal ||
        a.isHuman !== b.isHuman
      ) {
        return true;
      }
    }
    return false;
  }

  function updateScoreboard(stats) {
    if (!stats || typeof stats !== 'object') return;

    let statsChanged = false;
    let clockChanged = false;
    let rosterChanged = false;
    let peerStateChanged = false;

    if (typeof stats.kills === 'number' && Number.isFinite(stats.kills)) {
      const nextKills = Math.max(0, Math.floor(stats.kills));
      if (nextKills !== state.kills) {
        state.kills = nextKills;
        statsChanged = true;
        rosterChanged = true;
        peerStateChanged = true;
      }
    }
    if (typeof stats.deaths === 'number' && Number.isFinite(stats.deaths)) {
      const nextDeaths = Math.max(0, Math.floor(stats.deaths));
      if (nextDeaths !== state.deaths) {
        state.deaths = nextDeaths;
      }
    }
    const objVal = stats.objectives ?? stats.captures ?? stats.score;
    if (typeof objVal === 'number' && Number.isFinite(objVal)) {
      const nextObjectives = Math.max(0, Math.floor(objVal));
      if (nextObjectives !== state.objectives) {
        state.objectives = nextObjectives;
        statsChanged = true;
        rosterChanged = true;
        peerStateChanged = true;
      }
    }
    if (typeof stats.zone === 'string' && stats.zone !== state.zone) {
      const nextZone = stats.zone.trim();
      if (nextZone && nextZone !== state.zone) {
        state.zone = nextZone;
        rosterChanged = true;
        peerStateChanged = true;
      }
    }
    if (typeof stats.weapon === 'string' && stats.weapon !== state.weapon) {
      const nextWeapon = stats.weapon.trim();
      if (nextWeapon && nextWeapon !== state.weapon) {
        state.weapon = nextWeapon;
        rosterChanged = true;
        peerStateChanged = true;
      }
    }

    const clockVal = stats.matchTime ?? stats.elapsedSec ?? stats.clockSec;
    const hasClockVal = typeof clockVal === 'number' && Number.isFinite(clockVal);
    if (hasClockVal) {
      const nextMatchSeconds = Math.max(0, Math.floor(clockVal));
      state.externalClockSynced = true;
      if (nextMatchSeconds !== state.matchSeconds) {
        state.matchSeconds = nextMatchSeconds;
        clockChanged = true;
      }
    }

    const weaponVal = stats.nextPowerWeaponSec ?? stats.weaponTimerSec;
    if (typeof weaponVal === 'number' && Number.isFinite(weaponVal)) {
      const nextPowerWeaponSec = Math.max(0, Math.floor(weaponVal));
      if (nextPowerWeaponSec !== state.nextPowerWeaponSec) {
        state.nextPowerWeaponSec = nextPowerWeaponSec;
        clockChanged = true;
      }
    } else if (state.externalClockSynced && hasClockVal) {
      const cycle = TOURNAMENT_WEAPON_TIMERS.powerWeaponSec;
      const rem = cycle - (state.matchSeconds % cycle);
      const nextPowerWeaponSec = rem === cycle ? cycle : rem;
      if (nextPowerWeaponSec !== state.nextPowerWeaponSec) {
        state.nextPowerWeaponSec = nextPowerWeaponSec;
        clockChanged = true;
      }
    }

    const incomingRoster = stats.roster || stats.squad || stats.teammates || stats.players;
    if (Array.isArray(incomingRoster) && hasExternalRosterChanged(state.externalRoster, incomingRoster)) {
      state.externalRoster = incomingRoster;
      rosterChanged = true;
    }

    if (!statsChanged && !clockChanged && !rosterChanged) {
      return;
    }

    if (statsChanged || clockChanged) {
      renderClockAndStats();
    }
    if (rosterChanged) {
      renderRoster();
    }
    if (peerStateChanged) {
      broadcastPeer('heartbeat');
    }
  }

  // --- Event Listeners ---
  triggerBtn.addEventListener('click', toggle);
  hudBadge.addEventListener('click', open);
  closeBtn.addEventListener('click', close);

  backdrop.addEventListener('click', (ev) => {
    if (ev.target === backdrop) close();
  });

  window.addEventListener('keydown', (ev) => {
    if (ev.key === 'Escape' && state.isOpen) {
      close();
    }
  });

  esportsToggle.addEventListener('click', () => {
    setEsportsMode(!state.esportsMode);
  });

  codeInput.addEventListener('input', () => {
    const cleaned = codeInput.value.toUpperCase().replace(/[^A-Z0-9-]/g, '').slice(0, 12);
    if (codeInput.value !== cleaned) {
      codeInput.value = cleaned;
    }
    const previewCode = sanitizeTeamCode(cleaned) || state.teamCode || 'LOOP-07';
    setCachedText(linkPreviewCode, 'linkPreview', `?team=${previewCode}&esports=1`);
  });

  codeInput.addEventListener('keydown', (ev) => {
    if (ev.key === 'Enter') {
      ev.preventDefault();
      commitTeamCode(codeInput.value);
    }
  });

  joinBtn.addEventListener('click', () => {
    const candidate = sanitizeTeamCode(codeInput.value);
    if (!candidate) {
      const generated = generateTeamCode();
      commitTeamCode(generated);
      return;
    }
    commitTeamCode(candidate);
  });

  generateBtn.addEventListener('click', () => {
    const fresh = generateTeamCode();
    codeInput.value = fresh;
    setCachedText(linkPreviewCode, 'linkPreview', `?team=${fresh}&esports=1`);
    codeInput.focus();
  });

  copyLinkBtn.addEventListener('click', () => {
    const targetCode = sanitizeTeamCode(codeInput.value) || state.teamCode || generateTeamCode();
    if (!state.teamCode && targetCode) {
      commitTeamCode(targetCode);
    }
    const shareUrl = buildShareUrl(targetCode, true);
    copyTextToClipboard(shareUrl).then((ok) => {
      if (copyFeedbackTimer) window.clearTimeout(copyFeedbackTimer);
      copyLinkBtn.textContent = ok ? 'Copied Link!' : 'Copy Failed';
      copyLinkBtn.classList.toggle('is-success', ok);
      copyFeedbackTimer = window.setTimeout(() => {
        copyLinkBtn.textContent = 'Copy Link';
        copyLinkBtn.classList.remove('is-success');
      }, 1800);
    });
  });

  window.addEventListener('beforeunload', () => {
    broadcastPeer('leave');
  });

  // --- Initialization ---
  codeInput.value = state.teamCode;
  if (state.esportsMode) {
    startClock();
  }
  setupPeerChannel();
  heartbeatInterval = window.setInterval(() => {
    pruneStalePeers();
    broadcastPeer('heartbeat');
  }, 4000);

  renderUI();

  return {
    open,
    close,
    toggle,
    getConfig,
    updateScoreboard
  };
}
