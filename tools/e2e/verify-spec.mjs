// Spectator verification: load http://localhost:3510/ (no query; SOTD_PREVIEW=1 default),
// wait for a local replicated player, watch ~22s, screenshot, assert no panics.
import { chromium } from "playwright";
import fs from "node:fs";

const PANIC_RE = /panicked at|RuntimeError: unreachable|memory access out of bounds/;
const lines = [];
const t0 = Date.now();
const record = (kind, text) => {
  const line = `[+${((Date.now() - t0) / 1000).toFixed(1)}s] [${kind}] ${text}`;
  lines.push(line);
};

const browser = await chromium.launch({
  headless: true,
  args: ["--enable-unsafe-webgpu", "--use-angle=metal", "--ignore-gpu-blocklist"],
});
try {
  const page = await browser.newPage({ viewport: { width: 1280, height: 800 }, ignoreHTTPSErrors: true });
  page.on("console", (m) => record("console", `${m.type()}: ${m.text()}`));
  page.on("pageerror", (e) => record("pageerror", String(e)));
  await page.goto(process.env.SOTD_PREVIEW_URL || "https://ultralight-gym.tail5dda0c.ts.net:3510/", { waitUntil: "domcontentloaded", timeout: 60000 });

  // wait for canvas + local player evidence in console log or DOM status
  let foundPlayer = false;
  const deadline = Date.now() + 90000;
  while (Date.now() < deadline) {
    const txt = lines.join("\n");
    if (/local player|found local|LocalPlayer|spawned our player|sent SetName/i.test(txt)) { foundPlayer = true; break; }
    const canvas = await page.$("canvas");
    if (canvas && /SetName/.test(txt)) { foundPlayer = true; break; }
    await new Promise((r) => setTimeout(r, 1000));
  }
  console.log("found local player evidence:", foundPlayer);
  console.log("waiting 22s of spectating...");
  await new Promise((r) => setTimeout(r, 22000));
  await page.screenshot({ path: "/tmp/sotd-final.png" });
  const all = lines.join("\n");
  const panics = all.split("\n").filter((l) => PANIC_RE.test(l));
  console.log("panic lines:", panics.length);
  if (panics.length) console.log(panics.slice(0, 5).join("\n"));
  fs.writeFileSync("/tmp/sotd-verify-console.log", all);
  // some signal about what the page is doing
  const interesting = all.split("\n").filter((l) => /match|zone|connect|spectat|WatchOnly|SetName|error|warn/i.test(l)).slice(0, 40);
  console.log(interesting.join("\n"));
  console.log(panics.length === 0 && foundPlayer ? "VERIFY-OK" : "VERIFY-FAIL");
} finally {
  await browser.close();
}
