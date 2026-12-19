// UI-only: fixture pages are fulfilled in-memory. No server, real token or network needed.
import { chromium } from 'playwright';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';

const js = await readFile(new URL('../../assets/caster.js', import.meta.url), 'utf8');
const browser = await chromium.launch();
try {
    const page = await browser.newPage();
    await page.route('**/*', route => route.fulfill({ contentType: 'text/html', body: `<body><script>${js}</script>` }));
    await page.goto('https://game.test/?broadcast=1');
    assert.equal(await page.locator('dialog').count(), 0);
    await page.goto('https://game.test/?broadcast=1&caster=1');
    assert.equal(await page.locator('dialog[open] input[type=password]').count(), 1);
    await page.locator('button').click();
    assert.equal(await page.evaluate(() => window.__sotdCasterWaiting), true);
    const accepted = await page.evaluate(() => {
        const value = crypto.randomUUID().replaceAll('-', '');
        document.querySelector('input').value = value;
        document.querySelector('button').click();
        return window.__sotdCasterValue === value && !window.__sotdCasterWaiting &&
            !document.querySelector('input') && !location.href.includes(value) && !localStorage.length && !sessionStorage.length;
    });
    assert.equal(accepted, true);
    await page.reload();
    assert.equal(await page.evaluate(() => window.__sotdCasterValue), undefined);
    await page.goto('http://game.test/?broadcast=1&caster=1');
    assert.equal(await page.locator('input').count(), 0);
    assert.equal(await page.evaluate(() => window.__sotdCasterWaiting), true);
    console.log('PASS: open practice, private desk, memory-only entry and HTTPS requirement');
} finally {
    await browser.close();
}
