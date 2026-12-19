(() => {
    'use strict';
    const $ = id => document.getElementById(id);
    const params = new URLSearchParams(location.search);
    const modes = {
        classic: 'Standard battle royale. Last survivor wins.',
        blitz: 'Start with a carbine. The zone moves 3× faster.',
        snipers: 'Sniper rifles only. Make every shot count.',
        esports: 'Crownfall Circuit. Sixteen trios, relay cores, shields and series scoring.',
    };
    const character = $('character');
    const target = $('target');
    let room, socket, pending, timeout, identity;
    let survivors = [];

    function notice(text, error = false) {
        $('notice').textContent = text;
        $('notice').classList.toggle('warning', error);
    }

    // Rust decodes percent escapes, not form-style '+' spaces.
    function page(values, preserveServer = true) {
        const url = new URL(location.pathname, location.origin);
        url.search = new URLSearchParams(values);
        if (preserveServer && params.has('server')) url.searchParams.set('server', params.get('server'));
        return url.href.replaceAll('+', '%20');
    }

    function server() {
        const scheme = location.protocol === 'https:' ? 'wss' : 'ws';
        const url = new URL(params.get('server') ?? `${scheme}://${location.host}/ws`);
        if (!['ws:', 'wss:'].includes(url.protocol) || url.username || url.password ||
            url.search || url.hash || !/^\/ws\/?$/.test(url.pathname)) {
            throw new Error('Expected a WebSocket URL ending in /ws');
        }
        return url.origin + '/ws';
    }

    function select(index) {
        const entry = survivors[index];
        character.selectedIndex = index;
        $('serial').textContent = `Survivor ${String(index + 1).padStart(2, '0')} / ${survivors.length}`;
        $('portrait').src = `assets/portraits/${encodeURIComponent(entry.id)}.webp`;
        $('name').placeholder = entry.name;
    }

    async function load() {
        try {
            const response = await fetch('assets/guide.json');
            const {characters} = await response.json();
            if (!characters.length) throw new Error();
            survivors = characters;
            character.replaceChildren(...characters.map(c => new Option(c.name, c.id)));
            select(Math.max(0, characters.findIndex(c => c.id === params.get('character'))));
        } catch {
            notice('Survivors unavailable. Reload to try again.', true);
        }
        controls();
    }

    function player() {
        return {name: $('name').value.trim() || $('name').placeholder, character: character.value};
    }

    $('prev').onclick = () => select((character.selectedIndex + survivors.length - 1) % survivors.length);
    $('next').onclick = () => select((character.selectedIndex + 1) % survivors.length);
    character.onchange = () => select(character.selectedIndex);
    $('quick').onclick = () => location.assign(page({play: 1, spectate: 0, ...player()}));
    $('spectate').onclick = () => location.assign(page({spectate: 1}));
    $('practice').onclick = () => location.assign(page({offline: 1, spectate: 0, ...player()}, false));
    $('lobbies').onclick = () => location.assign(page({menu: 1}));

    const botCount = () => room.players.filter(p => p.bot).length;
    const capacity = () => room?.mode === 'esports' ? 48 : 32;
    const sameSeries = (a, b) => a?.games === b?.games && a?.finals === b?.finals;
    function renderSeries(circuit) {
        $('series-controls').hidden = !circuit;
        if (!circuit) return;
        const {games, finals} = room.effectiveSeries;
        const format = !room.series ? 'inherit' : finals ? 'finals' : games === 1 ? 'single' : 'regular';
        $('series-format').value = format;
        const length = $('series-games');
        $('series-length').hidden = format !== 'regular' && format !== 'finals';
        if (!$('series-length').hidden) {
            const min = finals ? 6 : 2;
            if (length.options[0]?.value !== String(min)) {
                length.replaceChildren(...Array.from({length: 11 - min}, (_, i) => new Option(min + i, min + i)));
            }
            length.value = games;
        }
        const description = finals
            ? `Up to ${games} games. From game six, enter with at least 60 points and win to clinch; otherwise standings decide at the cap.`
            : games === 1 ? 'One game; no series standings.' : `${games} games. Cumulative standings decide the champion.`;
        $('series-description').textContent = (format === 'inherit' ? 'Server default: ' : '') + description +
            (games > 10 ? ' This exceeds the private series range; the worker will stop after 90 minutes. Choose a shorter series here.' : '');
    }
    function controls() {
        $('home').hidden = !!room;
        $('lobby').hidden = !room;
        $('rooms').setAttribute('aria-busy', !!pending);
        for (const el of $('home').querySelectorAll('button, input, select')) {
            el.disabled = !!pending || (!survivors.length && !['spectate', 'code', 'name'].includes(el.id));
        }
        if (!room) return;
        const host = room.host === room.you;
        $('settings').disabled = !host || !!pending || room.starting;
        $('start').hidden = !host;
        $('start').disabled = $('settings').disabled || !room.competitors;
        $('leave').disabled = !!pending || room.starting;
        $('lower').disabled = room.target <= 1;
        $('raise').disabled = room.target >= capacity();
        $('remove').disabled = !botCount();
        $('add').disabled = room.competitors >= capacity();
        target.max = capacity();
        $('fill').disabled = room.competitors >= room.target;
    }

    function render() {
        controls();
        const bots = botCount();
        $('room-code').textContent = room.code;
        const circuit = room.mode === 'esports';
        renderSeries(circuit);
        const host = room.host === room.you;
        const desks = room.players.filter(p => p.role === 'caster').length;
        $('invite-caster').hidden = $('seat-controls').hidden = !circuit || !host;
        $('counts').textContent = `${room.competitors} / ${capacity()}   ·   Humans ${room.competitors - bots}   ·   Bots ${bots}` +
            (circuit ? `   ·   Caster desks ${desks} / 4` : '');
        const positions = circuit ? Array.from({length: 52}, (_,slot) =>
            room.players.find(p => p.slot === slot) || {slot, name:'Open'}) : room.players;
        if (circuit) positions.push(...room.players.filter(p => p.role === 'requested'));
        $('players').replaceChildren(...positions.map((p, i) => {
            const row = document.createElement('li');
            row.classList.toggle('bot', p.bot);
            const number = document.createElement('span');
            number.textContent = circuit ? positionLabel(p.slot) : String(i + 1).padStart(2, '0');
            const name = document.createElement('bdi');
            name.textContent = p.name;
            const tags = document.createElement('strong');
            tags.textContent = [p.id === room.you && 'YOU', p.id === room.host && 'HOST', p.bot ? 'BOT' : p.role === 'caster' ? 'CASTER' : p.id && 'HUMAN']
                .filter(Boolean).join(' · ');
            row.append(number, name, tags);
            return row;
        }));
        if (circuit && host) {
            const picker = $('seat-member'), prev = picker.value;
            picker.replaceChildren(...room.players.map(p => new Option(`${p.name} · ${positionLabel(p.slot)}`, p.id)));
            if (room.players.some(p => p.id === prev)) picker.value = prev;
            syncSeat();
        }
        const self = room.players.find(p => p.id === room.you);
        const role = host ? 'Host controls' : 'Match rules · Host controls only';
        $('role').textContent = !circuit ? role : `${role} · ${self.role === 'requested' ?
            'Caster request awaiting approval' : self.role === 'caster' ?
            `Approved ${positionLabel(self.slot)} · You will launch in broadcast mode` : positionLabel(self.slot)}`;
        $('start').firstChild.textContent = circuit && self.role === 'caster' ? 'Start & cast ' : 'Start Now ';
        for (const button of $('modes').children) {
            button.setAttribute('aria-pressed', button.dataset.mode === room.mode);
        }
        $('description').textContent = modes[room.mode];
        if (document.activeElement !== target || target.disabled || $('settings').disabled) target.value = room.target;
        $('auto').checked = room.auto;
        $('bots').textContent = `Bots · ${bots}`;
        $('difficulty').value = room.difficulty;
        $('countdown').textContent = room.starting ? 'Launching match…' :
            room.countdown != null ? `Starting in ${Math.ceil(room.countdown)}s` :
            room.host === room.you ? 'Ready to start · Solo allowed' : 'Waiting for host';
    }

    function reset(message, error = true) {
        clearTimeout(timeout);
        if (room) $('code').value = room.code;
        socket?.close();
        socket = room = pending = null;
        $('manual-copy').hidden = true;
        controls();
        notice(message, error);
    }

    function play({ticket, code, mode, claim, watch, casterAuth}) {
        if (!room || room.code !== code || !ticket || !Object.hasOwn(modes, mode)) {
            return reset('Invalid match details. Match not joined.');
        }
        try {
            const endpoint = `${server()}/play/${encodeURIComponent(ticket)}`;
            if (mode === 'esports' && !/^[a-f0-9]{32}$/.test(claim)) return reset('Missing seat reservation.');
            sessionStorage.setItem(`sotd.match.${code}`, JSON.stringify({server: endpoint, claim}));
        } catch {
            return reset('Cannot open match. Allow session storage and try again.');
        }
        clearTimeout(timeout);
        socket.close();
        socket = null;
        location.replace(page({play: 1, spectate: watch ? 1 : 0, ...(watch && {broadcast:1}),
            ...(casterAuth && {caster:1}), match: code, mode, ...identity}, false));
    }

    // A countdown tick or another player's arrival may precede our command's response.
    function acknowledged() {
        switch (pending?.type) {
            case 'settings': return ['mode', 'target', 'auto', 'difficulty'].every(key => pending[key] === room[key])
                && sameSeries(pending.series, room.series);
            case 'bots': return pending.count === botCount();
            case 'start': return room.starting;
            case 'leave': return false;
            default: return true;
        }
    }

    function receive(data) {
        if (data.type === 'play') return play(data);
        if (data.type === 'closed') return reset('Room closed or caster request dismissed.');
        if (data.type === 'left') return reset('Left lobby.', false);
        if (data.type === 'error') {
            if (!room) return reset(data.message);
            clearTimeout(timeout);
            pending = null;
            notice(data.message, true);
        } else if (data.type === 'room') {
            room = data;
            if (pending && acknowledged()) {
                pending = null;
                clearTimeout(timeout);
                notice('');
            }
            if (room.starting) {
                clearTimeout(timeout);
                timeout = setTimeout(() => reset('Match launch timed out. Match not joined.'), 30000);
            }
        } else {
            return reset('Unexpected lobby response. Please reconnect.');
        }
        render();
    }

    function send(command) {
        if (pending) return;
        pending = command;
        controls();
        notice(room ? 'Updating lobby…' : 'Connecting to lobby…');
        timeout = setTimeout(() => reset('Lobby request timed out. Please reconnect.'), 12000);
        try {
            if (room) {
                socket.send(JSON.stringify(command));
                return;
            }
            const ws = new WebSocket(`${server()}/rooms`);
            socket = ws;
            ws.onopen = () => {
                if (socket === ws) ws.send(JSON.stringify(command));
            };
            ws.onmessage = event => {
                if (socket !== ws) return;
                try {
                    receive(JSON.parse(event.data));
                } catch {
                    reset('Invalid lobby response. Please reconnect.');
                }
            };
            ws.onclose = ws.onerror = () => {
                if (socket === ws) reset(room ? 'Connection lost. Join again using the code.' : 'Lobby unavailable. Try again.');
            };
        } catch {
            reset('Cannot connect. Check the lobby server address.');
        }
    }

    function createLobby(mode, target) {
        identity = player();
        send({type: 'create', name: identity.name, mode, target, auto: false});
    }
    $('create').onclick = () => createLobby('classic', 8);
    $('esports').onclick = () => createLobby('esports', 48);
    $('join-form').onsubmit = event => {
        event.preventDefault();
        const code = $('code').value.trim().toUpperCase();
        if (!/^[A-Z0-9]{6}$/.test(code)) {
            notice('Enter a six-character lobby code (letters and digits).', true);
            $('code').focus();
            return;
        }
        identity = player();
        send({type: 'join', name: identity.name, code, watch: $('join-role').value === 'watch'});
    };
    function settings(update) {
        if (Object.keys(update).every(key => update[key] === room[key])) return;
        const {mode, target, auto, difficulty} = room;
        const command = {type: 'settings', mode, target, auto, difficulty, series: room.series, ...update};
        if (command.mode !== 'esports') {
            delete command.series;
            command.target = Math.min(32, command.target);
        }
        send(command);
    }
    for (const button of $('modes').children) button.onclick = () => {
        const mode = button.dataset.mode;
        settings(mode === 'esports' && room.target < 48 ? {mode, target: 48} : {mode});
    };
    $('lower').onclick = () => settings({target: room.target - 1});
    $('raise').onclick = () => settings({target: room.target + 1});
    target.onkeydown = e => { if (e.key === 'Enter') target.blur(); };
    target.onchange = () => {
        if (target.checkValidity()) settings({target: target.valueAsNumber});
        else {
            target.value = room.target;
            notice(`Enter a whole number from 1 to ${capacity()}.`, true);
        }
    };
    $('auto').onchange = () => settings({auto: $('auto').checked});
    $('difficulty').onchange = () => settings({difficulty: $('difficulty').value});
    $('series-format').onchange = () => {
        const format = $('series-format').value;
        settings({series: format === 'inherit' ? null :
            {games: {single: 1, regular: 3, finals: 10}[format], finals: format === 'finals'}});
    };
    $('series-games').onchange = () => settings({series: {...room.series, games: Number($('series-games').value)}});
    $('add').onclick = () => send({type: 'bots', count: botCount() + 1});
    $('remove').onclick = () => send({type: 'bots', count: botCount() - 1});
    $('fill').onclick = () => send({type: 'bots', count: room.target - room.competitors + botCount()});
    function positionLabel(slot) {
        if (slot == null) return 'Pending approval';
        return slot < 48 ? `Trio ${Math.floor(slot/3)+1} · ${slot%3+1}` : `Desk ${slot-47}`;
    }
    const positions = $('seat-position');
    positions.replaceChildren(...Array.from({length:48}, (_,i) => new Option(positionLabel(i), i)), new Option('Approve caster desk','cast'));
    function syncSeat() {
        const p = room.players.find(p => p.id === $('seat-member').value);
        if (!p) return;
        positions.value = p.slot != null && p.slot < 48 ? String(p.slot) : 'cast';
        positions.options[48].disabled = p.bot;
        $('dismiss-seat').disabled = p.id === room.you || !['caster','requested'].includes(p.role);
    }
    $('seat-member').onchange = syncSeat;
    $('assign-seat').onclick = () => {
        const member = $('seat-member').value;
        const p = room.players.find(p => p.id === member);
        const slot = positions.value === 'cast' ? null : Number(positions.value);
        if (slot == null ? p.role === 'caster' : p.slot === slot) return;
        send({type:'assign', member, slot});
    };
    $('dismiss-seat').onclick = () => send({type:'dismiss', member:$('seat-member').value});
    $('start').onclick = () => send({type: 'start'});
    $('leave').onclick = () => {
        history.replaceState(null, '', page({menu: 1}));
        send({type: 'leave'});
    };

    async function copy(value, label) {
        $('manual-copy').hidden = true;
        try {
            await navigator.clipboard.writeText(value);
            notice(`${label} copied.`);
        } catch {
            const input = $('manual-copy');
            input.hidden = false;
            input.value = value;
            input.select();
            notice(`Copy the selected ${label.toLowerCase()}.`);
        }
    }
    $('copy-code').onclick = () => copy(room.code, 'Code');
    $('copy-link').onclick = () => copy(page({room: room.code}), 'Link');
    $('invite-caster').onclick = () => copy(page({room:room.code, watch:1}), 'Caster request link');

    function sync() {
        const menu = !!window.__sotdMenu;
        document.documentElement.classList.toggle('menu', menu);
        $('rooms').hidden = !menu;
        $('lobbies').hidden = menu || !!document.pointerLockElement;
        if (menu && document.pointerLockElement) document.exitPointerLock();
    }
    $('name').value = (params.get('name') || '').slice(0, 24);
    $('code').value = (params.get('room') || '').toUpperCase();
    $('join-role').value = params.get('watch') === '1' ? 'watch' : 'play';
    window.addEventListener('sotd-menu-change', sync);
    document.addEventListener('pointerlockchange', sync);
    sync();
    controls();
    if (window.__sotdMenu) load();
})();
