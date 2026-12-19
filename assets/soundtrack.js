// Live game soundtrack: drives the procedural score engine, the N-key music
// toggle, and the floating music button beside the guide/lobby stack.
import { createMusicEngine } from './score.js';

const score = createMusicEngine();

const LS_KEY = 'sotd.musicOff';
let masterMuted = false;
let musicOff = false;
try {
    musicOff = localStorage.getItem(LS_KEY) === '1';
} catch {
    // Storage can be unavailable (private mode); the toggle still works for the session.
}

function applyMute() {
    score.setMuted(masterMuted || musicOff || document.hidden);
}

window.addEventListener('sotd-audio-muted', () => {
    masterMuted = true;
    applyMute();
});
window.addEventListener('sotd-audio-unmuted', () => {
    masterMuted = false;
    applyMute();
});
window.addEventListener('sotd-combat', () => score.triggerBattle(5));

// Browsers require a user gesture before audio can start; pointer and key
// presses both count, and re-unlocking after a hidden tab is harmless.
function unlock(e) {
    if (e.isTrusted) score.unlock();
}
document.addEventListener('pointerdown', unlock, true);
document.addEventListener('keydown', unlock);
document.addEventListener('visibilitychange', () => {
    // Only resume audio if a prior gesture already started the context.
    if (!document.hidden && score.getState().started) score.unlock();
    applyMute();
});

function toggleMusic() {
    musicOff = !musicOff;
    try {
        localStorage.setItem(LS_KEY, musicOff ? '1' : '0');
    } catch {
        // Ignore storage failures; preference just won't persist.
    }
    applyMute();
    syncButton();
}

function typingTarget(e) {
    const t = e.target;
    return t instanceof HTMLInputElement || t instanceof HTMLTextAreaElement
        || t instanceof HTMLSelectElement || (t instanceof HTMLElement && t.isContentEditable);
}

document.addEventListener('keydown', (e) => {
    if (e.repeat || e.ctrlKey || e.altKey || e.metaKey || typingTarget(e)) return;
    if (e.key !== 'n' && e.key !== 'N') return;
    toggleMusic();
});

// Music toggle button: same chrome as the lobbies button, stacked beneath it.
const style = document.createElement('style');
style.textContent = `
#soundtrack-toggle:not([hidden]) {
    position: fixed;
    left: max(16px, env(safe-area-inset-left));
    top: max(360px, calc(50% + 57px));
    z-index: 11;
    display: flex;
    align-items: center;
    gap: 10px;
    width: 156px;
    height: 48px;
    padding: 11px 14px;
    background: #081a1deb;
    border: 1px solid #335251;
    border-left: 3px solid #7dd3fc;
    box-shadow: 0 3px 14px #0005;
    color: #eff9f4;
    font: 650 14px system-ui, sans-serif;
    cursor: pointer;
}
#soundtrack-toggle svg, #soundtrack-toggle:hover span { color: #7dd3fc }
#soundtrack-toggle:focus-visible { outline: 2px solid #fff; outline-offset: -3px }
@media (max-width: 760px), (max-height: 490px) {
    #soundtrack-toggle:not([hidden]) { width: 50px; padding: 11px }
    #soundtrack-toggle:not([hidden]) span { display: none }
}
@media (max-height: 425px) {
    #soundtrack-toggle:not([hidden]) {
        height: clamp(30px, calc(50vh - 160px), 48px);
        padding-block: 0;
        top: calc(304px + clamp(30px, 50vh - 160px, 48px));
    }
}
@media (max-height: 314px) {
    #soundtrack-toggle:not([hidden]) { top: calc(100% - 92px) }
}
`;
document.head.appendChild(style);

const button = document.createElement('button');
button.id = 'soundtrack-toggle';
button.type = 'button';
button.innerHTML = `<svg width="23" height="23" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true"><path d="M9 18V5l12-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="18" cy="16" r="3"/></svg><span></span>`;
const buttonText = button.querySelector('span');
document.body.appendChild(button);

function syncButton() {
    const on = !musicOff;
    buttonText.textContent = on ? 'Music On' : 'Music Off';
    button.title = `Night Circuit — music ${on ? 'on' : 'off'} (N)`;
    button.setAttribute('aria-label', `Music ${on ? 'on' : 'off'}, track Night Circuit, shortcut N`);
    button.setAttribute('aria-pressed', String(on));
}

// Mirror the lobbies button: visible only in-game, hidden in menus and while
// the pointer is locked for gameplay.
const lobbies = document.getElementById('lobbies');
function syncVisibility() {
    const menu = document.documentElement.classList.contains('menu') || !!window.__sotdMenu;
    button.hidden = menu || !!document.pointerLockElement || (lobbies ? lobbies.hidden : false);
}
button.addEventListener('click', (e) => {
    // Keep the click from reaching gameplay/spectator handlers on the canvas.
    e.stopPropagation();
    toggleMusic();
});
for (const type of ['pointerdown', 'mousedown', 'mouseup', 'pointerup']) {
    button.addEventListener(type, (e) => e.stopPropagation());
}

if (lobbies) {
    new MutationObserver(syncVisibility).observe(lobbies, { attributes: true, attributeFilter: ['hidden'] });
}
window.addEventListener('sotd-menu-change', syncVisibility);
document.addEventListener('pointerlockchange', syncVisibility);
syncButton();
applyMute();
syncVisibility();

// Drive the score once per frame; rAF already pauses in hidden tabs, but skip
// updates explicitly so the engine stays suspended while the document is hidden.
let last = performance.now();
function tick(now) {
    const dt = Math.min(0.1, (now - last) / 1000);
    last = now;
    if (!document.hidden) score.update(dt);
    requestAnimationFrame(tick);
}
requestAnimationFrame(tick);
