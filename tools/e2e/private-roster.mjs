// Exercise the real browser menu, control WS, child worker, wasm clients and a
// headless bot. Set SOTD_ROOMS_BASE to a served trunk build and SOTD_ROOMS_SERVER
// to an isolated, matching gateway ending in /ws. No fixed credentials.
// --handoff-only can point at the source files without a compiled wasm bundle.
import assert from 'node:assert/strict';
import {chromium} from 'playwright';

const base = process.env.SOTD_ROOMS_BASE ?? 'http://127.0.0.1:3511';
const server = process.env.SOTD_ROOMS_SERVER ?? 'ws://127.0.0.1:5123/ws';
const browser = await chromium.launch({args:['--enable-unsafe-webgpu','--use-angle=metal','--ignore-gpu-blocklist']});
try {
    const host = await browser.newPage(), cast = await browser.newPage();
    const url = new URL(base);
    url.search = new URLSearchParams({menu:1,server});
    for (const [page,name] of [[host,'RosterHost'],[cast,'RosterCaster']]) {
        await page.goto(url.href, {waitUntil:'domcontentloaded', timeout:90000});
        await page.locator('#name').fill(name);
    }
    await host.locator('#esports').click();
    await host.locator('#room-code').waitFor();
    const code = await host.locator('#room-code').textContent();
    await cast.locator('#code').fill(code);
    await cast.locator('#join-role').selectOption('watch');
    await cast.locator('#join').click();
    const caster = host.locator('#seat-member option').filter({hasText:'RosterCaster'});
    await caster.waitFor({state:'attached'});
    await host.locator('#seat-member').selectOption(await caster.getAttribute('value'));
    await host.locator('#seat-position').selectOption('cast');
    await host.locator('#assign-seat').click();
    await cast.waitForFunction(() => document.querySelector('#counts').textContent.includes('desks 1 / 4'));
    await host.locator('#add').click();
    await host.waitForFunction(() => document.querySelector('#counts').textContent.includes('Bots 1'));
    await host.locator('#seat-member').selectOption(await host.locator('#seat-member option').filter({hasText:'RosterHost'}).getAttribute('value'));
    await host.locator('#seat-position').selectOption('47');
    await host.locator('#assign-seat').click();
    await cast.waitForFunction(() => [...document.querySelectorAll('#players li')].some(
        el => el.firstChild.textContent === 'Trio 16 · 3' && el.querySelector('bdi').textContent === 'RosterHost'));
    const registered = new Set();
    for (const page of [host,cast]) page.on('console', msg => {
        if (msg.text().includes('sent JoinLobby')) registered.add(page);
    });
    await host.locator('#start').click();
    const records = [];
    for (const [page,watch] of [[host,false],[cast,true]]) {
        await page.waitForURL(u => u.searchParams.get('match') === code, {timeout:30000});
        const params = new URL(page.url()).searchParams;
        assert.equal(params.get('spectate'), watch ? '1' : '0');
        assert.equal(params.has('broadcast'), watch);
        const record = await page.evaluate(code => JSON.parse(sessionStorage.getItem(`sotd.match.${code}`)), code);
        // Don't echo a credential even when an assertion fails.
        assert.ok(/^[0-9a-f]{32}$/.test(record.claim));
        assert.ok(record.server.startsWith(`${server}/play/`));
        assert.ok(!page.url().includes(record.claim) && !page.url().includes('/play/'));
        records.push(record);
    }
    assert.ok(records[0].claim !== records[1].claim && records[0].server !== records[1].server);
    const handoffOnly = process.argv.includes('--handoff-only');
    const deadline = Date.now() + (handoffOnly ? 0 : 90000);
    while (registered.size < 2 && Date.now() < deadline) await new Promise(r => setTimeout(r,250));
    if (!handoffOnly) assert.equal(registered.size,2,'both wasm clients must send registration on their private worker connections');
    console.log('PASS: browser assigned trio 16/3 and approved separate caster;', handoffOnly ? 'two tab-private handoffs' : 'two wasm registrations');
} finally {
    await browser.close();
}
