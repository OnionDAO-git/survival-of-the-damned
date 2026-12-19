#!/usr/bin/env node
// Three.js river smoke test. Run against the design server:
// node tools/e2e/water.mjs http://127.0.0.1:8766
// Hooks are injected into the test response; no debug globals ship with the map.
import assert from 'node:assert/strict';
import { mkdir } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright';

const base = (process.argv[2] || 'http://127.0.0.1:8766').replace(/\/$/, '');
const out = fileURLToPath(new URL('./out/', import.meta.url));
await mkdir(out, { recursive: true });
const browser = await chromium.launch({ headless: true, args: ['--use-angle=metal'] });
const errors = [];
try {
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
  page.on('pageerror', error => errors.push(error.message));
  page.on('console', message => {
    if (message.type() === 'error') errors.push(message.text());
  });
  await page.route(`${base}/?view=river`, async route => {
    const response = await route.fetch();
    const html = (await response.text())
      .replace('      requestAnimationFrame(animate);',
        '      if (!window.__freezeWaterReview) requestAnimationFrame(animate);')
      .replace('\n    requestAnimationFrame(animate);', `
    window.__waterReview = { riverWater, waterBridges, camera, controls, renderer, scene, applyMood };
    requestAnimationFrame(animate);`);
    await route.fulfill({ response, body: html });
  });
  await page.goto(`${base}/?view=river`, { waitUntil: 'networkidle' });
  await page.waitForFunction(() => window.__waterReview && document.querySelector('#loader.hidden'));
  await page.waitForTimeout(1800);
  const startTime = await page.evaluate(() => __waterReview.riverWater.mesh.material.uniforms.uTime.value);
  await page.waitForTimeout(250);
  assert.ok(await page.evaluate(t => __waterReview.riverWater.mesh.material.uniforms.uTime.value > t, startTime),
    'The live animation loop must advance water time');
  await page.screenshot({ path: `${out}water-riverbank-day.png` });
  for (const mood of ['dusk', 'night']) {
    await page.locator(`[data-mood="${mood}"]`).click();
    // The atmosphere transitions gradually; capture the settled sky and its reflection.
    await page.waitForTimeout(1800);
    await page.screenshot({ path: `${out}water-riverbank-${mood}.png` });
  }
  await page.locator('[data-mood="day"]').click();
  await page.waitForTimeout(1800);

  // Freeze the rest of the map and render two times at one fixed camera.
  // Pixel changes then come from water/wakes/buoys, not moving trains or UI.
  await page.evaluate(() => { window.__freezeWaterReview = true; });
  await page.waitForTimeout(200);
  const motion = await page.evaluate(() => {
    const { riverWater, waterBridges, renderer, scene, camera } = __waterReview;
    const gl = renderer.getContext();
    function frame(t) {
      riverWater.update(t);
      waterBridges.update(t);
      riverWater.render(camera);
      renderer.render(scene, camera);
      const pixels = new Uint8Array(gl.drawingBufferWidth * gl.drawingBufferHeight * 4);
      gl.readPixels(0, 0, gl.drawingBufferWidth, gl.drawingBufferHeight, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
      return pixels;
    }
    const a = frame(12), repeat = frame(12), b = frame(13.5);
    let changed = 0, repeated = 0;
    for (let i = 0; i < a.length; i += 4) {
      const delta = Math.abs(a[i] - b[i]) + Math.abs(a[i + 1] - b[i + 1]) + Math.abs(a[i + 2] - b[i + 2]);
      if (delta > 12) changed++;
      if (a[i] !== repeat[i] || a[i + 1] !== repeat[i + 1] || a[i + 2] !== repeat[i + 2]) repeated++;
    }
    return { changed, repeated, pixels: a.length / 4, glError: gl.getError() };
  });
  assert.equal(motion.repeated, 0, 'The same water time must render identically');
  assert.ok(motion.changed > 5000, `Water motion must visibly change pixels: ${JSON.stringify(motion)}`);
  assert.equal(motion.glError, 0, 'Water passes must not produce WebGL errors');

  // Resizing a riverbank inspection must preserve its camera and resize targets.
  const beforeResize = await page.evaluate(() => __waterReview.camera.position.toArray());
  await page.setViewportSize({ width: 900, height: 650 });
  await page.waitForFunction(() => __waterReview.renderer.domElement.width === 900);
  await page.evaluate(() => {
    const { riverWater, renderer, scene, camera } = __waterReview;
    riverWater.render(camera);
    renderer.render(scene, camera);
  });
  const resized = await page.evaluate(() => {
    const { riverWater, camera } = __waterReview;
    const u = riverWater.mesh.material.uniforms;
    return { position: camera.position.toArray(), size: u.uResolution.value.toArray(),
      reflectionWidth: u.uReflection.value.image.width, near: camera.near };
  });
  assert.deepEqual(resized.position, beforeResize);
  assert.deepEqual(resized.size, [900, 650]);
  assert.equal(resized.reflectionWidth, 450);

  // Return to the overview through the actual UI and resume normal animation.
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.evaluate(() => {
    window.__freezeWaterReview = false;
    __waterReview.applyMood('dusk');
  });
  // Reload to restore the requestAnimationFrame chain stopped above.
  await page.reload({ waitUntil: 'networkidle' });
  await page.locator('[data-zone="overview"]').click();
  await page.waitForTimeout(1500);
  await page.screenshot({ path: `${out}water-overview.png` });
  assert.deepEqual(errors, [], `Browser/shader errors:\n${errors.join('\n')}`);
  console.log(`PASS: live animation, deterministic frames, ${motion.changed} moving pixels, day/dusk/night, resize, overview; no browser/shader errors.`);
} finally {
  await browser.close();
}
