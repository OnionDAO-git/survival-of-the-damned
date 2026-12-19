// Standalone WebGPU probe: tries several Chromium launch configs and reports which ones
// give a working navigator.gpu.requestAdapter() (+ a device). Usage: node webgpu-probe.mjs
import { chromium } from "playwright";
import http from "node:http";

const PAGE = `<!doctype html><html><body><canvas id=c width=64 height=64></canvas><script>
window.probe = (async () => {
  if (!navigator.gpu) return { ok: false, err: "navigator.gpu undefined (isSecureContext=" + isSecureContext + ")" };
  const adapter = await navigator.gpu.requestAdapter({ powerPreference: "high-performance" });
  if (!adapter) return { ok: false, err: "requestAdapter() returned null" };
  const info = adapter.info || {};
  const device = await adapter.requestDevice();
  const ctx = document.getElementById("c").getContext("webgpu");
  ctx.configure({ device, format: navigator.gpu.getPreferredCanvasFormat() });
  const enc = device.createCommandEncoder();
  const pass = enc.beginRenderPass({ colorAttachments: [{ view: ctx.getCurrentTexture().createView(), loadOp: "clear", clearValue: {r:1,g:0,b:0,a:1}, storeOp: "store" }] });
  pass.end(); device.queue.submit([enc.finish()]);
  await device.queue.onSubmittedWorkDone();
  return { ok: true, vendor: info.vendor, architecture: info.architecture, device: info.device, description: info.description,
           isFallback: info.isFallbackAdapter ?? adapter.isFallbackAdapter, features: [...adapter.features].length };
})().catch(e => ({ ok: false, err: String(e) }));
</script></body></html>`;

const server = http.createServer((_, res) => { res.writeHead(200, { "content-type": "text/html" }); res.end(PAGE); });
await new Promise(r => server.listen(0, "127.0.0.1", r));
const url = `http://localhost:${server.address().port}/`;

const configs = [
  { name: "headless (new), no flags", headless: true, args: [] },
  { name: "headless, --enable-unsafe-webgpu", headless: true, args: ["--enable-unsafe-webgpu"] },
  { name: "headless, --enable-unsafe-webgpu --use-angle=metal", headless: true, args: ["--enable-unsafe-webgpu", "--use-angle=metal"] },
  { name: "headless, --enable-unsafe-webgpu --enable-features=Vulkan,WebGPU", headless: true, args: ["--enable-unsafe-webgpu", "--enable-features=Vulkan,WebGPU"] },
  { name: "headless chromium channel (new headless), --enable-unsafe-webgpu", headless: true, channel: "chromium", args: ["--enable-unsafe-webgpu"] },
  { name: "headless chromium channel, --enable-unsafe-webgpu --use-angle=metal", headless: true, channel: "chromium", args: ["--enable-unsafe-webgpu", "--use-angle=metal"] },
  { name: "headed, no flags", headless: false, args: [] },
  { name: "headed, --enable-unsafe-webgpu", headless: false, args: ["--enable-unsafe-webgpu"] },
];
const only = process.argv[2];
for (const c of configs) {
  if (only && !c.name.includes(only)) continue;
  let browser;
  try {
    browser = await chromium.launch({ headless: c.headless, channel: c.channel, args: c.args });
    const page = await browser.newPage();
    const logs = [];
    page.on("console", m => logs.push(m.text()));
    await page.goto(url);
    const r = await Promise.race([page.evaluate(() => window.probe), new Promise(r => setTimeout(() => r({ ok: false, err: "timeout 20s" }), 20000))]);
    console.log(`${r.ok ? "PASS" : "FAIL"}  [${c.name}] (${browser.version()})  ${JSON.stringify(r)}${logs.length ? "  console: " + logs.join(" | ") : ""}`);
  } catch (e) {
    console.log(`ERROR [${c.name}] ${String(e).split("\n")[0]}`);
  } finally { await browser?.close(); }
}
server.close();
