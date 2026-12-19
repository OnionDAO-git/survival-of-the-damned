(() => {
  'use strict';

  function dataArray(value, key) {
    const list = Array.isArray(value) ? value : (value && Array.isArray(value[key]) ? value[key] : []);
    return list.filter((entry) => entry && typeof entry === 'object');
  }

  const characters = dataArray(window.PREVIEW_CHARACTERS, 'characters');
  const items = dataArray(window.PREVIEW_ITEMS, 'items');
  const characterAssets = dataArray(window.PREVIEW_CHARACTER_ASSETS, 'characterAssets');
  const itemIcons = dataArray(window.PREVIEW_ITEM_ICONS, 'itemIcons');
  const characterAssetById = new Map(characterAssets.map((entry) => [entry.characterId, entry]));
  const itemIconById = new Map(itemIcons.map((entry) => [entry.itemId, entry]));
  const thumbnailCache = new Map();
  let activeOrbitViewer = null;
  let activeOrbitToken = 0;

  const ZONE_COLORS = {
    loop: '#38bdf8',
    forest: '#4ade80',
    snow: '#93c5fd',
    desert: '#f59e0b',
    wasteland: '#c084fc',
    multi: '#e879f9'
  };

  const ZONE_LABELS = {
    loop: 'Chicago Loop',
    forest: 'Forest / Wildlands',
    snow: 'Snow / Whiteout',
    desert: 'Sunscorch Desert',
    wasteland: 'Radioactive Wasteland',
    multi: 'All Zones'
  };

  const RARITY_COLORS = {
    Common: '#94a3b8',
    Uncommon: '#4ade80',
    Rare: '#38bdf8',
    Epic: '#c084fc',
    Legendary: '#f59e0b'
  };

  const CHARACTER_FILTER_KINDS = ['roster', 'launch12'];
  const ITEM_FILTER_KINDS = ['armory', 'launch20'];
  const state = {
    roster: { query: '', zone: 'all' },
    launch12: { query: '', zone: 'all' },
    armory: { query: '', zone: 'all', category: 'all', rarity: 'all' },
    launch20: { query: '', zone: 'all', category: 'all', rarity: 'all' }
  };

  let svgSerial = 0;
  let activeTab = 'roster';
  let lastFocusedElement = null;

  const $ = (selector, root = document) => root.querySelector(selector);
  const $$ = (selector, root = document) => Array.from(root.querySelectorAll(selector));

  function escapeHtml(value) {
    return String(value ?? '')
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;')
      .replace(/'/g, '&#39;');
  }

  function safeColor(value, fallback = '#94a3b8') {
    return /^#[0-9a-f]{6}$/i.test(String(value || '')) ? value : fallback;
  }

  function zoneColor(zone) {
    return ZONE_COLORS[zone] || ZONE_COLORS.multi;
  }

  function characterAssetFor(character) {
    return characterAssetById.get(character?.id) || null;
  }

  function characterAssetUrl(asset) {
    return asset?.file ? `./assets/characters/${asset.file}` : '';
  }

  function characterRecolor(character) {
    const visual = character?.visual || {};
    return {
      skin: safeColor(visual.skin, '#b98762'),
      hair: safeColor(visual.hair, '#1f2937'),
      primary: safeColor(visual.primary, '#334155'),
      secondary: safeColor(visual.secondary, '#1e293b'),
      accent: safeColor(visual.accent || character?.accent, zoneColor(character?.zone))
    };
  }

  function licensedIconFor(item) {
    const icon = itemIconById.get(item?.id);
    return icon && typeof icon.svg === 'string' && icon.svg.includes('<svg') ? icon : null;
  }

  function itemArtwork(item) {
    const icon = licensedIconFor(item);
    if (!icon) return itemSVG(item);
    return `<span class="licensed-icon" title="Licensed threejsassets.com icon: ${escapeHtml(icon.iconName || 'asset icon')}" data-licensed-icon="${escapeHtml(icon.iconName || '')}">${icon.svg}</span>`;
  }

  function characterAssetProvenance(asset) {
    if (!asset) return '';
    const outfit = escapeHtml(asset.outfit || 'outfit');
    const style = escapeHtml(asset.style || 'style');
    const rationale = escapeHtml(asset.rationale || '');
    return `<section class="detail-section"><h3>Licensed 3D asset</h3><p>Rendered from threejsassets.com <strong>Basic Character — Wardrobe</strong> (${outfit} / ${style}), recolored toward this survivor's palette. ${rationale}</p></section>`;
  }

  function itemIconProvenance(icon) {
    if (!icon) return '';
    const name = escapeHtml(icon.iconName || 'icon');
    const category = escapeHtml(icon.category || 'icons');
    const fit = escapeHtml(icon.fit || 'close');
    return `<section class="detail-section"><h3>Licensed icon asset</h3><p>Icon artwork is the licensed threejsassets.com <strong>${name}</strong> asset (${category}), mapped as a ${fit} fit for this armory entry.</p></section>`;
  }

  function disposeOrbitViewer() {
    activeOrbitToken += 1;
    if (activeOrbitViewer && typeof activeOrbitViewer.dispose === 'function') {
      activeOrbitViewer.dispose();
    }
    activeOrbitViewer = null;
  }

  function normalizeThumbnailResult(result) {
    if (typeof result === 'string') return result;
    return result && typeof result.dataUrl === 'string' ? result.dataUrl : '';
  }

  function thumbnailStorageKey(cacheKey) {
    return `sotd-tja-thumb-v2:${cacheKey}`;
  }

  function readStoredThumbnail(cacheKey) {
    try {
      const value = window.localStorage?.getItem(thumbnailStorageKey(cacheKey));
      return value && value.startsWith('data:image/') ? value : '';
    } catch {
      return '';
    }
  }

  function storeThumbnail(cacheKey, dataUrl) {
    try {
      if (dataUrl && dataUrl.length < 250000) window.localStorage?.setItem(thumbnailStorageKey(cacheKey), dataUrl);
    } catch {
    }
  }

  function hydrateCharacterThumbnails(grid) {
    const viewer = window.SOTDGLBViewer;
    if (!viewer || typeof viewer.renderThumbnail !== 'function') return;
    $$('[data-glb-thumb]', grid).forEach((holder) => {
      const character = characters.find((entry) => entry.id === holder.dataset.glbThumb);
      const asset = characterAssetFor(character);
      const url = characterAssetUrl(asset);
      if (!character || !asset || !url || holder.dataset.glbState === 'queued' || holder.dataset.glbState === 'ready') return;
      holder.dataset.glbState = 'queued';
      const recolor = characterRecolor(character);
      const cacheKey = `${character.id}:${asset.file}:${recolor.skin}:${recolor.hair}:${recolor.primary}:${recolor.secondary}:${recolor.accent}`;
      const storedDataUrl = readStoredThumbnail(cacheKey);
      if (storedDataUrl) {
        holder.innerHTML = `<img class="glb-thumb-image" src="${storedDataUrl}" alt="Licensed threejsassets.com 3D character preview for ${escapeHtml(character.name)}">`;
        holder.dataset.glbState = 'ready';
        const storedNote = holder.parentElement?.querySelector('[data-glb-loading]');
        if (storedNote) storedNote.textContent = '3D asset';
        return;
      }
      if (!thumbnailCache.has(cacheKey)) {
        thumbnailCache.set(cacheKey, viewer.renderThumbnail(url, {
          width: 480,
          height: 620,
          accentColor: recolor.accent,
          recolor,
          fitPadding: 0.96,
          cameraDirection: [0.34, 0.22, 1],
          pixelRatio: 1
        }));
      }
      Promise.resolve(thumbnailCache.get(cacheKey)).then((result) => {
        const dataUrl = normalizeThumbnailResult(result);
        if (!dataUrl) throw new Error('Thumbnail renderer returned no image');
        storeThumbnail(cacheKey, dataUrl);
        if (!holder.isConnected) return;
        holder.innerHTML = `<img class="glb-thumb-image" src="${dataUrl}" alt="Licensed threejsassets.com 3D character preview for ${escapeHtml(character.name)}">`;
        holder.dataset.glbState = 'ready';
        const note = holder.parentElement?.querySelector('[data-glb-loading]');
        if (note) note.textContent = '3D asset';
      }).catch(() => {
        holder.dataset.glbState = 'fallback';
        const note = holder.parentElement?.querySelector('[data-glb-loading]');
        if (note) note.textContent = 'vector fallback';
      });
    });
  }

  function hydrateCharacterOrbit(character) {
    const viewer = window.SOTDGLBViewer;
    const container = $('#drawer-content .detail-portrait');
    const asset = characterAssetFor(character);
    const url = characterAssetUrl(asset);
    if (!viewer || typeof viewer.createOrbitViewer !== 'function' || !container || !asset || !url) return;
    disposeOrbitViewer();
    const token = activeOrbitToken;
    const fallbackHtml = container.innerHTML;
    const recolor = characterRecolor(character);
    let created;
    try {
      created = viewer.createOrbitViewer(container, url, {
        accent: recolor.accent,
        recolor,
        autoRotate: !window.matchMedia?.('(prefers-reduced-motion: reduce)')?.matches,
        fitPadding: 0.88,
        cameraDirection: [0.3, 0.2, 1],
        label: `Interactive licensed threejsassets.com model for ${character.name}`
      });
    } catch {
      return;
    }
    if (!created || typeof created.dispose !== 'function' || !created.ready || typeof created.ready.then !== 'function') return;
    activeOrbitViewer = created;
    created.ready.then((result) => {
      if (token !== activeOrbitToken) {
        created.dispose();
        return;
      }
      if (!result || result.ok === false) throw new Error(result?.message || 'Orbit viewer unavailable');
      $$('.portrait-svg', container).forEach((fallback) => fallback.remove());
      const hint = document.createElement('span');
      hint.className = 'orbit-hint';
      hint.textContent = 'drag to orbit';
      container.appendChild(hint);
    }).catch(() => {
      if (token === activeOrbitToken) {
        created.dispose();
        container.innerHTML = fallbackHtml;
      }
    });
  }

  function zoneLabel(entry) {
    return entry.zoneLabel || ZONE_LABELS[entry.zone] || 'Unknown Zone';
  }

  function rarityColor(rarity) {
    return RARITY_COLORS[rarity] || RARITY_COLORS.Common;
  }

  function normalize(value) {
    return String(value ?? '').toLowerCase().trim();
  }

  function sortedCopy(list) {
    return [...list].sort((a, b) => (Number(a.order) || 0) - (Number(b.order) || 0));
  }

  function uniqueValues(list, key) {
    return [...new Set(list.map((entry) => entry[key]).filter(Boolean))].sort((a, b) => String(a).localeCompare(String(b)));
  }

  function listHtml(values, emptyText = 'None recorded') {
    const list = Array.isArray(values) ? values.filter(Boolean) : [];
    if (!list.length) return `<span class="missing-text">${escapeHtml(emptyText)}</span>`;
    return `<ul class="detail-list">${list.map((value) => `<li>${escapeHtml(value)}</li>`).join('')}</ul>`;
  }

  function tokenHtml(values, emptyText = 'None recorded') {
    const list = Array.isArray(values) ? values.filter(Boolean) : [];
    if (!list.length) return `<span class="missing-text">${escapeHtml(emptyText)}</span>`;
    return `<div class="token-row">${list.map((value) => `<span class="token">${escapeHtml(value)}</span>`).join('')}</div>`;
  }

  /* ------------------------------------------------------------------------- */
  /* Procedural character portraits                                            */
  /* ------------------------------------------------------------------------- */

  const SHAPES = {
    compact: { shoulder: 54, hip: 42, arm: 8, leg: 10, torso: 66, scale: 0.96 },
    broad: { shoulder: 80, hip: 64, arm: 12, leg: 14, torso: 76, scale: 1.0 },
    slim: { shoulder: 46, hip: 34, arm: 7, leg: 8, torso: 58, scale: 0.99 },
    small: { shoulder: 48, hip: 36, arm: 7, leg: 8, torso: 56, scale: 0.86 },
    tall: { shoulder: 54, hip: 40, arm: 8, leg: 9, torso: 64, scale: 1.08 },
    solid: { shoulder: 68, hip: 56, arm: 10, leg: 12, torso: 72, scale: 0.98 },
    average: { shoulder: 60, hip: 46, arm: 9, leg: 10, torso: 66, scale: 1.0 }
  };

  function backdropSvg(zone, color, uid) {
    const commonGrid = `
      <path d="M0 286 H240" stroke="${color}" stroke-opacity="0.18" stroke-width="1"/>
      <ellipse cx="120" cy="291" rx="58" ry="10" fill="#000000" opacity="0.34"/>
      <ellipse cx="120" cy="289" rx="38" ry="6" fill="${color}" opacity="0.08"/>
    `;
    if (zone === 'forest') {
      return `
        <path d="M8 260 L42 162 L76 260 Z" fill="${color}" opacity="0.055"/>
        <path d="M164 264 L199 148 L234 264 Z" fill="${color}" opacity="0.05"/>
        <path d="M22 248 C74 224 160 224 220 247" fill="none" stroke="${color}" stroke-opacity="0.18" stroke-width="2"/>
        <path d="M24 88 C54 106 62 137 55 170" fill="none" stroke="${color}" stroke-opacity="0.14" stroke-width="2"/>
        <path d="M211 73 C179 103 174 139 184 172" fill="none" stroke="${color}" stroke-opacity="0.12" stroke-width="2"/>
        ${commonGrid}
      `;
    }
    if (zone === 'snow') {
      return `
        <path d="M0 236 C45 218 75 232 113 214 C158 193 190 217 240 198 V320 H0 Z" fill="#e0f2fe" opacity="0.045"/>
        <path d="M29 76 l12 22 M41 76 l-12 22 M35 69 v36" stroke="${color}" stroke-opacity="0.2" stroke-width="1.5"/>
        <path d="M203 50 l9 16 M212 50 l-9 16 M207.5 45 v27" stroke="${color}" stroke-opacity="0.16" stroke-width="1.2"/>
        <path d="M18 248 C67 233 148 235 222 251" fill="none" stroke="${color}" stroke-opacity="0.15" stroke-width="2"/>
        ${commonGrid}
      `;
    }
    if (zone === 'desert') {
      return `
        <circle cx="202" cy="54" r="28" fill="${color}" opacity="0.075"/>
        <path d="M0 232 C54 204 89 245 137 219 C176 198 204 213 240 190 V320 H0 Z" fill="${color}" opacity="0.045"/>
        <path d="M12 249 C63 226 111 250 160 226 C190 211 215 213 236 204" fill="none" stroke="${color}" stroke-opacity="0.18" stroke-width="2"/>
        <path d="M34 104 C56 116 74 116 95 103" fill="none" stroke="${color}" stroke-opacity="0.09" stroke-width="2"/>
        ${commonGrid}
      `;
    }
    if (zone === 'wasteland') {
      return `
        <path d="M19 245 L31 134 L47 134 L59 245 Z" fill="#111827" opacity="0.58"/>
        <path d="M190 245 L201 105 L218 105 L231 245 Z" fill="#111827" opacity="0.52"/>
        <circle cx="120" cy="142" r="66" fill="none" stroke="${color}" stroke-opacity="0.075" stroke-width="12"/>
        <path d="M24 83 H61 M179 78 H219 M35 96 H55 M188 91 H214" stroke="${color}" stroke-opacity="0.14" stroke-width="2"/>
        ${commonGrid}
      `;
    }
    return `
      <path d="M24 246 V94 H39 V246 M201 246 V74 H217 V246" stroke="#64748b" stroke-opacity="0.25" stroke-width="5"/>
      <path d="M12 132 H228 M12 170 H228 M12 208 H228" stroke="${color}" stroke-opacity="0.12" stroke-width="2"/>
      <path d="M52 92 C82 119 158 119 190 90" fill="none" stroke="${color}" stroke-opacity="0.18" stroke-width="3"/>
      <path d="M48 246 H192" stroke="#1e293b" stroke-width="7" opacity="0.55"/>
      ${commonGrid}
    `;
  }

  function outerwearSvg(type, cx, shape, colors) {
    const { shoulder, hip, torso } = shape;
    const left = cx - shoulder / 2;
    const right = cx + shoulder / 2;
    const hemLeft = cx - hip / 2;
    const hemRight = cx + hip / 2;
    const p = colors.primary;
    const s = colors.secondary;
    const a = colors.accent;

    if (type === 'poncho') {
      return `
        <path d="M${left - 20} 112 L${right + 20} 112 L${hemRight + 28} 210 L${cx + 12} 202 L${cx} 214 L${cx - 15} 203 L${hemLeft - 28} 210 Z" fill="${p}" opacity="0.94"/>
        <path d="M${cx} 111 L${cx + 9} 200" stroke="${s}" stroke-width="3" opacity="0.7"/>
        <path d="M${left - 4} 135 H${right + 4}" stroke="${a}" stroke-opacity="0.38" stroke-width="2" stroke-dasharray="5 5"/>
      `;
    }
    if (type === 'parka') {
      return `
        <path d="M${left - 11} 105 Q${cx} 94 ${right + 11} 105 L${hemRight + 13} 202 Q${cx} 211 ${hemLeft - 13} 202 Z" fill="${p}"/>
        <path d="M${cx} 108 V201" stroke="${s}" stroke-width="5" opacity="0.82"/>
        <path d="M${left - 2} 134 H${right + 2}" stroke="#f8fafc" stroke-opacity="0.34" stroke-width="5"/>
        <rect x="${cx - 25}" y="174" width="50" height="8" rx="3" fill="${a}" opacity="0.55"/>
      `;
    }
    if (type === 'trench') {
      return `
        <path d="M${left - 7} 106 L${right + 7} 106 L${hemRight + 18} 244 L${cx + 5} 235 L${cx} 247 L${cx - 8} 235 L${hemLeft - 18} 244 Z" fill="${p}" opacity="0.96"/>
        <path d="M${cx - 14} 112 L${cx + 4} 177 L${cx - 5} 236" fill="none" stroke="${s}" stroke-width="4" opacity="0.82"/>
        <path d="M${cx + 14} 112 L${cx + 2} 177" stroke="${s}" stroke-width="3" opacity="0.75"/>
        <rect x="${cx - 27}" y="165" width="54" height="7" rx="3" fill="${a}" opacity="0.45"/>
      `;
    }
    if (type === 'robe') {
      return `
        <path d="M${left - 5} 106 L${right + 5} 106 L${hemRight + 26} 267 L${hemLeft - 26} 267 Z" fill="${p}" opacity="0.97"/>
        <path d="M${cx - 18} 111 L${cx} 154 L${cx + 18} 111" fill="none" stroke="${s}" stroke-width="4" opacity="0.8"/>
        <path d="M${cx} 154 V264" stroke="${a}" stroke-opacity="0.35" stroke-width="2" stroke-dasharray="4 5"/>
      `;
    }
    if (type === 'patchwork') {
      return `
        <path d="M${left - 6} 106 L${right + 6} 106 L${hemRight + 14} 222 L${hemLeft - 14} 222 Z" fill="${p}"/>
        <rect x="${cx - 24}" y="126" width="20" height="24" fill="${s}" opacity="0.85" transform="rotate(-5 ${cx - 14} 138)"/>
        <rect x="${cx + 5}" y="153" width="22" height="28" fill="#78350f" opacity="0.8" transform="rotate(6 ${cx + 16} 167)"/>
        <rect x="${cx - 8}" y="187" width="24" height="20" fill="${a}" opacity="0.28"/>
        <path d="M${left} 134 H${right} M${hemLeft - 4} 205 H${hemRight + 4}" stroke="#e2e8f0" stroke-opacity="0.22" stroke-width="1.5" stroke-dasharray="4 4"/>
      `;
    }
    if (type === 'drysuit') {
      return `
        <path d="M${left - 2} 106 L${right + 2} 106 L${hemRight + 4} 201 L${hemLeft - 4} 201 Z" fill="${p}"/>
        <path d="M${cx} 106 V198" stroke="${a}" stroke-width="3" opacity="0.65"/>
        <path d="M${left + 4} 137 H${right - 4}" stroke="${s}" stroke-width="6" opacity="0.7"/>
        <circle cx="${cx}" cy="127" r="5" fill="${a}" opacity="0.7"/>
      `;
    }
    if (type === 'scrubs') {
      return `
        <path d="M${left - 4} 107 L${right + 4} 107 L${hemRight + 8} 185 L${hemLeft - 8} 185 Z" fill="${p}"/>
        <path d="M${cx - 15} 109 L${cx} 132 L${cx + 15} 109" fill="none" stroke="${s}" stroke-width="4"/>
        <rect x="${cx + 8}" y="143" width="19" height="17" rx="2" fill="${a}" opacity="0.32"/>
        <path d="M${left + 4} 176 H${right - 4}" stroke="#f8fafc" stroke-opacity="0.25" stroke-width="2"/>
      `;
    }
    if (type === 'armor') {
      return `
        <path d="M${left - 3} 111 L${right + 3} 111 L${hemRight + 7} 188 L${hemLeft - 7} 188 Z" fill="${p}"/>
        <path d="M${cx - 23} 118 H${cx + 23} L${cx + 17} 165 H${cx - 17} Z" fill="${s}" opacity="0.92"/>
        <path d="M${cx - 22} 119 L${cx} 137 L${cx + 22} 119" fill="none" stroke="${a}" stroke-opacity="0.55" stroke-width="2.5"/>
        <path d="M${left - 14} 111 Q${left - 2} 94 ${cx - 10} 106 L${cx - 17} 126 Z" fill="${s}"/>
        <path d="M${right + 14} 111 Q${right + 2} 94 ${cx + 10} 106 L${cx + 17} 126 Z" fill="${s}"/>
      `;
    }
    if (type === 'ghillie') {
      const fringe = [-34, -22, -10, 3, 15, 28].map((off, index) => {
        const x = cx + off;
        const len = 128 + (index % 3) * 16;
        return `<path d="M${x} 105 l${index % 2 ? -8 : 8} ${len} l10 -18" stroke="${index % 2 ? p : s}" stroke-width="7" stroke-linecap="round" opacity="0.88"/>`;
      }).join('');
      return `
        <path d="M${left - 13} 108 L${right + 13} 108 L${hemRight + 20} 224 L${hemLeft - 20} 224 Z" fill="${p}" opacity="0.72"/>
        ${fringe}
        <path d="M${left - 5} 141 H${right + 5}" stroke="${a}" stroke-opacity="0.18" stroke-width="3" stroke-dasharray="3 7"/>
      `;
    }
    if (type === 'forge') {
      return `
        <path d="M${left - 3} 107 L${right + 3} 107 L${hemRight + 10} 229 L${hemLeft - 10} 229 Z" fill="${p}"/>
        <path d="M${cx - 18} 112 H${cx + 18} L${cx + 15} 220 H${cx - 15} Z" fill="${s}" opacity="0.92"/>
        <path d="M${cx - 18} 112 L${cx - 29} 141 M${cx + 18} 112 L${cx + 29} 141" stroke="${a}" stroke-opacity="0.45" stroke-width="3"/>
        <rect x="${cx - 19}" y="164" width="38" height="8" fill="#111827" opacity="0.55"/>
      `;
    }
    if (type === 'vest') {
      return `
        <path d="M${left - 2} 107 L${right + 2} 107 L${hemRight + 5} 180 L${hemLeft - 5} 180 Z" fill="${p}"/>
        <path d="M${cx - 19} 109 L${cx - 8} 178 M${cx + 19} 109 L${cx + 8} 178" stroke="${s}" stroke-width="8" opacity="0.9"/>
        <path d="M${cx - 2} 111 V178" stroke="${a}" stroke-opacity="0.55" stroke-width="2"/>
      `;
    }
    if (type === 'jacket') {
      return `
        <path d="M${left - 2} 107 L${right + 2} 107 L${hemRight + 4} 177 L${hemLeft - 4} 177 Z" fill="${p}"/>
        <path d="M${cx} 107 V176" stroke="${s}" stroke-width="4" opacity="0.8"/>
        <path d="M${left + 7} 119 L${cx - 2} 139 M${right - 7} 119 L${cx + 2} 139" stroke="${a}" stroke-opacity="0.5" stroke-width="2"/>
      `;
    }
    return `
      <path d="M${left - 2} 107 L${right + 2} 107 L${hemRight + 4} 181 L${hemLeft - 4} 181 Z" fill="${p}" opacity="0.94"/>
      <path d="M${cx} 107 V180" stroke="${s}" stroke-width="3" opacity="0.55"/>
      <path d="M${left + 5} 133 H${right - 5}" stroke="${a}" stroke-opacity="0.28" stroke-width="2"/>
    `;
  }

  function headgearSvg(type, cx, colors) {
    const hair = colors.hair;
    const a = colors.accent;
    const secondary = colors.secondary;
    const y = 67;
    if (type === 'brimhat') {
      return `
        <ellipse cx="${cx}" cy="49" rx="33" ry="7" fill="${secondary}"/>
        <path d="M${cx - 17} 49 Q${cx - 13} 28 ${cx + 2} 29 Q${cx + 18} 31 ${cx + 17} 49 Z" fill="${secondary}"/>
        <path d="M${cx - 16} 45 H${cx + 16}" stroke="${a}" stroke-width="3" opacity="0.7"/>
      `;
    }
    if (type === 'beanie') {
      return `
        <path d="M${cx - 19} ${y - 5} Q${cx - 17} 36 ${cx} 33 Q${cx + 18} 36 ${cx + 19} ${y - 5} Q${cx} ${y - 15} ${cx - 19} ${y - 5} Z" fill="${secondary}"/>
        <path d="M${cx - 19} ${y - 7} H${cx + 19}" stroke="${a}" stroke-width="4" opacity="0.68"/>
      `;
    }
    if (type === 'wrap') {
      return `
        <path d="M${cx - 22} 52 Q${cx - 15} 30 ${cx + 4} 34 Q${cx + 24} 38 ${cx + 22} 63 L${cx + 16} 82 Q${cx} 73 ${cx - 18} 82 L${cx - 23} 64 Z" fill="${colors.primary}"/>
        <path d="M${cx - 21} 55 C${cx - 5} 48 ${cx + 7} 48 ${cx + 22} 56" fill="none" stroke="${a}" stroke-width="2.5" opacity="0.68"/>
        <path d="M${cx + 14} 75 L${cx + 29} 94 L${cx + 18} 96" fill="${colors.primary}" opacity="0.9"/>
      `;
    }
    if (type === 'coif' || type === 'hood') {
      const long = type === 'hood';
      return `
        <path d="M${cx - 27} 65 Q${cx - 24} 30 ${cx} 26 Q${cx + 25} 30 ${cx + 27} 65 ${long ? `L${cx + 23} 106 Q${cx} 95 ${cx - 23} 106` : `L${cx + 18} 84 Q${cx} 78 ${cx - 18} 84`} Z" fill="${colors.primary}"/>
        <path d="M${cx - 17} 63 Q${cx - 15} 42 ${cx} 40 Q${cx + 15} 42 ${cx + 17} 63" fill="none" stroke="${a}" stroke-opacity="0.32" stroke-width="3"/>
      `;
    }
    if (type === 'goggles') {
      return `
        <path d="M${cx - 18} 48 Q${cx} 38 ${cx + 18} 48" fill="none" stroke="${hair}" stroke-width="8" stroke-linecap="round"/>
        <path d="M${cx - 22} 54 H${cx + 22}" stroke="#111827" stroke-width="4"/>
        <circle cx="${cx - 10}" cy="54" r="7" fill="${a}" opacity="0.72" stroke="#0f172a" stroke-width="2"/>
        <circle cx="${cx + 10}" cy="54" r="7" fill="${a}" opacity="0.72" stroke="#0f172a" stroke-width="2"/>
      `;
    }
    if (type === 'gasmask') {
      return `
        <path d="M${cx - 18} 48 Q${cx} 35 ${cx + 18} 48" fill="none" stroke="${hair}" stroke-width="8" stroke-linecap="round"/>
        <path d="M${cx - 16} 63 Q${cx} 54 ${cx + 16} 63 L${cx + 12} 82 Q${cx} 90 ${cx - 12} 82 Z" fill="#1f2937"/>
        <circle cx="${cx - 8}" cy="65" r="5" fill="${a}" opacity="0.6"/>
        <circle cx="${cx + 8}" cy="65" r="5" fill="${a}" opacity="0.6"/>
        <rect x="${cx - 6}" y="76" width="12" height="12" rx="3" fill="#374151"/>
        <path d="M${cx - 3} 79 h6 M${cx - 3} 83 h6" stroke="#94a3b8" stroke-width="1"/>
      `;
    }
    if (type === 'helmet') {
      return `
        <path d="M${cx - 22} 58 Q${cx - 19} 31 ${cx} 29 Q${cx + 20} 31 ${cx + 22} 58 L${cx + 18} 64 H${cx - 18} Z" fill="${colors.primary}"/>
        <path d="M${cx - 18} 56 H${cx + 18}" stroke="${a}" stroke-width="3" opacity="0.7"/>
      `;
    }
    return `
      <path d="M${cx - 18} 54 Q${cx - 15} 34 ${cx + 1} 35 Q${cx + 18} 37 ${cx + 18} 57 Q${cx + 8} 47 ${cx - 1} 48 Q${cx - 12} 49 ${cx - 18} 54 Z" fill="${hair}"/>
    `;
  }

  function accessorySvg(type, cx, shape, colors) {
    const a = colors.accent;
    const s = colors.secondary;
    const left = cx - shape.shoulder / 2;
    const right = cx + shape.shoulder / 2;
    if (type === 'satchel') {
      return `
        <path d="M${left - 4} 111 L${cx + 22} 190" stroke="#0f172a" stroke-width="5" opacity="0.72"/>
        <path d="M${left - 4} 111 L${cx + 22} 190" stroke="${a}" stroke-width="2" opacity="0.65"/>
        <rect x="${cx + 12}" y="177" width="28" height="24" rx="4" fill="#2f241b" stroke="${a}" stroke-opacity="0.35"/>
      `;
    }
    if (type === 'lantern') {
      return `
        <path d="M${cx - 34} 174 v21" stroke="#334155" stroke-width="2"/>
        <rect x="${cx - 42}" y="194" width="16" height="22" rx="4" fill="#111827" stroke="${a}" stroke-opacity="0.55"/>
        <circle cx="${cx - 34}" cy="205" r="7" fill="${a}" opacity="0.58"/>
        <circle cx="${cx - 34}" cy="205" r="15" fill="${a}" opacity="0.1"/>
      `;
    }
    if (type === 'rod') {
      return `<path d="M${cx + 37} 128 L${cx + 47} 231" stroke="${a}" stroke-width="3"/><circle cx="${cx + 37}" cy="128" r="4" fill="${a}"/>`;
    }
    if (type === 'cables') {
      return `
        <path d="M${left + 2} 114 C${cx - 12} 151 ${cx + 16} 149 ${right - 2} 115" fill="none" stroke="${a}" stroke-width="3" opacity="0.7"/>
        <path d="M${cx - 22} 119 C${cx - 5} 171 ${cx + 22} 171 ${cx + 29} 201" fill="none" stroke="#64748b" stroke-width="2.5" opacity="0.82"/>
        <circle cx="${cx + 29}" cy="201" r="4" fill="${a}"/>
      `;
    }
    if (type === 'vials') {
      return `
        <path d="M${left + 3} 113 L${right - 4} 181" stroke="#111827" stroke-width="6" opacity="0.75"/>
        ${[0, 1, 2].map((n) => `<rect x="${cx - 14 + n * 12}" y="${135 + n * 10}" width="7" height="13" rx="2" fill="${n % 2 ? '#4ade80' : a}" opacity="0.85" transform="rotate(-31 ${cx - 10 + n * 12} ${141 + n * 10})"/>`).join('')}
      `;
    }
    if (type === 'harness') {
      return `
        <path d="M${cx - 22} 111 L${cx - 8} 188 M${cx + 22} 111 L${cx + 8} 188 M${cx - 24} 153 H${cx + 24}" stroke="#111827" stroke-width="5" opacity="0.76"/>
        <path d="M${cx - 22} 111 L${cx - 8} 188 M${cx + 22} 111 L${cx + 8} 188 M${cx - 24} 153 H${cx + 24}" stroke="${a}" stroke-width="1.6" opacity="0.55"/>
        <rect x="${cx - 8}" y="148" width="16" height="10" rx="2" fill="#475569"/>
      `;
    }
    if (type === 'prosthetic') {
      return `
        <path d="M${cx + shape.shoulder / 2 - 2} 118 L${cx + shape.shoulder / 2 + 13} 158 L${cx + shape.shoulder / 2 + 5} 188" fill="none" stroke="#8ba3b8" stroke-width="10" stroke-linecap="round"/>
        <path d="M${cx + shape.shoulder / 2 + 3} 137 l10 2 M${cx + shape.shoulder / 2 + 8} 169 l9 1" stroke="${a}" stroke-width="2" opacity="0.75"/>
      `;
    }
    if (type === 'grindstone') {
      return `
        <circle cx="${cx - 39}" cy="148" r="15" fill="#334155" stroke="${a}" stroke-opacity="0.4" stroke-width="2"/>
        <circle cx="${cx - 39}" cy="148" r="6" fill="#0f172a"/>
        <path d="M${cx - 39} 133 v-11" stroke="#64748b" stroke-width="3"/>
      `;
    }
    if (type === 'bellclub') {
      return `
        <path d="M${cx - 31} 178 q8 8 18 4" fill="none" stroke="${a}" stroke-width="2"/>
        <path d="M${cx - 28} 181 l-4 13 h13 l-3 -13" fill="#b08d57" opacity="0.9"/>
      `;
    }
    if (type === 'diviningrod') {
      return `
        <path d="M${cx + 38} 173 l18 -20 M${cx + 38} 173 l23 -7 M${cx + 38} 173 l-5 31" stroke="#a16207" stroke-width="2.5" stroke-linecap="round"/>
        <circle cx="${cx + 38}" cy="173" r="3" fill="${a}"/>
      `;
    }
    if (type === 'toolbelt') {
      return `
        <path d="M${cx - 28} 176 H${cx + 28}" stroke="#111827" stroke-width="8"/>
        ${[-21, -5, 12].map((off, index) => `<rect x="${cx + off}" y="171" width="13" height="16" rx="2" fill="${index === 1 ? a : '#475569'}" opacity="${index === 1 ? 0.7 : 0.95}"/>`).join('')}
      `;
    }
    if (type === 'canteens') {
      return `
        <path d="M${cx - 27} 176 H${cx + 27}" stroke="#111827" stroke-width="6"/>
        <circle cx="${cx - 22}" cy="184" r="7" fill="#53644a" stroke="${a}" stroke-opacity="0.28"/>
        <circle cx="${cx + 23}" cy="184" r="7" fill="#53644a" stroke="${a}" stroke-opacity="0.28"/>
      `;
    }
    return '';
  }

  function propSvg(type, cx, shape, colors) {
    const a = colors.accent;
    const hx = cx + shape.shoulder / 2 + 5;
    const hy = 184;
    const metal = '#aeb8c5';
    const dark = '#1f2937';
    const wood = '#7c4a24';

    if (type === 'shiv') {
      return `<path d="M${hx - 3} ${hy} L${hx + 24} ${hy - 39}" stroke="${dark}" stroke-width="4"/><path d="M${hx + 22} ${hy - 43} L${hx + 38} ${hy - 55} L${hx + 30} ${hy - 35} Z" fill="${metal}"/>`;
    }
    if (type === 'bow') {
      return `<path d="M${cx - 55} 112 Q${cx - 86} 178 ${cx - 51} 246" fill="none" stroke="${wood}" stroke-width="5"/><path d="M${cx - 55} 112 L${cx - 51} 246" stroke="#dbeafe" stroke-width="1.4" opacity="0.8"/><path d="M${cx - 57} 177 H${cx - 20}" stroke="${a}" stroke-width="2"/><path d="M${cx - 20} 177 l-9 -4 v8 Z" fill="${metal}"/>`;
    }
    if (type === 'iceaxe') {
      return `<path d="M${hx - 4} ${hy + 8} L${hx + 25} ${hy - 55}" stroke="${wood}" stroke-width="4"/><path d="M${hx + 13} ${hy - 50} Q${hx + 35} ${hy - 66} ${hx + 48} ${hy - 52}" fill="none" stroke="${metal}" stroke-width="5"/><path d="M${hx + 14} ${hy - 50} L${hx + 4} ${hy - 62}" stroke="${metal}" stroke-width="4"/>`;
    }
    if (type === 'katar') {
      return `<path d="M${hx - 8} ${hy - 4} h26" stroke="${dark}" stroke-width="5"/><path d="M${hx + 15} ${hy - 8} L${hx + 54} ${hy - 13} L${hx + 21} ${hy + 4} Z" fill="${metal}"/><path d="M${hx + 10} ${hy - 14} v22" stroke="${a}" stroke-width="3"/>`;
    }
    if (type === 'carbine' || type === 'rifle' || type === 'shotgun' || type === 'bangstick') {
      const long = type === 'rifle' || type === 'bangstick';
      const len = long ? 68 : type === 'shotgun' ? 58 : 51;
      return `
        <path d="M${hx - 12} ${hy + 1} L${hx + len} ${hy - 38}" stroke="${dark}" stroke-width="${type === 'shotgun' ? 8 : 6}" stroke-linecap="round"/>
        <path d="M${hx - 15} ${hy + 3} l-17 15 l15 7 l12 -14" fill="${wood}"/>
        <path d="M${hx + 16} ${hy - 15} l-5 16" stroke="${dark}" stroke-width="4"/>
        <path d="M${hx + len - 7} ${hy - 38} l12 -6" stroke="${metal}" stroke-width="3"/>
        ${type === 'carbine' ? `<rect x="${hx + 14}" y="${hy - 17}" width="13" height="7" fill="${a}" opacity="0.65" transform="rotate(-30 ${hx + 20} ${hy - 13})"/>` : ''}
        ${type === 'shotgun' ? `<path d="M${hx + 19} ${hy - 14} h19" stroke="${metal}" stroke-width="4"/>` : ''}
      `;
    }
    if (type === 'baton') {
      return `<path d="M${hx - 3} ${hy + 5} L${hx + 24} ${hy - 55}" stroke="${dark}" stroke-width="7"/><path d="M${hx + 2} ${hy - 10} L${hx + 24} ${hy - 55}" stroke="${a}" stroke-width="3" opacity="0.85"/><path d="M${hx + 14} ${hy - 36} l9 5 M${hx + 18} ${hy - 45} l-8 -5" stroke="#e0f2fe" stroke-width="1.5"/>`;
    }
    if (type === 'mace') {
      return `<path d="M${hx - 4} ${hy + 7} L${hx + 26} ${hy - 46}" stroke="${wood}" stroke-width="6"/><circle cx="${hx + 29}" cy="${hy - 51}" r="13" fill="${dark}"/><path d="M${hx + 29} ${hy - 68} v34 M${hx + 12} ${hy - 51} h34 M${hx + 17} ${hy - 63} l24 24 M${hx + 41} ${hy - 63} l-24 24" stroke="${metal}" stroke-width="3"/>`;
    }
    if (type === 'poker') {
      return `<path d="M${hx - 2} ${hy + 3} L${hx + 38} ${hy - 60}" stroke="#7f1d1d" stroke-width="4"/><path d="M${hx + 38} ${hy - 60} q12 -9 17 4" fill="none" stroke="${a}" stroke-width="3"/><circle cx="${hx + 35}" cy="${hy - 56}" r="4" fill="#fb923c" opacity="0.85"/>`;
    }
    if (type === 'whipspear') {
      return `<path d="M${hx - 5} ${hy + 8} L${hx + 52} ${hy - 72}" stroke="${wood}" stroke-width="3.5"/><path d="M${hx + 52} ${hy - 72} l16 -4 l-10 13 Z" fill="${metal}"/><path d="M${hx + 9} ${hy - 12} C${hx + 30} ${hy - 4} ${hx + 25} ${hy + 27} ${hx + 48} ${hy + 15}" fill="none" stroke="${a}" stroke-width="2" opacity="0.75"/>`;
    }
    if (type === 'harpoon') {
      return `<path d="M${hx - 8} ${hy + 11} L${hx + 51} ${hy - 62}" stroke="#475569" stroke-width="4"/><path d="M${hx + 51} ${hy - 62} l18 -6 l-11 15 Z" fill="${metal}"/><path d="M${hx + 49} ${hy - 58} l-13 8" stroke="${metal}" stroke-width="2"/><path d="M${hx - 3} ${hy + 4} q-15 20 3 37" fill="none" stroke="${a}" stroke-width="1.8" stroke-dasharray="3 3"/>`;
    }
    if (type === 'dart') {
      return `<path d="M${hx - 2} ${hy} L${hx + 35} ${hy - 25}" stroke="${metal}" stroke-width="3"/><path d="M${hx + 35} ${hy - 25} l11 -2 l-8 8 Z" fill="${a}"/><path d="M${hx + 2} ${hy - 2} l-8 -7 M${hx + 5} ${hy + 1} l-9 5" stroke="#4ade80" stroke-width="2"/>`;
    }
    if (type === 'bellclub') {
      return `<path d="M${hx - 2} ${hy + 5} L${hx + 29} ${hy - 43}" stroke="${wood}" stroke-width="8"/><path d="M${hx + 23} ${hy - 62} q20 5 15 28 q-19 3 -27 -10 Z" fill="#b08d57"/><circle cx="${hx + 35}" cy="${hy - 33}" r="3" fill="${a}"/>`;
    }
    if (type === 'javelin') {
      return `<path d="M${hx - 14} ${hy + 26} L${hx + 54} ${hy - 82}" stroke="${wood}" stroke-width="3.5"/><path d="M${hx + 54} ${hy - 82} l15 -4 l-8 14 Z" fill="${metal}"/><path d="M${hx + 34} ${hy - 55} l-11 -2 M${hx + 38} ${hy - 60} l-10 -5" stroke="${a}" stroke-width="2"/>`;
    }
    if (type === 'needle') {
      return `<path d="M${hx - 2} ${hy} L${hx + 43} ${hy - 49}" stroke="${metal}" stroke-width="2.5"/><circle cx="${hx + 4}" cy="${hy - 4}" r="4" fill="none" stroke="${a}" stroke-width="1.5"/><path d="M${hx + 26} ${hy - 30} l8 8" stroke="#e879f9" stroke-width="1.6"/>`;
    }
    if (type === 'arcpistol') {
      return `<path d="M${hx - 6} ${hy} h31 l9 -11 h17" fill="none" stroke="${dark}" stroke-width="7" stroke-linejoin="round"/><path d="M${hx + 1} ${hy + 1} l-7 18 h12 l6 -15" fill="${dark}"/><path d="M${hx + 34} ${hy - 16} l10 -5" stroke="${a}" stroke-width="3"/><path d="M${hx + 17} ${hy - 7} l7 7 l5 -10" fill="none" stroke="${a}" stroke-width="1.6"/>`;
    }
    if (type === 'pulaski') {
      return `<path d="M${hx - 5} ${hy + 9} L${hx + 28} ${hy - 53}" stroke="${wood}" stroke-width="5"/><path d="M${hx + 14} ${hy - 52} q22 -15 36 3 q-19 2 -31 12" fill="${metal}"/><path d="M${hx + 17} ${hy - 51} l-9 -16" stroke="${metal}" stroke-width="5"/>`;
    }
    if (type === 'kukri') {
      return `<path d="M${hx - 2} ${hy} L${hx + 15} ${hy - 15}" stroke="${dark}" stroke-width="5"/><path d="M${hx + 13} ${hy - 17} C${hx + 48} ${hy - 37} ${hx + 48} ${hy - 3} ${hx + 24} ${hy + 5} C${hx + 38} ${hy - 7} ${hx + 33} ${hy - 22} ${hx + 13} ${hy - 17} Z" fill="${metal}"/>`;
    }
    if (type === 'flare') {
      return `<path d="M${hx - 5} ${hy} h26 l8 -10 h16" fill="none" stroke="${dark}" stroke-width="7"/><path d="M${hx + 1} ${hy + 1} l-6 15 h11 l5 -13" fill="${dark}"/><circle cx="${hx + 50}" cy="${hy - 17}" r="5" fill="${a}"/><path d="M${hx + 50} ${hy - 29} v-10 M${hx + 50} ${hy - 5} v9 M${hx + 39} ${hy - 17} h-9 M${hx + 61} ${hy - 17} h9 M${hx + 42} ${hy - 25} l-7 -7 M${hx + 58} ${hy - 25} l7 -7" stroke="${a}" stroke-width="2" opacity="0.8"/>`;
    }
    return '';
  }

  function effectSvg(type, cx, color, front = false) {
    if (type === 'glowTrim' && front) {
      return `<path d="M${cx - 25} 110 L${cx - 15} 178 M${cx + 25} 110 L${cx + 15} 178" stroke="${color}" stroke-width="1.8" opacity="0.85" stroke-dasharray="5 5"/><circle cx="${cx}" cy="151" r="3" fill="${color}"/>`;
    }
    if (type === 'floatingLight' && front) {
      return `<circle cx="${cx - 51}" cy="105" r="18" fill="${color}" opacity="0.08"/><circle cx="${cx - 51}" cy="105" r="7" fill="${color}" opacity="0.75"/><path d="M${cx - 51} 92 v-9 M${cx - 51} 118 v9 M${cx - 64} 105 h-8 M${cx - 38} 105 h8" stroke="${color}" stroke-width="1.5" opacity="0.55"/>`;
    }
    if (type === 'heatAura' && !front) {
      return `<path d="M${cx - 42} 245 C${cx - 59} 198 ${cx - 31} 176 ${cx - 43} 131 M${cx + 43} 248 C${cx + 61} 204 ${cx + 34} 174 ${cx + 45} 132" fill="none" stroke="#fb923c" stroke-width="4" opacity="0.12"/><path d="M${cx - 54} 231 C${cx - 68} 195 ${cx - 45} 171 ${cx - 53} 143" fill="none" stroke="${color}" stroke-width="2" opacity="0.16"/>`;
    }
    if (type === 'coldAura' && front) {
      return `${[[-45,132], [47,122], [-53,205], [52,218], [0,91]].map(([x, y]) => `<path d="M${cx + x} ${y} l5 9 M${cx + x + 5} ${y} l-5 9" stroke="#dbeafe" stroke-width="1.4" opacity="0.72"/>`).join('')}`;
    }
    if (type === 'static' && front) {
      return `<path d="M${cx - 51} 128 l10 -8 l-3 13 l11 -7 M${cx + 49} 154 l-11 -8 l4 13 l-12 -6" fill="none" stroke="${color}" stroke-width="2" opacity="0.85"/>`;
    }
    if (type === 'shadow' && !front) {
      return `<ellipse cx="${cx}" cy="257" rx="59" ry="39" fill="#000000" opacity="0.22"/>`;
    }
    return '';
  }

  function characterSVG(character, detail = false) {
    const v = character.visual || {};
    const shape = SHAPES[v.bodyShape] || SHAPES.average;
    const colors = {
      skin: safeColor(v.skin, '#b98762'),
      hair: safeColor(v.hair, '#1f2937'),
      primary: safeColor(v.primary, '#334155'),
      secondary: safeColor(v.secondary, '#1e293b'),
      accent: safeColor(v.accent || character.accent, zoneColor(character.zone))
    };
    const uid = `char-${svgSerial++}`;
    const cx = 120;
    const color = zoneColor(character.zone);
    const scale = shape.scale || 1;
    const verticalShift = scale < 1 ? 17 * (1 - scale) : -8 * (scale - 1);
    const sw = shape.shoulder;
    const hip = shape.hip;
    const left = cx - sw / 2;
    const right = cx + sw / 2;
    const legL = cx - hip / 2;
    const legR = cx + hip / 2;
    const skin = colors.skin;

    return `
      <svg class="portrait-svg" viewBox="0 0 240 320" role="img" aria-label="Procedural silhouette preview for ${escapeHtml(character.name)}" xmlns="http://www.w3.org/2000/svg">
        <defs>
          <linearGradient id="${uid}-sheen" x1="0" x2="1" y1="0" y2="1">
            <stop offset="0" stop-color="#ffffff" stop-opacity="0.14"/>
            <stop offset="0.45" stop-color="#ffffff" stop-opacity="0.02"/>
            <stop offset="1" stop-color="#000000" stop-opacity="0.18"/>
          </linearGradient>
        </defs>
        ${backdropSvg(character.zone, color, uid)}
        ${effectSvg(v.effect, cx, colors.accent, false)}
        <g transform="translate(120 286) scale(${scale}) translate(-120 -286)">
          <path d="M${legL + 2} 184 L${legL - 5} 238 L${legL - 2} 286 L${legL + 13} 286 L${legL + 17} 238 L${cx - 2} 184 Z" fill="#172033"/>
          <path d="M${legR - 2} 184 L${legR + 5} 238 L${legR + 2} 286 L${legR - 13} 286 L${legR - 17} 238 L${cx + 2} 184 Z" fill="#141c2c"/>
          <path d="M${legL - 5} 284 h22 q5 0 6 7 h-31 q0 -5 3 -7 Z" fill="#0b1020"/>
          <path d="M${legR - 17} 284 h22 q5 0 6 7 h-31 q0 -5 3 -7 Z" fill="#0b1020"/>
          <path d="M${cx - 8} 88 h16 v25 h-16 Z" fill="${skin}"/>
          <path d="M${left} 107 L${right} 107 L${cx + hip / 2} 187 L${cx - hip / 2} 187 Z" fill="${colors.secondary}"/>
          <path d="M${left + 2} 116 L${left - 10} 158 L${left - 5} 197" fill="none" stroke="${colors.primary}" stroke-width="${shape.arm + 5}" stroke-linecap="round"/>
          <path d="M${right - 2} 116 L${right + 10} 158 L${right + 5} 185" fill="none" stroke="${colors.primary}" stroke-width="${shape.arm + 5}" stroke-linecap="round"/>
          <circle cx="${left - 5}" cy="199" r="6" fill="${skin}"/>
          <circle cx="${right + 5}" cy="187" r="6" fill="${skin}"/>
          ${outerwearSvg(v.outerwear, cx, shape, colors)}
          ${accessorySvg(v.accessory, cx, shape, colors)}
          <ellipse cx="${cx}" cy="68" rx="19" ry="24" fill="${skin}"/>
          <path d="M${cx - 14} 75 Q${cx} 88 ${cx + 14} 75 L${cx + 11} 87 Q${cx} 94 ${cx - 11} 87 Z" fill="${skin}" opacity="0.92"/>
          <path d="M${cx - 8} 69 h4 M${cx + 4} 69 h4" stroke="#111827" stroke-width="1.8" stroke-linecap="round" opacity="0.8"/>
          ${headgearSvg(v.headgear, cx, colors)}
          ${propSvg(v.prop, cx, shape, colors)}
          ${effectSvg(v.effect, cx, colors.accent, true)}
          <path d="M${left} 107 L${right} 107 L${cx + hip / 2} 187 L${cx - hip / 2} 187 Z" fill="url(#${uid}-sheen)" opacity="0.5"/>
        </g>
      </svg>
    `;
  }

  /* ------------------------------------------------------------------------- */
  /* Procedural armory icons                                                   */
  /* ------------------------------------------------------------------------- */

  function itemGlyphSvg(icon, color) {
    const metal = '#b8c2cf';
    const dark = '#1f2937';
    const wood = '#7c4a24';
    const cloth = '#9f7a4d';
    const glow = color;

    const shaft = (x1, y1, x2, y2, width = 6) => `<path d="M${x1} ${y1} L${x2} ${y2}" stroke="${wood}" stroke-width="${width}" stroke-linecap="round"/>`;
    const metalStroke = (x1, y1, x2, y2, width = 5) => `<path d="M${x1} ${y1} L${x2} ${y2}" stroke="${metal}" stroke-width="${width}" stroke-linecap="round"/>`;

    switch (icon) {
      case 'blade':
        return `${shaft(76,118,96,91,7)}<path d="M94 92 L137 38 L119 86 Z" fill="${metal}"/><path d="M83 105 l18 -6" stroke="${dark}" stroke-width="5"/><path d="M105 80 l18 -24" stroke="#f8fafc" stroke-width="1.5" opacity="0.65"/>`;
      case 'pan':
        return `<circle cx="92" cy="72" r="43" fill="${dark}" stroke="${metal}" stroke-width="6"/><circle cx="92" cy="72" r="28" fill="#0f172a" stroke="#475569" stroke-width="3"/><path d="M126 94 L164 126" stroke="${dark}" stroke-width="13" stroke-linecap="round"/><path d="M126 94 L164 126" stroke="${metal}" stroke-width="4" stroke-linecap="round" opacity="0.5"/>`;
      case 'kukri':
        return `${shaft(58,116,82,92,7)}<path d="M80 94 C129 63 151 86 111 119 C128 100 113 87 80 94 Z" fill="${metal}"/><path d="M89 91 C115 79 130 83 130 90" fill="none" stroke="#f8fafc" stroke-width="1.4" opacity="0.55"/>`;
      case 'club':
        return `<path d="M72 128 L116 58 q8 -14 21 -5 q11 8 3 21 L98 134 Z" fill="#536273"/><path d="M98 84 l27 15 M88 105 l27 15" stroke="#2f3b4d" stroke-width="4"/><path d="M113 53 l8 -14 M127 55 l11 -9 M139 64 l14 -3" stroke="${glow}" stroke-width="2" opacity="0.8"/>`;
      case 'saw':
        return `<path d="M50 105 C86 51 137 49 161 77 C124 76 96 96 73 126 Z" fill="${metal}"/><path d="M73 126 l8 -13 l7 11 l8 -13 l7 11 l8 -13 l7 10" fill="none" stroke="${dark}" stroke-width="3"/><rect x="43" y="101" width="28" height="28" rx="7" fill="${wood}" transform="rotate(-35 57 115)"/>`;
      case 'maul':
        return `${shaft(100,132,100,45,8)}<path d="M100 48 L61 28 M100 48 L139 28 M100 48 V17" stroke="${dark}" stroke-width="11" stroke-linecap="round"/><path d="M61 28 l-11 -11 M139 28 l11 -11 M100 17 v-9" stroke="${metal}" stroke-width="8" stroke-linecap="round"/><circle cx="100" cy="48" r="12" fill="${metal}"/>`;
      case 'dirk':
        return `<path d="M72 119 C85 76 105 51 134 34 C121 73 105 99 72 119 Z" fill="${metal}"/><path d="M94 126 C108 92 129 73 153 62 C141 94 125 115 94 126 Z" fill="#d7dee8" opacity="0.9"/>${shaft(63,128,83,105,6)}${shaft(86,134,105,114,6)}`;
      case 'bow':
        return `<path d="M82 24 Q43 79 82 137" fill="none" stroke="${wood}" stroke-width="7"/><path d="M82 24 L82 137" stroke="#e2e8f0" stroke-width="1.8"/><path d="M52 80 H142" stroke="${metal}" stroke-width="3"/><path d="M142 80 l-13 -6 v12 Z" fill="${metal}"/><path d="M67 80 h-15" stroke="${glow}" stroke-width="4"/>`;
      case 'crossbow':
        return `<path d="M53 55 Q99 24 146 55" fill="none" stroke="${wood}" stroke-width="6"/><path d="M53 55 L146 55" stroke="#e2e8f0" stroke-width="1.5"/><path d="M100 46 L100 126" stroke="${dark}" stroke-width="10" stroke-linecap="round"/><path d="M100 50 L147 50" stroke="${metal}" stroke-width="3"/><path d="M147 50 l-10 -5 v10 Z" fill="${glow}"/><path d="M84 72 h32" stroke="${glow}" stroke-width="3" opacity="0.75"/>`;
      case 'sling':
        return `<path d="M99 132 V78 M99 78 L67 45 M99 78 L132 45" stroke="${wood}" stroke-width="8" stroke-linecap="round"/><path d="M67 45 C83 66 116 66 132 45" fill="none" stroke="${dark}" stroke-width="4"/><circle cx="100" cy="65" r="9" fill="${metal}"/><circle cx="146" cy="112" r="6" fill="${glow}" opacity="0.8"/><circle cx="55" cy="114" r="4" fill="#94a3b8"/>`;
      case 'kunai':
        return [0, 1, 2].map((n) => `<g transform="translate(${58 + n * 34} ${49 + n * 12}) rotate(${-18 + n * 13})"><path d="M0 0 L22 40 L8 38 L-5 36 Z" fill="${metal}"/><rect x="3" y="36" width="8" height="24" fill="${dark}"/><circle cx="7" cy="66" r="6" fill="none" stroke="${glow}" stroke-width="3"/></g>`).join('');
      case 'longbow':
        return `<path d="M91 14 Q49 80 91 146" fill="none" stroke="#d7dee8" stroke-width="6"/><path d="M91 14 L91 146" stroke="${glow}" stroke-width="1.7" opacity="0.85"/><path d="M61 80 H146" stroke="${metal}" stroke-width="2.8"/><path d="M146 80 l-12 -5 v10 Z" fill="${glow}"/><path d="M83 25 q16 9 0 18 M83 134 q16 -9 0 -18" fill="none" stroke="${glow}" stroke-width="2" opacity="0.7"/>`;
      case 'pistol':
        return `<path d="M59 75 H126 q17 0 26 12 h-75" fill="none" stroke="${dark}" stroke-width="13" stroke-linejoin="round"/><path d="M73 84 l-14 43 h24 l15 -41" fill="${dark}"/><circle cx="82" cy="78" r="14" fill="#374151" stroke="${metal}" stroke-width="3"/><path d="M130 76 h29" stroke="${metal}" stroke-width="5"/>`;
      case 'shotgun':
        return `<path d="M38 83 L154 53" stroke="${dark}" stroke-width="12" stroke-linecap="round"/><path d="M44 82 l-20 24 l25 8 l19 -25" fill="${wood}"/><path d="M87 70 l31 -8" stroke="${metal}" stroke-width="5"/><path d="M91 82 h34" stroke="${wood}" stroke-width="8" stroke-linecap="round"/><path d="M149 52 l17 -4" stroke="${metal}" stroke-width="4"/>`;
      case 'rifle':
        return `<path d="M42 88 L158 46" stroke="#334155" stroke-width="9" stroke-linecap="round"/><path d="M48 87 l-22 25 l28 8 l19 -26" fill="${wood}"/><path d="M92 70 l-7 25" stroke="${dark}" stroke-width="5"/><path d="M103 64 l18 -5" stroke="${glow}" stroke-width="4" opacity="0.75"/><path d="M153 46 l18 -6" stroke="${metal}" stroke-width="3"/>`;
      case 'carbine':
        return `<path d="M55 82 L148 53" stroke="${dark}" stroke-width="10" stroke-linecap="round"/><path d="M59 82 l-18 22 l24 7 l16 -23" fill="#3f3f46"/><path d="M91 70 l-5 24" stroke="${dark}" stroke-width="5"/><rect x="103" y="58" width="25" height="10" fill="${glow}" opacity="0.7" transform="rotate(-15 115 63)"/><path d="M145 53 l16 -5" stroke="${metal}" stroke-width="3"/>`;
      case 'flare':
        return `<path d="M61 91 h55 l13 -17 h31" fill="none" stroke="${dark}" stroke-width="12" stroke-linejoin="round"/><path d="M72 93 l-10 34 h22 l9 -31" fill="${dark}"/><circle cx="153" cy="68" r="8" fill="${glow}"/><path d="M153 48 v-16 M153 88 v15 M132 68 h-16 M174 68 h16 M138 53 l-11 -11 M168 53 l11 -11 M138 83 l-11 11 M168 83 l11 11" stroke="${glow}" stroke-width="3" opacity="0.78"/>`;
      case 'snare':
        return `<ellipse cx="101" cy="91" rx="54" ry="33" fill="none" stroke="${cloth}" stroke-width="7"/><ellipse cx="101" cy="91" rx="34" ry="19" fill="none" stroke="${glow}" stroke-width="2" opacity="0.55" stroke-dasharray="5 5"/><path d="M145 108 C164 125 154 141 135 132" fill="none" stroke="${cloth}" stroke-width="5"/><path d="M57 73 l-17 -17 M60 108 l-20 12" stroke="${metal}" stroke-width="4"/>`;
      case 'thumper':
        return `<path d="M99 39 L124 126 H75 Z" fill="${dark}" stroke="${metal}" stroke-width="4"/><rect x="88" y="72" width="23" height="35" rx="5" fill="${glow}" opacity="0.68"/><path d="M55 119 q45 -24 90 0 M43 132 q57 -34 114 0" fill="none" stroke="${glow}" stroke-width="2.5" opacity="0.55"/><path d="M99 39 v-20" stroke="${metal}" stroke-width="5"/>`;
      case 'charge':
        return `<rect x="62" y="58" width="78" height="62" rx="9" fill="#713f12" stroke="${metal}" stroke-width="4"/><rect x="76" y="72" width="50" height="18" rx="3" fill="#111827"/><path d="M82 81 h12 l7 -7 l8 14 l7 -7 h10" fill="none" stroke="${glow}" stroke-width="2"/><path d="M140 72 C157 53 166 69 151 82" fill="none" stroke="#f8fafc" stroke-width="2"/><circle cx="151" cy="82" r="4" fill="${glow}"/>`;
      case 'net':
        return `<rect x="67" y="78" width="45" height="52" rx="9" fill="${dark}" stroke="${metal}" stroke-width="4"/><path d="M89 78 V48" stroke="${metal}" stroke-width="5"/><path d="M91 48 C130 25 159 50 151 88 C130 75 111 76 91 96" fill="none" stroke="${glow}" stroke-width="2.5"/><path d="M101 49 l44 31 M117 41 l31 32 M92 68 l48 20 M100 91 l42 -47 M116 96 l31 -55" stroke="${glow}" stroke-width="1.2" opacity="0.72"/>`;
      case 'beacon':
        return `<path d="M100 45 v72 M100 72 L65 132 M100 72 L135 132" stroke="${metal}" stroke-width="5" stroke-linecap="round"/><circle cx="100" cy="39" r="18" fill="${glow}" opacity="0.72"/><circle cx="100" cy="39" r="31" fill="${glow}" opacity="0.1"/><path d="M100 12 v-8 M100 74 v9 M73 39 h-9 M127 39 h9" stroke="${glow}" stroke-width="3" opacity="0.6"/>`;
      case 'whip':
        return `<path d="M60 117 C75 61 142 52 145 91 C147 119 104 119 109 91 C113 69 139 82 129 98" fill="none" stroke="${cloth}" stroke-width="7" stroke-linecap="round"/><path d="M60 117 l-15 18" stroke="${wood}" stroke-width="9" stroke-linecap="round"/><path d="M129 98 l25 17" stroke="${glow}" stroke-width="3" opacity="0.7"/>`;
      case 'caster':
        return `<path d="M55 92 L126 55 L151 69 L87 111 Z" fill="${dark}" stroke="${metal}" stroke-width="4"/><path d="M105 67 l17 -29 l11 32 Z" fill="${glow}" opacity="0.75"/><path d="M127 71 l25 -17 l-4 29 Z" fill="#dbeafe" opacity="0.7"/> <path d="M76 105 l-17 24 h22 l13 -20" fill="${dark}"/>`;
      case 'katar':
        return `<path d="M62 101 h47" stroke="${dark}" stroke-width="8"/><path d="M105 96 L162 75 L121 112 Z" fill="${metal}"/><path d="M93 84 v38 M73 86 v34" stroke="${glow}" stroke-width="4"/><path d="M118 110 C142 128 157 117 163 96" fill="none" stroke="${glow}" stroke-width="2" opacity="0.7"/>`;
      case 'cannon':
        return `<path d="M48 88 L126 57 q35 -8 42 18 q-3 24 -36 23 L62 116 Z" fill="${dark}" stroke="${metal}" stroke-width="5"/><circle cx="139" cy="75" r="24" fill="#111827" stroke="#475569" stroke-width="5"/><path d="M58 114 l-13 23 h28 l15 -22" fill="#3f3f46"/><path d="M91 66 l17 42 M116 59 l19 42" stroke="#6b7280" stroke-width="3"/><circle cx="140" cy="75" r="9" fill="${glow}" opacity="0.62"/>`;
      case 'greatmaul':
        return `${shaft(87,136,116,57,9)}<path d="M82 33 C111 16 154 27 164 59 C143 51 124 54 106 78 C94 63 83 51 82 33 Z" fill="#e7e5df" stroke="#9ca3af" stroke-width="4"/><path d="M106 78 C116 55 139 47 164 59 C153 79 127 88 106 78 Z" fill="#d6d3d1"/><path d="M99 37 q10 17 3 35 M124 31 q4 19 -8 37" fill="none" stroke="#78716c" stroke-width="2"/>`;
      case 'mantle':
        return `<path d="M57 49 Q99 16 143 49 Q154 91 135 132 Q99 113 65 132 Q46 91 57 49 Z" fill="#e2e8f0" opacity="0.92"/><path d="M66 52 q8 23 -3 46 M83 39 q7 35 -3 77 M101 34 q2 43 0 86 M119 39 q-7 35 3 77 M136 52 q-8 23 3 46" stroke="#94a3b8" stroke-width="3" opacity="0.75"/><path d="M70 49 Q100 29 131 49" fill="none" stroke="${glow}" stroke-width="4" opacity="0.55"/>`;
      case 'buckler':
        return `<circle cx="100" cy="82" r="51" fill="#71553b" stroke="${metal}" stroke-width="7"/><circle cx="100" cy="82" r="19" fill="${dark}" stroke="${metal}" stroke-width="4"/>${[0,1,2,3,4,5].map((n) => `<path d="M100 31 L${100 + 44 * Math.cos((n * 60 - 90) * Math.PI / 180)} ${82 + 44 * Math.sin((n * 60 - 90) * Math.PI / 180)}" stroke="${glow}" stroke-width="2" opacity="0.42"/>`).join('')}<path d="M69 62 q31 -23 62 0 M64 88 q36 -20 72 0 M75 112 q25 -13 50 0" fill="none" stroke="#d6a76c" stroke-width="3" opacity="0.7"/>`;
      case 'flask':
        return [0,1,2].map((n) => `<g transform="translate(${68 + n * 32} ${66 + (n % 2) * 12}) rotate(${-12 + n * 12})"><path d="M0 -26 h12 v20 l14 34 q3 13 -13 13 h-16 q-16 0 -13 -13 l14 -34 v-20 Z" fill="#123026" stroke="${metal}" stroke-width="3"/><path d="M-8 21 q14 -10 28 0 l4 11 q-18 9 -36 0 Z" fill="${glow}" opacity="0.72"/><path d="M0 -30 h12" stroke="${metal}" stroke-width="5"/></g>`).join('');
      case 'whistle':
        return `<rect x="54" y="50" width="94" height="63" rx="10" fill="#0f172a" stroke="${glow}" stroke-width="4"/><path d="M66 66 h70 M66 82 h46" stroke="${glow}" stroke-width="4" opacity="0.75"/><path d="M65 100 h70" stroke="#64748b" stroke-width="3"/><circle cx="136" cy="96" r="9" fill="${glow}" opacity="0.72"/><path d="M51 112 q49 26 99 0" fill="none" stroke="#e2e8f0" stroke-width="2" opacity="0.5"/>`;
      case 'legendarybow':
        return `<path d="M86 15 Q37 80 86 145" fill="none" stroke="${glow}" stroke-width="7"/><path d="M86 15 Q111 80 86 145" fill="none" stroke="#dbeafe" stroke-width="2" opacity="0.8"/><path d="M86 15 L86 145" stroke="#f8fafc" stroke-width="1.7"/><path d="M55 80 H151" stroke="${metal}" stroke-width="3"/><path d="M151 80 l-14 -7 v14 Z" fill="${glow}"/><circle cx="86" cy="80" r="9" fill="${glow}" opacity="0.7"/>`;
      case 'scarab':
        return `<ellipse cx="101" cy="84" rx="38" ry="45" fill="#172554" stroke="${glow}" stroke-width="4"/><path d="M101 42 v82 M75 63 q26 18 52 0 M70 87 q31 18 62 0" stroke="${glow}" stroke-width="3" opacity="0.7"/><circle cx="101" cy="35" r="15" fill="#1e3a8a"/><path d="M72 56 L47 37 M130 56 L155 37 M68 87 L42 89 M134 87 L160 89 M76 113 L57 135 M126 113 L145 135" stroke="${metal}" stroke-width="4" stroke-linecap="round"/>`;
      case 'spear':
        return `<path d="M49 137 L143 35" stroke="${wood}" stroke-width="7" stroke-linecap="round"/><path d="M143 35 L169 17 L160 48 Z" fill="${metal}"/><path d="M135 44 l-17 16 M143 35 l-8 20" stroke="${glow}" stroke-width="2.5"/><path d="M61 127 l-14 14" stroke="${glow}" stroke-width="4"/>`;
      case 'crown':
        return `<path d="M58 103 L67 51 L89 83 L101 39 L115 83 L136 51 L145 103 Z" fill="${glow}" stroke="#fde68a" stroke-width="3"/><rect x="58" y="101" width="87" height="18" rx="5" fill="#a16207" stroke="#fde68a" stroke-width="3"/><circle cx="101" cy="75" r="6" fill="#c084fc"/><circle cx="75" cy="87" r="4" fill="#38bdf8"/><circle cx="128" cy="87" r="4" fill="#4ade80"/>`;
      case 'antler':
        return `<path d="M68 111 C68 76 53 65 44 44 M68 83 C54 82 48 73 43 62 M68 94 C82 82 82 66 78 50 M132 111 C132 76 147 65 156 44 M132 83 C146 82 152 73 157 62 M132 94 C118 82 118 66 122 50" fill="none" stroke="#d6a76c" stroke-width="7" stroke-linecap="round"/><path d="M67 111 Q100 91 133 111 L126 129 H74 Z" fill="${glow}" opacity="0.82" stroke="#fde68a" stroke-width="3"/>`;
      case 'barricade':
        return `<path d="M49 112 L151 48 M52 61 L149 119" stroke="${wood}" stroke-width="13" stroke-linecap="round"/><path d="M49 112 L151 48 M52 61 L149 119" stroke="#a16207" stroke-width="5" stroke-linecap="round"/><path d="M62 126 v-29 M100 126 v-38 M139 126 v-30" stroke="${metal}" stroke-width="6"/><path d="M55 94 l89 -42 M60 73 l82 38" stroke="${glow}" stroke-width="2" opacity="0.5"/>`;
      case 'heater':
        return `<rect x="58" y="42" width="85" height="89" rx="13" fill="${dark}" stroke="${metal}" stroke-width="4"/><path d="M76 57 C110 67 91 82 124 91 C93 99 112 113 77 121" fill="none" stroke="${glow}" stroke-width="6" stroke-linecap="round"/><path d="M71 132 v10 M130 132 v10" stroke="${metal}" stroke-width="5"/><circle cx="133" cy="53" r="5" fill="${glow}"/>`;
      case 'mask':
        return `<path d="M68 57 Q100 29 132 57 L127 105 Q100 133 73 105 Z" fill="#243040" stroke="${metal}" stroke-width="4"/><circle cx="84" cy="70" r="13" fill="${glow}" opacity="0.48" stroke="#0f172a" stroke-width="3"/><circle cx="116" cy="70" r="13" fill="${glow}" opacity="0.48" stroke="#0f172a" stroke-width="3"/><rect x="87" y="99" width="27" height="24" rx="7" fill="#111827" stroke="#64748b" stroke-width="3"/><path d="M91 106 h19 M91 112 h19" stroke="#94a3b8" stroke-width="2"/>`;
      case 'canteen':
        return `<circle cx="87" cy="87" r="37" fill="#3f5b46" stroke="${metal}" stroke-width="5"/><rect x="74" y="35" width="27" height="17" rx="4" fill="${dark}" stroke="${metal}" stroke-width="3"/><path d="M60 87 q27 -19 54 0 q-27 19 -54 0 Z" fill="${glow}" opacity="0.24"/><path d="M120 54 L161 34 L166 87 L126 99 Z" fill="#bae6fd" opacity="0.28" stroke="#e0f2fe" stroke-width="3"/><path d="M126 63 l32 -15 M129 78 l32 -15 M132 93 l31 -14" stroke="#e0f2fe" stroke-width="2" opacity="0.6"/>`;
      default:
        return `<path d="M100 28 L139 53 V107 L100 132 L61 107 V53 Z" fill="${dark}" stroke="${color}" stroke-width="5"/><path d="M100 48 v45 M82 95 l18 18 l18 -18" fill="none" stroke="${metal}" stroke-width="5" stroke-linecap="round"/>`;
    }
  }

  function itemSVG(item, detail = false) {
    const color = rarityColor(item.rarity);
    const zone = zoneColor(item.zone);
    const uid = `item-${svgSerial++}`;
    return `
      <svg class="item-svg" viewBox="0 0 200 160" role="img" aria-label="Procedural icon preview for ${escapeHtml(item.name)}" xmlns="http://www.w3.org/2000/svg">
        <defs>
          <radialGradient id="${uid}-halo" cx="50%" cy="48%" r="55%">
            <stop offset="0" stop-color="${color}" stop-opacity="0.18"/>
            <stop offset="0.55" stop-color="${zone}" stop-opacity="0.06"/>
            <stop offset="1" stop-color="#000000" stop-opacity="0"/>
          </radialGradient>
        </defs>
        <rect x="10" y="8" width="180" height="144" rx="20" fill="url(#${uid}-halo)"/>
        <path d="M29 133 H171" stroke="${zone}" stroke-opacity="0.18" stroke-width="2"/>
        <g>${itemGlyphSvg(item.icon, color)}</g>
      </svg>
    `;
  }

  /* ------------------------------------------------------------------------- */
  /* Cards, filters, and tabs                                                  */
  /* ------------------------------------------------------------------------- */

  function characterMatches(character, filters) {
    const q = normalize(filters.query);
    const zoneMatch = filters.zone === 'all' || character.zone === filters.zone;
    if (!zoneMatch) return false;
    if (!q) return true;
    const haystack = [
      character.name, character.nickname, character.title, character.role,
      character.zoneLabel, character.abilityName, character.ability,
      character.signatureWeapon, character.backstory,
      ...(character.strengths || []), ...(character.weaknesses || [])
    ].map(normalize).join(' ');
    return haystack.includes(q);
  }

  function itemMatches(item, filters) {
    const q = normalize(filters.query);
    const zoneMatch = filters.zone === 'all' || item.zone === filters.zone;
    const categoryMatch = filters.category === 'all' || item.category === filters.category;
    const rarityMatch = filters.rarity === 'all' || item.rarity === filters.rarity;
    if (!zoneMatch || !categoryMatch || !rarityMatch) return false;
    if (!q) return true;
    const haystack = [
      item.name, item.category, item.rarity, item.zoneLabel, item.mechanics,
      item.advantage, item.drawback, item.spawn, ...(item.materials || [])
    ].map(normalize).join(' ');
    return haystack.includes(q);
  }

  function characterCard(character) {
    const color = zoneColor(character.zone);
    const accent = safeColor(character.accent, color);
    const asset = characterAssetFor(character);
    return `
      <article class="card character-card" tabindex="0" role="button" aria-label="Open dossier for ${escapeHtml(character.name)}" data-character-id="${escapeHtml(character.id)}" style="--zone-color:${color};--rarity-color:${accent}">
        <div class="portrait-frame"><div class="glb-thumb-shell" data-glb-thumb="${escapeHtml(character.id)}">${characterSVG(character)}</div><span class="glb-loading-note" data-glb-loading>${asset ? 'GLB queued' : 'vector concept'}</span></div>
        ${asset ? '<span class="asset-chip">TJA GLB</span>' : ''}
        ${character.top12 ? '<span class="card-badge">Launch 12</span>' : ''}
        <div class="card-body">
          <div class="card-kicker">
            <span class="zone-chip">${escapeHtml(zoneLabel(character))}</span>
            <span class="role-text">${escapeHtml(character.role || 'Survivor')}</span>
          </div>
          <h3>${escapeHtml(character.name)}</h3>
          <p class="nickname-line">“${escapeHtml(character.nickname || 'Unknown')}” — ${escapeHtml(character.title || 'Untitled')}</p>
          <p class="silhouette-note">${escapeHtml(character.visual?.silhouette || character.ability || 'No silhouette note available.')}</p>
          <div class="card-footer-row">
            <span>Dossier ${String(character.order || 0).padStart(2, '0')}</span>
            <span class="open-cue">Open details</span>
          </div>
        </div>
      </article>
    `;
  }

  function itemCard(item) {
    const zc = zoneColor(item.zone);
    const rc = rarityColor(item.rarity);
    const licensedIcon = licensedIconFor(item);
    return `
      <article class="card item-card" tabindex="0" role="button" aria-label="Open armory details for ${escapeHtml(item.name)}" data-item-id="${escapeHtml(item.id)}" style="--zone-color:${zc};--rarity-color:${rc}">
        <div class="item-icon-frame">${itemArtwork(item)}</div>
        ${licensedIcon ? '<span class="asset-chip item-icon-chip">TJA icon</span>' : ''}
        ${item.top20 ? '<span class="card-badge">Launch 20</span>' : ''}
        <div class="card-body">
          <div class="card-kicker">
            <span class="rarity-chip">${escapeHtml(item.rarity || 'Common')}</span>
            <span class="category-chip">${escapeHtml(item.category || 'Equipment')}</span>
          </div>
          <h3>${escapeHtml(item.name)}</h3>
          <p class="nickname-line">${escapeHtml(zoneLabel(item))}</p>
          <p class="mechanics-preview">${escapeHtml(item.mechanics || 'No mechanics summary available.')}</p>
          <div class="card-footer-row">
            <span>Armory ${String(item.order || 0).padStart(2, '0')}</span>
            <span class="open-cue">Open details</span>
          </div>
        </div>
      </article>
    `;
  }

  function emptyState(kind, label) {
    return `
      <div class="empty-state">
        <h3>No ${escapeHtml(label)} match the current filters.</h3>
        <p>Try clearing the search or widening the zone${kind === 'item' ? ', category, or rarity' : ''} filters. Data is read from <code>window.PREVIEW_${kind === 'item' ? 'ITEMS' : 'CHARACTERS'}</code>.</p>
      </div>
    `;
  }

  function renderCharacters(kind) {
    const grid = $(`[data-grid="${kind}"]`);
    const meta = $(`[data-meta="${kind}"]`);
    if (!grid) return;
    const base = sortedCopy(characters).filter((character) => kind === 'launch12' ? character.top12 : true);
    const filtered = base.filter((character) => characterMatches(character, state[kind]));
    grid.innerHTML = filtered.length ? filtered.map(characterCard).join('') : emptyState('character', 'characters');
    if (meta) {
      const suffix = kind === 'launch12' ? 'launch concepts' : 'roster concepts';
      meta.textContent = `${filtered.length} of ${base.length} ${suffix} shown`;
    }
    $$('.character-card', grid).forEach((card) => {
      const open = () => openCharacter(card.dataset.characterId);
      card.addEventListener('click', open);
      card.addEventListener('keydown', (event) => {
        if (event.key === 'Enter' || event.key === ' ') {
          event.preventDefault();
          open();
        }
      });
    });
    hydrateCharacterThumbnails(grid);
  }

  function renderItems(kind) {
    const grid = $(`[data-grid="${kind}"]`);
    const meta = $(`[data-meta="${kind}"]`);
    if (!grid) return;
    const base = sortedCopy(items).filter((item) => kind === 'launch20' ? item.top20 : true);
    const filtered = base.filter((item) => itemMatches(item, state[kind]));
    grid.innerHTML = filtered.length ? filtered.map(itemCard).join('') : emptyState('item', 'armory entries');
    if (meta) {
      const suffix = kind === 'launch20' ? 'launch armory entries' : 'armory entries';
      meta.textContent = `${filtered.length} of ${base.length} ${suffix} shown`;
    }
    $$('.item-card', grid).forEach((card) => {
      const open = () => openItem(card.dataset.itemId);
      card.addEventListener('click', open);
      card.addEventListener('keydown', (event) => {
        if (event.key === 'Enter' || event.key === ' ') {
          event.preventDefault();
          open();
        }
      });
    });
  }

  function makeField(labelText, controlHtml, extraClass = '') {
    return `<div class="filter-field ${extraClass}"><label>${escapeHtml(labelText)}</label>${controlHtml}</div>`;
  }

  function zoneOptions(selected, entries) {
    const zones = uniqueValues(entries, 'zone');
    return `<select data-filter="zone" aria-label="Filter by zone">
      <option value="all">All zones</option>
      ${zones.map((zone) => `<option value="${escapeHtml(zone)}" ${selected === zone ? 'selected' : ''}>${escapeHtml(ZONE_LABELS[zone] || zone)}</option>`).join('')}
    </select>`;
  }

  function buildToolbar(kind) {
    const bar = $(`[data-toolbar="${kind}"]`);
    if (!bar) return;
    const isCharacter = CHARACTER_FILTER_KINDS.includes(kind);
    bar.classList.toggle('character-filters', isCharacter);
    const searchPlaceholder = isCharacter ? 'Search names, roles, abilities, weapons…' : 'Search weapons, mechanics, materials…';
    let html = makeField('Search', `<input type="search" data-filter="query" placeholder="${searchPlaceholder}" value="${escapeHtml(state[kind].query)}" aria-label="Search ${kind}">`, 'search-field');
    html += makeField('Zone', zoneOptions(state[kind].zone, isCharacter ? characters : items));
    if (!isCharacter) {
      const categories = uniqueValues(items, 'category');
      const rarities = ['Common', 'Uncommon', 'Rare', 'Epic', 'Legendary'].filter((rarity) => items.some((item) => item.rarity === rarity));
      html += makeField('Category', `<select data-filter="category" aria-label="Filter by category"><option value="all">All categories</option>${categories.map((category) => `<option value="${escapeHtml(category)}">${escapeHtml(category)}</option>`).join('')}</select>`);
      html += makeField('Rarity', `<select data-filter="rarity" aria-label="Filter by rarity"><option value="all">All rarities</option>${rarities.map((rarity) => `<option value="${escapeHtml(rarity)}">${escapeHtml(rarity)}</option>`).join('')}</select>`);
    }
    bar.innerHTML = html;
    $$('input, select', bar).forEach((control) => {
      control.addEventListener('input', () => {
        state[kind][control.dataset.filter] = control.value;
        if (isCharacter) renderCharacters(kind); else renderItems(kind);
      });
      control.addEventListener('change', () => {
        state[kind][control.dataset.filter] = control.value;
        if (isCharacter) renderCharacters(kind); else renderItems(kind);
      });
    });
  }

  function activateTab(tab, moveFocus = false) {
    activeTab = tab;
    $$('.tab-button').forEach((button) => {
      const selected = button.dataset.tab === tab;
      button.classList.toggle('active', selected);
      button.setAttribute('aria-selected', String(selected));
      button.tabIndex = selected ? 0 : -1;
      if (selected && moveFocus) button.focus();
    });
    $$('.tab-panel').forEach((panel) => {
      const selected = panel.dataset.panel === tab;
      panel.classList.toggle('active', selected);
      panel.hidden = !selected;
    });
    if (tab === 'synergy') hydrateZoneAssets($('#synergy-content') || document);
  }

  function setupTabs() {
    const buttons = $$('.tab-button');
    buttons.forEach((button, index) => {
      button.addEventListener('click', () => activateTab(button.dataset.tab));
      button.addEventListener('keydown', (event) => {
        if (!['ArrowLeft', 'ArrowRight', 'Home', 'End'].includes(event.key)) return;
        event.preventDefault();
        let nextIndex = index;
        if (event.key === 'ArrowRight') nextIndex = (index + 1) % buttons.length;
        if (event.key === 'ArrowLeft') nextIndex = (index - 1 + buttons.length) % buttons.length;
        if (event.key === 'Home') nextIndex = 0;
        if (event.key === 'End') nextIndex = buttons.length - 1;
        activateTab(buttons[nextIndex].dataset.tab, true);
      });
    });
  }

  /* ------------------------------------------------------------------------- */
  /* Detail drawer                                                             */
  /* ------------------------------------------------------------------------- */

  function openDrawer() {
    const drawer = $('#detail-drawer');
    const backdrop = $('#drawer-backdrop');
    if (!drawer || !backdrop) return;
    lastFocusedElement = document.activeElement;
    drawer.hidden = false;
    backdrop.hidden = false;
    document.body.style.overflow = 'hidden';
    $('#drawer-close')?.focus();
  }

  function closeDrawer() {
    const drawer = $('#detail-drawer');
    const backdrop = $('#drawer-backdrop');
    if (!drawer || !backdrop) return;
    disposeOrbitViewer();
    drawer.hidden = true;
    backdrop.hidden = true;
    document.body.style.overflow = '';
    if (lastFocusedElement && typeof lastFocusedElement.focus === 'function') {
      lastFocusedElement.focus();
    }
  }

  function openCharacter(id) {
    const character = characters.find((entry) => entry.id === id);
    const content = $('#drawer-content');
    if (!character || !content) return;
    const color = zoneColor(character.zone);
    const asset = characterAssetFor(character);
    content.innerHTML = `
      <div class="detail-hero" style="--zone-color:${color}">
        <div class="detail-hero-grid">
          <div class="detail-portrait">${characterSVG(character, true)}</div>
          <div>
            <div class="detail-title-row">
              <span class="synergy-label">Character dossier</span>
              <h2 id="drawer-title">${escapeHtml(character.name)}</h2>
            </div>
            <p class="detail-subtitle">“${escapeHtml(character.nickname)}” — ${escapeHtml(character.title)}<br>${escapeHtml(character.role)}</p>
            <div class="detail-chip-row">
              <span class="zone-chip" style="--zone-color:${color}">${escapeHtml(zoneLabel(character))}</span>
              ${character.top12 ? '<span class="rarity-chip" style="--rarity-color:#f59e0b">Launch 12</span>' : '<span class="category-chip">Expanded roster</span>'}
            </div>
          </div>
        </div>
      </div>

      <section class="detail-section"><h3>Backstory</h3><p>${escapeHtml(character.backstory || 'No backstory recorded.')}</p></section>
      <section class="detail-section"><h3>Field personality</h3><p>${escapeHtml(character.personality || 'No personality note recorded.')}</p></section>
      <section class="detail-section"><h3>Signature ability — ${escapeHtml(character.abilityName || 'Unnamed')}</h3><p>${escapeHtml(character.ability || 'No ability description recorded.')}</p></section>
      <section class="detail-section"><h3>Signature weapon</h3><p>${escapeHtml(character.signatureWeapon || 'No signature weapon recorded.')}</p></section>
      <section class="detail-section"><h3>Silhouette direction</h3><p>${escapeHtml(character.visual?.silhouette || 'No silhouette direction recorded.')}</p></section>
      ${characterAssetProvenance(asset)}

      <div class="detail-grid">
        <section class="detail-section"><h3>Strengths</h3>${listHtml(character.strengths)}</section>
        <section class="detail-section"><h3>Weaknesses</h3>${listHtml(character.weaknesses)}</section>
        <section class="detail-section"><h3>Countered by</h3>${listHtml(character.counters)}</section>
        <section class="detail-section"><h3>Useful allies</h3>${listHtml(character.allies)}</section>
      </div>
      <section class="detail-section"><h3>Rivals and tension lines</h3>${tokenHtml(character.rivals)}</section>
    `;
    $('#detail-drawer')?.style.setProperty('--zone-color', color);
    openDrawer();
    hydrateCharacterOrbit(character);
  }

  function openItem(id) {
    const item = items.find((entry) => entry.id === id);
    const content = $('#drawer-content');
    if (!item || !content) return;
    const zc = zoneColor(item.zone);
    const rc = rarityColor(item.rarity);
    const licensedIcon = licensedIconFor(item);
    content.innerHTML = `
      <div class="detail-hero" style="--zone-color:${zc};--rarity-color:${rc}">
        <div class="detail-hero-grid">
          <div class="detail-item-icon">${itemArtwork(item, true)}</div>
          <div>
            <div class="detail-title-row">
              <span class="synergy-label">Armory specification</span>
              <h2 id="drawer-title">${escapeHtml(item.name)}</h2>
            </div>
            <p class="detail-subtitle">${escapeHtml(item.category)} — ${escapeHtml(zoneLabel(item))}</p>
            <div class="detail-chip-row">
              <span class="rarity-chip" style="--rarity-color:${rc}">${escapeHtml(item.rarity)}</span>
              ${item.top20 ? '<span class="rarity-chip" style="--rarity-color:#f59e0b">Launch 20</span>' : '<span class="category-chip">Extended catalog</span>'}
            </div>
          </div>
        </div>
      </div>

      <section class="detail-section"><h3>Mechanics</h3><p>${escapeHtml(item.mechanics || 'No mechanics summary recorded.')}</p></section>
      <div class="detail-grid">
        <section class="detail-section"><h3>Advantage</h3><p>${escapeHtml(item.advantage || 'No advantage recorded.')}</p></section>
        <section class="detail-section"><h3>Drawback</h3><p>${escapeHtml(item.drawback || 'No drawback recorded.')}</p></section>
      </div>
      <section class="detail-section"><h3>Spawn / acquisition</h3><p>${escapeHtml(item.spawn || 'No spawn information recorded.')}</p></section>
      <section class="detail-section"><h3>Materials and visual ingredients</h3>${tokenHtml(item.materials)}</section>
      ${itemIconProvenance(licensedIcon)}
    `;
    $('#detail-drawer')?.style.setProperty('--zone-color', zc);
    openDrawer();
  }

  /* ------------------------------------------------------------------------- */
  /* Map synergy                                                               */
  /* ------------------------------------------------------------------------- */

  const ZONE_ASSETS = {
    loop: { file: 'crown-tower-01.glb', label: 'Crown Tower — Modular Metropolis' },
    forest: { file: 'lookout-tower.glb', label: 'Lookout Tower — Nature & Wilderness' },
    snow: { file: 'radome.glb', label: 'Radome — Arctic Research Station' },
    desert: { file: 'great-pyramid.glb', label: 'Great Pyramid — Desert Kingdom' },
    wasteland: { file: 'bunker.glb', label: 'Bunker — Wasteland' }
  };

  const SYNERGY_ZONES = [
    {
      zone: 'loop',
      name: 'Chicago Loop',
      pressure: 'The powered safe hub sits inside the river moat; four fortified bridgeheads are high-visibility chokepoints while the moving elevated "L" offers fast rotation and mobile cover.',
      combat: [
        'Eclipse Night incursions turn all four bridgeheads into multi-front defensive fights.',
        'Mid-range control, med timing, and vertical rooftop movement matter more than heavy weapons inside the safe hub.',
        'Rail cars, catwalks, and grapple routes reward mobility and ambush angles during rotations.'
      ],
      sites: ['Crown Plaza', 'Skybridge Perch', 'Crown Spire Beacon', 'North / West / South / East bridgeheads'],
      spawns: ['Crown Plaza — Tactical Battle Rifle & Med Pack (45s)', 'Skybridge Perch — Grapple Hook (60s)']
    },
    {
      zone: 'forest',
      name: 'Forest / Wildlands',
      pressure: 'Canopy mist compresses sightlines while loud gunfire can trigger raptor and sabretooth stampedes across dense brush and ruins.',
      combat: [
        'Silent bows, traps, bleeds, and blade work preserve stealth better than sustained firearms.',
        'Heavy shotguns dominate tight temple interiors once stealth is already broken.',
        'Predator herds can be weaponized as living interference against other survivors.'
      ],
      sites: ['Sunken Temple Altar', 'Ranger Lookout', 'Sunken Doric Temple', 'Emerald Falls'],
      spawns: ['Sunken Temple Altar — Heavy Combat Shotgun (90s)', 'Ranger Lookout — Compound Bow & Bear Traps (75s)']
    },
    {
      zone: 'snow',
      name: 'Snow / Whiteout',
      pressure: 'Hypothermia and whiteout blizzards punish exposure, while crevasses and radome sightlines alternate close-range confusion with extreme precision fire.',
      combat: [
        'Thermal shelter, fires, and heater coils create reset points but reveal useful positions.',
        'Cryo protection enables aggressive pushes that would otherwise stall in exposure.',
        'Long clear-sky lanes favor precision rifles until a whiteout compresses the fight.'
      ],
      sites: ['Arctic Radome Roof', 'Habitat Airlock', 'The Great Crevasse', 'Frozen Habitat Outpost'],
      spawns: ['Arctic Radome Roof — Rail Sniper Rifle (120s)', 'Habitat Airlock — Cryo Overshield (120s)']
    },
    {
      zone: 'desert',
      name: 'Sunscorch Desert',
      pressure: 'Open dunes expose movement, heatstroke taxes long rotations, and rhythmic footfalls or vehicle vibrations can summon sandworms before oasis water control.',
      combat: [
        'Rocky outcrops, evasive movement, and thrown blades reduce the cost of crossing open sand.',
        'Thumpers can divert sandworms — or deliberately weaponize them against bosses and rivals.',
        'Smoke-step disengages and oasis hydration decide whether a fight can be extended or must be reset.'
      ],
      sites: ['Pyramid Apex', 'Sphinx Shadow', 'Guardian Sphinx', 'Mirage Oasis'],
      spawns: ['Pyramid Apex — Seismic Thumper x2 (90s)', 'Sphinx Shadow — Sand-Step Smoke Cloak (90s)']
    },
    {
      zone: 'wasteland',
      name: 'Radioactive Wasteland',
      pressure: 'Radiation spikes near craters and puddles, noise and light draw zombie swarms, and bunker corridors concentrate the map’s richest endgame loot.',
      combat: [
        'Rad protection extends loot time, while scrubbed bunker routes avoid the worst surface exposure.',
        'Heavy incendiary and plasma damage clears packed corridors but broadcasts the position.',
        'The rocket spawn is the highest burst prize on the map because radiation and ghouls guard the crater approach.'
      ],
      sites: ['Ground Zero Crater', 'Sector-4 Bunker Vault', 'Collapsed Corporate Ruins', 'Glowing Fallout Fissure'],
      spawns: ['Ground Zero Crater — SPNKr-Class Rocket Launcher (180s)', 'Sector-4 Bunker Vault — Incendiary / Plasma Heavy (150s)']
    }
  ];

  function synergyNames(zone) {
    return characters
      .filter((character) => character.zone === zone)
      .slice()
      .sort((a, b) => (a.order || 0) - (b.order || 0))
      .map((character) => character.nickname ? `${character.nickname} ${character.name.split(' ').slice(-1)[0]}` : character.name);
  }

  function hydrateZoneAssets(root) {
    const viewer = window.SOTDGLBViewer;
    if (!viewer || typeof viewer.renderThumbnail !== 'function' || activeTab !== 'synergy') return;
    $$('[data-zone-glb]', root).forEach((holder) => {
      const zone = holder.dataset.zoneGlb;
      const asset = ZONE_ASSETS[zone];
      if (!asset || holder.dataset.glbState === 'queued' || holder.dataset.glbState === 'ready') return;
      holder.dataset.glbState = 'queued';
      const color = zoneColor(zone);
      const cacheKey = `zone:${zone}:${asset.file}`;
      const renderKey = `zone:${zone}:${asset.file}:${color}`;
      const storedDataUrl = readStoredThumbnail(renderKey);
      const alt = `Licensed threejsassets.com 3D environment preview: ${asset.label}`;
      if (storedDataUrl) {
        holder.innerHTML = `<img class="zone-glb-image" src="${storedDataUrl}" alt="${escapeHtml(alt)}">`;
        holder.dataset.glbState = 'ready';
        return;
      }
      if (!thumbnailCache.has(cacheKey)) {
        thumbnailCache.set(cacheKey, viewer.renderThumbnail(`./assets/zones/${asset.file}`, {
          width: 520,
          height: 300,
          accentColor: color,
          cameraDirection: [0.9, 0.5, 1.15],
          fitPadding: 0.92,
          pose: false,
          pixelRatio: 1
        }));
      }
      Promise.resolve(thumbnailCache.get(cacheKey)).then((result) => {
        const dataUrl = normalizeThumbnailResult(result);
        if (!dataUrl) throw new Error('Zone renderer returned no image');
        storeThumbnail(renderKey, dataUrl);
        if (!holder.isConnected) return;
        holder.innerHTML = `<img class="zone-glb-image" src="${dataUrl}" alt="${escapeHtml(alt)}">`;
        holder.dataset.glbState = 'ready';
      }).catch(() => {
        holder.dataset.glbState = 'fallback';
        const note = holder.querySelector('[data-zone-loading]');
        if (note) note.textContent = 'environment preview unavailable';
      });
    });
  }

  function renderSynergy() {
    const target = $('#synergy-content');
    if (!target) return;
    const cards = SYNERGY_ZONES.map((entry) => {
      const color = zoneColor(entry.zone);
      return `
        <article class="synergy-card" style="--zone-color:${color}">
          <span class="synergy-label">${escapeHtml(entry.zone)} zone</span>
          <div class="zone-asset-frame" data-zone-glb="${escapeHtml(entry.zone)}"><span class="zone-asset-placeholder" data-zone-loading>licensed environment GLB queued</span><span class="asset-chip">TJA GLB</span></div>
          <span class="zone-asset-credit">Environment GLB: ${escapeHtml(ZONE_ASSETS[entry.zone]?.label || 'threejsassets.com asset')}</span>
          <h3>${escapeHtml(entry.name)}</h3>
          <p>${escapeHtml(entry.pressure)}</p>
          <div class="synergy-block"><strong>Combat texture</strong><ul>${entry.combat.map((text) => `<li>${escapeHtml(text)}</li>`).join('')}</ul></div>
          <div class="synergy-block"><strong>High-risk / high-reward sites</strong><ul>${entry.sites.map((text) => `<li>${escapeHtml(text)}</li>`).join('')}</ul></div>
          <div class="synergy-block"><strong>Fixed power-weapon / pickup spawns</strong><div class="synergy-names">${entry.spawns.map((name) => `<span class="synergy-name">${escapeHtml(name)}</span>`).join('')}</div></div>
          <div class="synergy-block"><strong>Synergistic survivors</strong><div class="synergy-names">${synergyNames(entry.zone).map((name) => `<span class="synergy-name">${escapeHtml(name)}</span>`).join('') || '<span class="missing-text">No roster entries</span>'}</div></div>
        </article>
      `;
    }).join('');

    const rows = SYNERGY_ZONES.map((entry) => {
      const color = zoneColor(entry.zone);
      const launchItems = items.filter((item) => item.top20 && (item.zone === entry.zone || item.zone === 'multi')).slice(0, 5).map((item) => item.name).join(', ');
      return `
        <tr style="--zone-color:${color}">
          <td><span class="matrix-zone">${escapeHtml(entry.name)}</span></td>
          <td>${escapeHtml(entry.pressure)}</td>
          <td>${escapeHtml(entry.combat[0])}</td>
          <td>${escapeHtml(launchItems || 'No direct launch tools')}</td>
        </tr>
      `;
    }).join('');

    target.innerHTML = `
      <div class="synergy-grid">${cards}</div>
      <div class="synergy-matrix" aria-label="Zone combat synergy matrix">
        <table>
          <thead><tr><th>Zone</th><th>Terrain pressure</th><th>Combat consequence</th><th>Launch armory overlap</th></tr></thead>
          <tbody>${rows}</tbody>
        </table>
      </div>
    `;
    hydrateZoneAssets(target);
  }

  /* ------------------------------------------------------------------------- */
  /* Boot                                                                      */
  /* ------------------------------------------------------------------------- */

  function renderAll() {
    renderCharacters('roster');
    renderCharacters('launch12');
    renderItems('armory');
    renderItems('launch20');
  }

  function initialize() {
    document.querySelector('[data-stat="characters"]') && (document.querySelector('[data-stat="characters"]').textContent = String(characters.length));
    document.querySelector('[data-stat="items"]') && (document.querySelector('[data-stat="items"]').textContent = String(items.length));
    const counts = {
      roster: characters.length,
      launch12: characters.filter((character) => character.top12).length,
      armory: items.length,
      launch20: items.filter((item) => item.top20).length
    };
    Object.entries(counts).forEach(([key, value]) => {
      const node = document.querySelector(`[data-count="${key}"]`);
      if (node) node.textContent = String(value);
    });

    setupTabs();
    CHARACTER_FILTER_KINDS.forEach(buildToolbar);
    ITEM_FILTER_KINDS.forEach(buildToolbar);
    renderAll();
    renderSynergy();
    activateTab(activeTab);

    $('#drawer-close')?.addEventListener('click', closeDrawer);
    $('#drawer-backdrop')?.addEventListener('click', closeDrawer);
    document.addEventListener('keydown', (event) => {
      const drawer = $('#detail-drawer');
      if (!drawer || drawer.hidden) return;
      if (event.key === 'Escape') {
        closeDrawer();
        return;
      }
      if (event.key !== 'Tab') return;
      const focusable = $$('button, [href], input, select, textarea, [tabindex]:not([tabindex="-1"])', drawer)
        .filter((element) => !element.disabled && !element.hidden);
      if (!focusable.length) return;
      const first = focusable[0];
      const last = focusable[focusable.length - 1];
      const active = document.activeElement;
      if (event.shiftKey && (active === first || (typeof drawer.contains === 'function' && !drawer.contains(active)))) {
        event.preventDefault();
        last.focus();
      } else if (!event.shiftKey && active === last) {
        event.preventDefault();
        first.focus();
      }
    });

    window.previewDebug = {
      characters: characters.length,
      items: items.length,
      top12: characters.filter((character) => character.top12).length,
      top20: items.filter((item) => item.top20).length,
      renderedCards: () => document.querySelectorAll('.card').length,
      renderedPortraits: () => document.querySelectorAll('.portrait-svg').length,
      renderedItemIcons: () => document.querySelectorAll('.item-svg').length,
      characterAssets: characterAssets.length,
      licensedItemIcons: itemIcons.length,
      renderedGlbThumbnails: () => document.querySelectorAll('.glb-thumb-image').length,
      renderedLicensedIcons: () => document.querySelectorAll('.licensed-icon').length,
      renderedZoneAssets: () => document.querySelectorAll('.zone-glb-image').length
    };
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', initialize, { once: true });
  } else {
    initialize();
  }
})();
