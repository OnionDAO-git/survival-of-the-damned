// Run `node tools/e2e/portraits.mjs` with design/previews served on loopback:3600.
import { chromium } from "playwright";
import { mkdir, writeFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";

const output = new URL("../../assets/portraits/", import.meta.url);
const url = "http://127.0.0.1:3600/portraits.html";
const browser = await chromium.launch({ args: ["--use-angle=metal"] });
try {
  const page = await browser.newPage();
  await page.route("http://127.0.0.1:3600/game-portraits/**", route => {
    const { pathname } = new URL(route.request().url());
    const id = /^\/game-portraits\/([a-z0-9-]+)\.glb$/.exec(pathname)?.[1];
    if (!id) return route.abort();
    return route.fulfill({
      path: fileURLToPath(new URL(`../../assets/survivors/${id}.glb`, import.meta.url)),
      contentType: "model/gltf-binary",
    });
  });
  await page.route(url, route => route.fulfill({
    contentType: "text/html",
    body: `<!doctype html>
      <script type="importmap">{"imports":{
        "three":"./vendor/three/build/three.module.js",
        "three/addons/":"./vendor/three/examples/jsm/"
      }}</script>
      <script src="./characters.js"></script>
      <script src="./glb-viewer.js"></script>`,
  }));
  await page.goto(url);
  const portraits = await page.evaluate(async () => {
    const results = [];
    const canvas = document.createElement("canvas");
    canvas.width = 320;
    canvas.height = 410;
    const ctx = canvas.getContext("2d", { willReadFrequently: true });
    const image = new Image();
    for (const { id, visual } of window.PREVIEW_CHARACTERS) {
      if (!/^[a-z0-9-]+$/.test(id)) throw Error(`Invalid survivor: ${id}`);
      // Game models have baked palettes and face -Z.
      const result = await window.SOTDGLBViewer.renderThumbnail(`/game-portraits/${id}.glb`, {
        width: canvas.width, height: canvas.height, accentColor: visual.accent,
        fitPadding: 1.12, cameraDirection: [-0.34, 0.22, -1], pixelRatio: 1,
      });
      image.src = result.dataUrl ?? result;
      await image.decode();
      ctx.clearRect(0, 0, canvas.width, canvas.height);
      ctx.drawImage(image, 0, 0);
      const webp = canvas.toDataURL("image/webp", 0.88);
      if (!webp.startsWith("data:image/webp;base64,")) throw Error("WebP unavailable");

      // Check decoded output, not just the intermediate thumbnail.
      image.src = webp;
      await image.decode();
      ctx.clearRect(0, 0, canvas.width, canvas.height);
      ctx.drawImage(image, 0, 0);
      const { data } = ctx.getImageData(0, 0, canvas.width, canvas.height);
      let visible = 0, min = 765, max = 0;
      for (let i = 0; i < data.length; i += 4) {
        if (data[i + 3] < 128) continue;
        visible++;
        const brightness = data[i] + data[i + 1] + data[i + 2];
        min = Math.min(min, brightness);
        max = Math.max(max, brightness);
      }
      if (visible < 5000 || max - min < 100) throw Error(`Blank portrait: ${id}`);
      results.push({ id, visible, base64: webp.split(",")[1] });
    }
    return results;
  });
  if (portraits.length !== 20 || new Set(portraits.map(p => p.id)).size !== 20) {
    throw Error("Expected 20 distinct survivor IDs");
  }
  await mkdir(output, { recursive: true });
  for (const { id, base64, visible } of portraits) {
    const bytes = Buffer.from(base64, "base64");
    await writeFile(new URL(`${id}.webp`, output), bytes);
    console.log(`${id}: ${bytes.length} bytes, ${visible} visible pixels`);
  }
} finally {
  await browser.close();
}
