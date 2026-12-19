#!/usr/bin/env node
// Node 22+: SOTD_ROOMS_URL=ws://127.0.0.1:5123/ws/rooms node tools/e2e/rooms.mjs
import assert from "node:assert/strict";

const url = process.env.SOTD_ROOMS_URL ?? "ws://127.0.0.1:5123/ws/rooms";
const sockets = [];

// Buffer broadcasts even while the test is waiting on another client. Only
// create a promise when the caller is ready to await it, including on errors.
async function connect(name) {
  const ws = new WebSocket(url);
  sockets.push(ws);
  const inbox = [];
  let wake;
  function push(event) {
    inbox.push(event);
    wake?.();
  }
  ws.onopen = () => push({ type: "open" });
  ws.onmessage = ({ data }) => {
    try {
      push(JSON.parse(data));
    } catch (error) {
      push(error);
    }
  };
  ws.onerror = (event) => push(event.error ?? new Error(event.message || "WebSocket error"));
  ws.onclose = ({ code, reason }) => push(new Error(`closed ${code} ${reason}`));

  async function expect(type, matches = () => true) {
    const deadline = Date.now() + 8000;
    let last;
    while (Date.now() < deadline) {
      if (!inbox.length) {
        await new Promise((resolve) => {
          const timer = setTimeout(resolve, deadline - Date.now());
          wake = () => {
            clearTimeout(timer);
            resolve();
          };
        });
        wake = undefined;
        continue;
      }
      last = inbox.shift();
      if (last instanceof Error) throw last;
      if (last.type === "room") {
        assert.equal(last.starting, false, `${name}: unexpected launch`);
        if (type !== "room" || !matches(last)) continue;
      }
      assert.equal(last.type, type, `${name}: unexpected ${JSON.stringify(last)}`);
      if (type === "error") assert.match(last.message, /\S/);
      return last;
    }
    assert.fail(`${name}: timeout waiting for ${type}; last: ${JSON.stringify(last)}`);
  }

  await expect("open");
  return {
    send: (command) => ws.send(JSON.stringify(command)),
    close: () => ws.close(),
    room: (matches) => expect("room", matches),
    async denied(command) {
      this.send(command);
      await expect("error");
    },
    async leave() {
      this.send({ type: "leave" });
      await expect("left");
    },
  };
}

function roster(room, host, you, humans, bots = 0) {
  assert.equal(room.host, host);
  assert.equal(room.you, you);
  assert.equal(room.players.length, humans.length + bots);
  assert.equal(new Set(room.players.map((p) => p.id)).size, room.players.length);
  for (const player of room.players) {
    assert.match(player.id, /\S/);
    assert.match(player.name, /\S/);
    assert.equal(typeof player.bot, "boolean");
  }
  for (const [id, name] of humans) {
    const player = room.players.find((p) => p.id === id);
    assert.equal(player?.name, name);
    assert.equal(player.bot, false);
  }
  assert.equal(room.players.filter((p) => p.bot).length, bots);
}

async function run() {
  const host = await connect("Ada");
  const guest = await connect("Ben");
  const other = await connect("Cy");
  const initial = { mode: "classic", target: 4, auto: false };
  host.send({ type: "create", name: "Ada", ...initial });
  const first = await host.room();
  const { code, you: ada } = first;
  assert.match(code, /\S/);
  roster(first, ada, ada, [[ada, "Ada"]]);
  assert.equal(first.countdown, null);

  other.send({ type: "create", name: "Cy", ...initial, mode: "snipers" });
  const second = await other.room();
  assert.match(second.code, /\S/);
  assert.notEqual(second.code, code);
  assert.equal(second.mode, "snipers");

  await guest.denied({ type: "join", name: "Ben", code: "!" });
  guest.send({ type: "join", name: "Ben", code });
  const joined = await guest.room();
  const ben = joined.you;
  assert.notEqual(ada, ben);
  const pair = [[ada, "Ada"], [ben, "Ben"]];
  assert.equal(joined.code, code);
  roster(joined, ada, ben, pair);
  roster(await host.room((r) => r.players.length === 2), ada, ada, pair);

  await guest.denied({ type: "settings", mode: "snipers", target: 6, auto: true });
  await host.denied({ type: "settings", mode: "classic", target: 33, auto: false });
  await guest.denied({ type: "bots", count: 3 });
  await guest.denied({ type: "start" });
  host.send({ type: "bots", count: 1 });
  const below = await guest.room((r) => r.players.length === 3);
  roster(below, ada, ben, pair, 1);
  for (const [key, value] of Object.entries(initial)) assert.equal(below[key], value);

  host.send({ type: "settings", mode: "blitz", target: 5, auto: true });
  const configured = await guest.room((r) => r.mode === "blitz");
  assert.equal(configured.target, 5);
  assert.equal(configured.auto, true);
  assert.equal(configured.countdown, null);

  // Remove bots immediately on the first active tick, before checking details.
  host.send({ type: "bots", count: 3 });
  const active = await guest.room((r) => r.countdown > 0);
  host.send({ type: "bots", count: 0 });
  assert.ok(Number.isFinite(active.countdown));
  roster(active, ada, ben, pair, 3);
  const cancelled = await guest.room((r) => r.players.length === 2 && r.countdown === null);
  assert.equal(cancelled.auto, true);
  roster(cancelled, ada, ben, pair);

  other.send({ type: "bots", count: 1 });
  const isolated = await other.room((r) => r.players.length === 2);
  assert.equal(isolated.code, second.code);
  assert.equal(isolated.mode, "snipers");
  roster(isolated, second.you, second.you, [[second.you, "Cy"]], 1);
  await other.leave();
  await other.denied({ type: "join", name: "Cy", code: second.code });

  host.close();
  const transferred = await guest.room((r) => r.host === ben);
  assert.equal(transferred.code, code);
  roster(transferred, ben, ben, [[ben, "Ben"]]);
  guest.send({ type: "settings", ...initial });
  await guest.room((r) => r.mode === "classic" && !r.auto);

  other.send({ type: "join", name: "Cy", code });
  const rejoined = await other.room();
  roster(rejoined, ben, rejoined.you, [[ben, "Ben"], [rejoined.you, "Cy"]]);
  await guest.room((r) => r.players.length === 2);
  await other.leave();
  roster(await guest.room((r) => r.players.length === 1), ben, ben, [[ben, "Ben"]]);
  guest.send({ type: "settings", mode: "esports", target: 48, auto: true });
  const esports = await guest.room((r) => r.mode === "esports");
  assert.equal(esports.target, 48);
  assert.equal(esports.auto, true);
  guest.send({ type: "settings", ...initial });
  await guest.room((r) => r.mode === "classic" && r.target === 4 && !r.auto);
  await guest.leave();
  await other.denied({ type: "join", name: "Cy", code });
}

try {
  await run();
  console.log("PASS: room isolation, membership, permissions, countdown and host transfer");
} catch (error) {
  console.error("FAIL: rooms", error);
  process.exitCode = 1;
} finally {
  for (const ws of sockets) ws.close();
  // A peer that never completes the close handshake must not hang CI.
  setTimeout(() => process.exit(process.exitCode ?? 0), 2000).unref();
}
