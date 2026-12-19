(() => {
  'use strict';
  const byId = id => document.getElementById(id);
  const open = byId('guide-open');
  const guide = byId('guide');
  const tabs = [...guide.querySelectorAll('[role=tab]')];
  const panel = byId('guide-panel');
  const list = byId('guide-list');
  const picker = byId('guide-picker');
  const file = byId('guide-file');
  const status = byId('guide-status');
  const selected = { survivors: 0, armory: 0 };
  let section = 'survivors';
  let records;
  let loading = false;

  // Only these designs correspond to playable weapons. Mirror shared/src/weapons.rs,
  // not the speculative mechanics supplied with the art.
  const weapons = new Map([
    ['conductors-snub', { mode: '6 shots · Semi-auto', damage: 20, mag: 6, range: 80, interval: 0.25, reload: 1.2, spread: 0.010 }],
    ['geiger-carbine', { mode: '3-round burst', damage: '22 / round', mag: 30, range: 150, interval: 0.12, reload: 2.2, spread: 0.015 }],
    ['bridgehead-trench-gun', { mode: '8 pellets per shot', damage: '10 / pellet', mag: 6, range: 30, interval: 0.9, reload: 2.6, spread: 0.09 }],
    ['slugger-703-pipe-rifle', { mode: 'Single heavy slug · Penetrates one target to hit a second', damage: 90, mag: 5, range: 300, interval: 1.4, reload: 3, spread: 0 }],
  ]);

  function element(tag, text, className) {
    const node = document.createElement(tag);
    if (text != null) node.textContent = text;
    if (className) node.className = className;
    return node;
  }

  function artwork(entry) {
    const art = element('div', null, 'art');
    art.setAttribute('aria-hidden', 'true');
    if (section === 'armory') {
      const icon = element('div', null, 'item-icon');
      icon.style.maskImage = `url("data:image/svg+xml,${encodeURIComponent(entry.iconSvg)}")`;
      icon.style.backgroundColor = rarityColor(entry.rarity);
      art.append(icon);
      return art;
    }
    const portrait = element('img');
    portrait.alt = '';
    portrait.onerror = () => {
      art.textContent = entry.name.split(/\s+/).slice(-2).map(word => word[0]).join('');
      art.classList.add('initials');
    };
    portrait.src = `assets/portraits/${encodeURIComponent(entry.id)}.webp`;
    art.append(portrait);
    return art;
  }

  function survivor(entry) {
    const privateMatch = new URLSearchParams(location.search).has('match');
    const join = element('button', privateMatch ? 'Leave match for lobby menu' : `Join as ${entry.name}`, 'join');
    join.setAttribute('aria-describedby', 'guide-warning');
    join.onclick = () => {
      if (privateMatch) {
        if (window.confirm('Leave this private match and return to the lobby menu?')) {
          location.replace('?menu=1');
        }
        return;
      }
      const url = new URL(location.href);
      url.searchParams.delete('menu');
      url.searchParams.delete('room');
      url.searchParams.set('character', entry.id);
      url.searchParams.set('spectate', '0');
      location.assign(url.href);
    };
    const warning = element('p', privateMatch
      ? 'You cannot change survivors during a private match. Leaving ends your session.'
      : 'Reloads the page and rejoins as a player. Your current session ends.', 'warning');
    warning.id = 'guide-warning';
    file.append(
      element('p', entry.backstory),
      element('p', 'Playable · Cosmetic choice only', 'label'),
      join, warning,
      element('h3', 'Design only · Ability not active'),
      element('strong', entry.abilityName),
      element('p', entry.ability),
    );
  }

  function armory(entry) {
    const weapon = weapons.get(entry.id);
    if (weapon) {
      const stats = element('dl');
      for (const [label, value] of [
        ['Damage', weapon.damage], ['Capacity', weapon.mag], ['Range', `${weapon.range} m`],
        ['Min. interval', `${weapon.interval} s`], ['Reload', `${weapon.reload} s`], ['Spread', `${weapon.spread} rad`],
      ]) {
        const group = element('div');
        group.append(element('dt', label), element('dd', value));
        stats.append(group);
      }
      file.append(element('p', `Playable · ${weapon.mode}`, 'label'), stats);
    }
    file.append(
      element('h3', weapon ? 'Original concept · Extra effects are design only' : 'Design only · Not playable'),
      element('p', entry.mechanics),
      element('p', `Trade-off: ${entry.drawback}`),
      element('p', `Found at: ${entry.spawn}`),
    );
  }

  function select(index) {
    selected[section] = index;
    picker.selectedIndex = index;
    for (const [i, button] of [...list.children].entries()) {
      button.setAttribute('aria-pressed', i === index);
      button.tabIndex = i === index ? 0 : -1;
    }
    const entry = records[section][index];
    const isSurvivor = section === 'survivors';
    file.style.setProperty('--ink', isSurvivor ? safeColor(entry.accent) : rarityColor(entry.rarity));
    const title = element('div');
    title.append(
      element('p', `№ ${String(entry.order).padStart(2, '0')}  /  ${entry.zoneLabel}`, 'label'),
      element('h2', entry.name),
      element('strong', isSurvivor ? `“${entry.nickname}” · ${entry.title}` : `${entry.rarity} · ${entry.category}`),
    );
    if (isSurvivor) title.append(element('p', entry.role));
    const hero = element('div', null, 'hero');
    hero.append(artwork(entry), title);
    file.replaceChildren(hero);
    if (isSurvivor) survivor(entry);
    else armory(entry);
    file.scrollTop = 0;
  }

  function showTab(tab) {
    section = tab.id;
    for (const button of tabs) {
      button.setAttribute('aria-selected', button === tab);
      button.tabIndex = button === tab ? 0 : -1;
    }
    panel.setAttribute('aria-labelledby', section);
    if (!records) return;
    panel.hidden = false;
    status.hidden = true;
    list.replaceChildren();
    picker.replaceChildren();
    records[section].forEach((entry, index) => {
      const live = weapons.has(entry.id);
      const caption = section === 'survivors' ? entry.zoneLabel : live ? 'Playable' : 'Design only';
      const button = element('button');
      const text = element('span', entry.name);
      text.append(element('small', caption));
      button.append(artwork(entry), text);
      button.onclick = () => select(index);
      list.append(button);
      picker.append(element('option', `${entry.name}${live ? ' · Playable' : ''}`));
    });
    select(selected[section]);
    list.children[selected[section]].scrollIntoView({ block: 'nearest' });
  }

  async function load() {
    if (records || loading) return;
    loading = true;
    status.textContent = 'Retrieving records…';
    try {
      const response = await fetch('assets/guide.json');
      if (!response.ok) throw new Error(`HTTP ${response.status}`);
      const { characters, items } = await response.json();
      const current = new URLSearchParams(location.search).get('character');
      selected.survivors = Math.max(0, characters.findIndex(entry => entry.id === current));
      records = { survivors: characters, armory: [...items].sort((a, b) => weapons.has(b.id) - weapons.has(a.id)) };
      showTab(byId(section));
    } catch (error) {
      records = null;
      panel.hidden = true;
      status.hidden = false;
      status.textContent = 'Records unavailable. Close and reopen the guide to retry.';
      console.warn('Field Guide:', error);
    } finally {
      loading = false;
    }
  }

  tabs.forEach(tab => tab.onclick = () => showTab(tab));
  picker.onchange = () => select(picker.selectedIndex);
  guide.onkeydown = event => {
    const inTabs = tabs.includes(event.target);
    if (!inTabs && !list.contains(event.target)) return;
    const buttons = inTabs ? tabs : list.children;
    const index = inTabs ? tabs.indexOf(event.target) : selected[section];
    const next = {
      ArrowRight: index + 1, ArrowDown: index + 1, ArrowLeft: index - 1,
      ArrowUp: index - 1, Home: 0, End: buttons.length - 1,
    }[event.key];
    if (next == null) return;
    event.preventDefault();
    const button = buttons[(next + buttons.length) % buttons.length];
    button.click();
    button.focus();
  };

  function syncLock() {
    open.hidden = Boolean(document.pointerLockElement);
    if (open.hidden && guide.open) document.exitPointerLock();
  }
  document.addEventListener('pointerlockchange', syncLock);
  syncLock();
  open.onclick = () => {
    if (document.pointerLockElement) return;
    window.__sotdGuideOpen = true;
    guide.showModal();
    load();
  };
  byId('guide-close').onclick = () => guide.close();
  guide.onclose = () => {
    window.__sotdGuideOpen = guide.open;
  };

  const RARITY_COLORS = {
    Common: '#94a3b8',
    Uncommon: '#4ade80',
    Rare: '#38bdf8',
    Epic: '#c084fc',
    Legendary: '#f59e0b'
  };

  function safeColor(value, fallback = '#94a3b8') {
    return /^#[0-9a-f]{6}$/i.test(String(value || '')) ? value : fallback;
  }

  function rarityColor(rarity) {
    return RARITY_COLORS[rarity] || RARITY_COLORS.Common;
  }
})();
