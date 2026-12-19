#!/usr/bin/env node
// Browser smoke test for Survival of the Damned (Bevy/WebGPU wasm client).
//
//   node smoke.mjs [--online] [--base URL] [--server ws://127.0.0.1:5001] [--headed]
//                  [--settle SECONDS] [--load-timeout SECONDS] [--connect-timeout SECONDS]
//
// Env equivalents: SOTD_E2E_BASE, SOTD_E2E_SERVER, SOTD_E2E_HEADED=1.
// Default base: probes http://localhost:3500 then https://localhost:3500 (self-signed OK).
//
// WebGPU launch config (verified on Apple Silicon macOS, Playwright 1.66.0 / Chromium 160):
//   headless + --enable-unsafe-webgpu --use-angle=metal  -> Apple "metal-3" adapter (hardware)
//   headless with no flags                               -> requestAdapter() returns null
//   headless + --enable-unsafe-webgpu only (headless shell) -> SwiftShader fallback adapter,
//        and canvas getCurrentTexture() is invalid, so not usable for rendering
//   headed (any flags)                                   -> Apple "metal-3" adapter
// See webgpu-probe.mjs to re-check.
//
// Outputs (tools/e2e/out/): console-offline.log, offline.png, offline-2.png,
//                          console-online.log, online.png
// Exit code: 0 pass, 1 test failure, 2 setup error.

import { chromium } from "playwright";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const OUT = path.join(HERE, "out");
fs.mkdirSync(OUT, { recursive: true });

// ---- args ---------------------------------------------------------------------------------
const argv = process.argv.slice(2);
const flag = (n) => argv.includes(`--${n}`);
const opt = (n, d) => {
  const i = argv.indexOf(`--${n}`);
  return i >= 0 && argv[i + 1] ? argv[i + 1] : d;
};
const ONLINE = flag("online");
const HEADED = flag("headed") || process.env.SOTD_E2E_HEADED === "1";
const SERVER = opt("server", process.env.SOTD_E2E_SERVER || "ws://127.0.0.1:5001");
const SETTLE_S = Number(opt("settle", "10"));
const LOAD_TIMEOUT_S = Number(opt("load-timeout", "180"));
const CONNECT_TIMEOUT_S = Number(opt("connect-timeout", "90"));
const NAME = "E2E";

const PANIC_RE = /panicked at|RuntimeError: unreachable|RuntimeError: memory access out of bounds/;
const WEBGPU_ERR_RE = /WebGPU is unavailable|No available adapters|Unable to find a GPU|requestAdapter/i;

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const log = (...a) => console.log(`[smoke ${new Date().toISOString().slice(11, 19)}]`, ...a);

class Failure extends Error {}

async function resolveBase() {
  const explicit = opt("base", process.env.SOTD_E2E_BASE);
  if (explicit) return explicit.replace(/\/$/, "");
  for (const base of ["http://localhost:3500", "https://localhost:3500"]) {
    try {
      if (base.startsWith("https")) process.env.NODE_TLS_REJECT_UNAUTHORIZED = "0"; // self-signed dev certs
      const r = await fetch(base + "/", { signal: AbortSignal.timeout(5000) });
      if (r.ok) return base;
    } catch {}
  }
  throw new Error("nothing answering on http(s)://localhost:3500 - start `trunk serve` (or use run.sh)");
}

// ---- main ---------------------------------------------------------------------------------
async function main() {
  const base = await resolveBase();
  const mode = ONLINE ? "online" : "offline";
  const url = ONLINE
    ? `${base}/?server=${encodeURIComponent(SERVER)}&name=${NAME}`
    : `${base}/?offline=1&name=${NAME}`;
  const logPath = path.join(OUT, `console-${mode}.log`);
  const logStream = fs.createWriteStream(logPath);
  const lines = []; // all console/page-error text, for assertions
  const t0 = Date.now();
  const record = (kind, text) => {
    const line = `[+${((Date.now() - t0) / 1000).toFixed(2)}s] [${kind}] ${text}`;
    lines.push(line);
    logStream.write(line + "\n");
  };

  log(`mode=${mode} headed=${HEADED} url=${url}`);
  const browser = await chromium.launch({
    headless: !HEADED,
    args: ["--enable-unsafe-webgpu", "--use-angle=metal", "--ignore-gpu-blocklist"],
  });
  const failures = [];
  try {
    const context = await browser.newContext({ viewport: { width: 1280, height: 720 }, ignoreHTTPSErrors: true });
    const page = await context.newPage();
    page.on("console", (m) => record(`console.${m.type()}`, m.text()));
    page.on("pageerror", (e) => record("pageerror", `${e.name}: ${e.message}\n${e.stack ?? ""}`));
    page.on("crash", () => record("crash", "page crashed"));
    page.on("requestfailed", (r) => record("requestfailed", `${r.url()} ${r.failure()?.errorText}`));

    const panics = () => lines.filter((l) => PANIC_RE.test(l));
    const checkPanics = (where) => {
      const p = panics();
      if (p.length) throw new Failure(`client panicked (${where}):\n${p.join("\n")}`);
    };

    await page.goto(url, { waitUntil: "domcontentloaded", timeout: 60_000 });
    const adapter = await page.evaluate(async () => {
      if (!navigator.gpu) return "navigator.gpu missing";
      const a = await navigator.gpu.requestAdapter();
      return a ? `${a.info?.vendor}/${a.info?.architecture}${a.info?.isFallbackAdapter ? " (fallback)" : ""}` : "null adapter";
    });
    log(`WebGPU adapter: ${adapter}`);
    record("smoke", `WebGPU adapter: ${adapter}`);
    if (!/^(?!null|navigator).+/.test(adapter)) throw new Failure(`WebGPU not available in browser: ${adapter}`);

    // Wait for the canvas (wasm download + init can be slow for debug builds).
    log(`waiting up to ${LOAD_TIMEOUT_S}s for canvas...`);
    const deadline = Date.now() + LOAD_TIMEOUT_S * 1000;
    while (!(await page.$("canvas"))) {
      checkPanics("before canvas");
      const status = await page.$eval("#status", (e) => (e.classList.contains("error") ? e.textContent : null)).catch(() => null);
      if (status) throw new Failure(`#status shows error before canvas appeared: ${status}`);
      if (Date.now() > deadline) throw new Failure(`no <canvas> after ${LOAD_TIMEOUT_S}s`);
      await sleep(500);
    }
    log(`canvas appeared after ${((Date.now() - t0) / 1000).toFixed(1)}s`);

    if (ONLINE) {
      log(`waiting up to ${CONNECT_TIMEOUT_S}s for "connected to ${SERVER}" in console...`);
      const cdl = Date.now() + CONNECT_TIMEOUT_S * 1000;
      while (!lines.some((l) => /connected to ws/.test(l) && !/disconnected/.test(l))) {
        checkPanics("while connecting");
        if (Date.now() > cdl) {
          const tries = lines.filter((l) => /connect/i.test(l)).slice(-5);
          throw new Failure(`no connection after ${CONNECT_TIMEOUT_S}s. Last connection lines:\n${tries.join("\n") || "(none)"}`);
        }
        await sleep(500);
      }
      log("connected");
    }

    log(`settling ${SETTLE_S}s...`);
    await sleep(SETTLE_S * 1000);
    checkPanics("after settle");

    const statusState = await page.$eval("#status", (e) => ({
      visible: getComputedStyle(e).display !== "none" && e.offsetParent !== null,
      error: e.classList.contains("error"),
      text: e.textContent,
    }));
    if (!ONLINE && !lines.some((l) => /offline sandbox/.test(l))) {
      failures.push('offline mode did not start: no "offline sandbox: spawning local match" log line (stale build?)');
    }
    if (statusState.visible || statusState.error) {
      failures.push(`#status overlay still visible (error=${statusState.error}): "${statusState.text}"`);
    }

    const shot1 = path.join(OUT, `${mode}.png`);
    await page.screenshot({ path: shot1 });
    log(`screenshot ${shot1}`);

    if (!ONLINE || flag("interact")) {
      // Interact: click canvas (pointer lock request), hold W while moving the mouse, fire.
      const box = await (await page.$("canvas")).boundingBox();
      const cx = box.x + box.width / 2, cy = box.y + box.height / 2;
      // Pointer lock is only granted in headed mode and only after bringToFront() (otherwise
      // Chromium rejects with WrongDocumentError); headless never grants it.
      await page.bringToFront();
      await page.mouse.click(cx, cy);
      await sleep(300);
      const locked = await page.evaluate(() => !!document.pointerLockElement);
      record("smoke", `pointer lock after click: ${locked}`);
      log(`pointer locked: ${locked}`);
      await page.keyboard.down("KeyW");
      for (let i = 0; i < 20; i++) {
        await page.mouse.move(cx + i * 15, cy + Math.sin(i / 3) * 40, { steps: 2 });
        await sleep(100);
      }
      await page.keyboard.up("KeyW");
      for (let i = 0; i < 4; i++) {
        await page.mouse.down();
        await sleep(80);
        await page.mouse.up();
        await sleep(250);
      }
      await page.keyboard.press("KeyE");
      await sleep(1500);
      checkPanics("after interaction");
      const shot2 = path.join(OUT, `${mode}-2.png`);
      await page.screenshot({ path: shot2 });
      log(`screenshot ${shot2}`);
      const st2 = await page.$eval("#status", (e) => ({ error: e.classList.contains("error"), text: e.textContent }));
      if (st2.error) {
        // Headless Chromium never grants pointer lock (WrongDocumentError / NotAllowedError) and
        // index.html surfaces any uncaught error in #status, so treat that case as a warning.
        if (/pointer lock/i.test(st2.text) && !HEADED) log(`WARN: #status shows pointer-lock error after click (expected headless): "${st2.text}"`);
        else failures.push(`#status shows error after interaction: "${st2.text}"`);
      }
      const plErrs = lines.filter((l) => /\[pageerror\].*pointer lock/i.test(l)).length;
      if (plErrs) log(`WARN: ${plErrs} pointer-lock page errors (client re-requests lock every frame while it is refused)`);
    }

    const errs = lines.filter((l) => /\[(console\.error|pageerror|crash)\]/.test(l));
    if (errs.length) log(`${errs.length} console error(s) (non-fatal unless panic); first: ${errs[0].slice(0, 300)}`);
    if (lines.some((l) => /\[crash\]/.test(l))) failures.push("page crashed");
  } catch (e) {
    if (!(e instanceof Failure)) throw e;
    failures.push(e.message);
  } finally {
    await browser.close().catch(() => {});
    await new Promise((r) => logStream.end(r));
    log(`console log: ${logPath} (${lines.length} lines)`);
  }

  if (failures.length) {
    console.error(`\nSMOKE FAIL (${mode}):\n - ${failures.join("\n - ")}`);
    process.exit(1);
  }
  console.log(`\nSMOKE PASS (${mode})`);
}

main().catch((e) => {
  console.error(`SMOKE SETUP ERROR: ${e?.stack || e}`);
  process.exit(2);
});
