"use strict";
// No fetch, worker, storage, dependencies or server. Read one local slice at a time;
// movement batches are checked for valid JSON and then immediately discarded.
const MiB = 1024 * 1024, PAGE = 50;
function requireValue(ok, message) { if (!ok) throw Error(message); }
const finite = n => Number.isFinite(n) && Math.abs(n) <= 1e8;
const vec = (v, n) => Array.isArray(v) && v.length === n && v.every(finite);
const list = (a, max) => Array.isArray(a) && a.length <= max;
const squad = s => Number.isInteger(s) && s >= 0 && s < 16;
const id = s => typeof s === "string" && /^\d{1,20}$/.test(s);
const text = s => typeof s === "string" && s.length <= 80;
function validFrame(f) {
  const z = f?.zone, b = f?.board;
  return vec(z?.center,2) && Number.isInteger(z.phase) && finite(z.radius) && z.radius >= 0 &&
    vec(z.next_center,2) && finite(z.next_radius) && z.next_radius >= 0 &&
    vec(b?.beacon_pos,3) && finite(b.beacon_progress) && finite(b.match_time) &&
    [b.beacon_claimed_by,b.beacon_progress_squad].every(s => s === null || squad(s)) &&
    list(b.squad_scores,16) && b.squad_scores.every(finite) &&
    [b.squad_alive,b.squad_placements].every(a => a === undefined || (list(a,16) && a.every(Number.isInteger))) &&
    list(f.players,48) && f.players.every(p => id(p.id) && squad(p.squad) && vec(p.pos,3) &&
      text(p.state) && finite(p.hp) && finite(p.shield) && finite(p.score?.elimination_credit) && finite(p.score?.objective_points)) &&
    list(f.cores,16) && f.cores.every(c => Number.isInteger(c.id) && vec(c.pos,3) && text(c.state) &&
      finite(c.channel) && finite(c.channel_total) && (c.carrier === null || id(c.carrier))) &&
    list(f.ports,16) && f.ports.every(p => Number.isInteger(p.id) && vec(p.pos,3));
}

async function parseReplay(file, current = () => true) {
  requireValue(file.size <= 512 * MiB, "File exceeds 512 MiB review limit.");
  const frames = [], events = [], decoder = new TextDecoder();
  let header, end, last = -1, pending = "", retained = 0;
  function row(line, tail = false) {
    requireValue(line.length <= 128*1024, "Replay row exceeds limit.");
    let r;
    try { r = JSON.parse(line); } catch {
      if (tail && header && !end) return; // Crash halfway through buffered row.
      throw Error("Malformed JSONL row.");
    }
    requireValue(!end && Number.isSafeInteger(r?.tick) && r.tick >= Math.max(0,last), "Invalid replay tick or trailing rows.");
    const {kind, tick, data} = r;
    last = tick;
    if (!header) {
      requireValue(kind === "header" && tick === 0 && data?.format === "sotd-review" && data.version === 1 &&
        finite(data.tick_hz) && data.tick_hz >= 1 && data.tick_hz <= 240 && finite(data.map_half) && data.map_half >= 1,
        "Not a supported Crownfall replay (an audit log is not a replay).");
      requireValue(data.landmarks === undefined || (list(data.landmarks,64) &&
        data.landmarks.every(p => text(p?.label) && vec(p.pos,2))), "Invalid map landmarks.");
      header = data;
    } else if (kind === "frame") {
      retained += line.length;
      requireValue(frames.length < 6000 && retained <= 64 * MiB, "Frame history exceeds review limit.");
      requireValue(validFrame(data), "Invalid authoritative frame.");
      frames.push({tick,data});
    } else if (kind === "event" || kind === "flag" || kind === "action") {
      requireValue(events.length < 100000, "Event history exceeds review limit.");
      const label = data?.type ?? data?.action;
      requireValue(text(label), "Invalid event.");
      events.push({tick, kind, label, detail: JSON.stringify(data).slice(0,480)});
    } else if (kind === "end") {
      requireValue(frames.at(-1)?.tick === tick && (data?.winner === null || squad(data?.winner)), "Invalid closing frame or result.");
      end = data;
    } else requireValue(kind === "moves" && list(data,48), "Unknown replay row.");
  }
  for (let at = 0; at < file.size; at += 256*1024) {
    requireValue(current(), "Superseded file.");
    const bytes = await file.slice(at, at+256*1024).arrayBuffer();
    const lines = (pending + decoder.decode(bytes,{stream:true})).split("\n");
    pending = lines.pop();
    requireValue(pending.length <= 128*1024, "Replay row exceeds limit.");
    for (const line of lines) row(line);
  }
  pending += decoder.decode();
  if (pending.trim()) row(pending,true);
  requireValue(frames.length > 0, "No playable frame (empty or truncated replay).");
  return {header,frames,events,end};
}
function frameAt(frames, tick) {
  let lo = 0, hi = frames.length;
  while (lo+1 < hi) {
    const m = (lo+hi) >>> 1;
    if (frames[m].tick <= tick) lo = m; else hi = m;
  }
  return frames[lo];
}
if (typeof module !== "undefined") module.exports = {parseReplay,frameAt};
if (typeof document !== "undefined") setup();
function setup() {
  const $ = id => document.getElementById(id);
  const ctx = $("map").getContext("2d"), size = ctx.canvas.width;
  let replay, selected = [], page = 0, playing = false, request, cursor = 0, lastTime, generation = 0, painted;
  const sq = n => n == null ? "—" : `S${n+1}`;
  const stop = () => { playing = false; cancelAnimationFrame(request); $("play").textContent = "Play"; };
  const maxTick = () => replay.frames.at(-1).tick;
  function seek(tick) {
    cursor = Math.min(maxTick(), Math.max(0,tick));
    const t = Math.floor(cursor), fr = frameAt(replay.frames,t);
    $("timeline").value = t;
    $("clock").textContent = `${(t/replay.header.tick_hz).toFixed(1)}s · tick ${t} · frame ${fr.tick}`;
    if (painted === fr) return;
    painted = fr;
    const f = fr.data, b = f.board, half = replay.header.map_half, scale = size/(2*half);
    const pix = n => size/2+n*scale;
    ctx.fillStyle="#192832"; ctx.fillRect(0,0,size,size);
    ctx.font="13px system-ui";ctx.fillStyle="#95aab8";
    for (const p of replay.header.landmarks ?? []) {
      ctx.fillText(p.label,pix(p.pos[0])+3,pix(p.pos[1])+16);
    }
    function ring(pos,r,color,dash) {
      ctx.strokeStyle=color;ctx.lineWidth=2;ctx.setLineDash(dash);ctx.beginPath();
      // Bound dashed path complexity even for absurd coordinates in a supplied file.
      if (r*scale <= size*8) ctx.arc(pix(pos[0]),pix(pos[1]),r*scale,0,2*Math.PI);
      ctx.stroke();ctx.setLineDash([]);
    }
    function mark(pos,label,color) {
      const x=pix(pos[0]), y=pix(pos[2]); ctx.fillStyle=color; ctx.fillRect(x-3,y-3,7,7);
      ctx.font="bold 14px system-ui";ctx.fillText(label,x+5,y-4);
    }
    ring(f.zone.center,f.zone.radius,"#8ddfdc",[]); ring(f.zone.next_center,f.zone.next_radius,"#97a8b8",[6,6]);
    for (const p of f.ports) mark(p.pos,`P${p.id}`,"#b8bed2");
    for (const c of f.cores) {
      const carrier = f.players.find(p => p.id === c.carrier);
      mark(carrier?.pos ?? c.pos,`R${c.id}`,"#ffe785");
    }
    mark(b.beacon_pos,"B",b.beacon_active ? "#ffe785" : "#a7a3a1");
    for (const p of f.players) if (!["Dead","Spectating"].includes(p.state)) {
      mark(p.pos,sq(p.squad),`hsl(${p.squad*137.5 % 360} 85% 70%)`);
    }
    $("roster").textContent = f.players.map(p =>
      `${sq(p.squad)} · ${p.id} · ${p.state} · HP ${p.hp.toFixed(0)} / shield ${p.shield.toFixed(0)} · ${(p.score.elimination_credit+p.score.objective_points).toFixed(1)} pts`).join("\n");
    $("objectives").textContent = [`Zone ${f.zone.phase} · r ${f.zone.radius.toFixed(0)} · match clock ${b.match_time.toFixed(1)}s`,
      `Relays ${b.relays_unlocked?"open":"locked"}`, ...f.cores.map(c =>
        `R${c.id}: ${c.state}${c.carrier ? ` · carrier ${c.carrier}` : ""}${c.channel_total ? ` · channel ${c.channel.toFixed(1)}/${c.channel_total}s` : ""}`),
      `Beacon: ${b.beacon_claimed_by != null ? `claimed by ${sq(b.beacon_claimed_by)}` : b.beacon_active ? `active · ${sq(b.beacon_progress_squad)} · ${b.beacon_progress.toFixed(1)}s` : "inactive"}`,
      "", ...b.squad_scores.flatMap((v,i) => v || b.squad_placements?.[i] || f.players.some(p=>p.squad===i)
        ? [`${sq(i)} · ${v.toFixed(1)} pts${b.squad_alive ? ` · ${b.squad_alive[i]} alive` : ""}${b.squad_placements?.[i] ? ` · #${b.squad_placements[i]}` : ""}`] : [])].join("\n");
  }
  function animate(now) {
    if (!playing) return;
    seek(cursor + (now-lastTime)*replay.header.tick_hz*Number($("speed").value)/1000);
    lastTime=now;
    if (cursor >= maxTick()) stop(); else request=requestAnimationFrame(animate);
  }
  $("play").onclick = () => {
    if (playing) return stop();
    if (cursor >= maxTick()) seek(0);
    playing=true;lastTime=performance.now();$("play").textContent="Pause";request=requestAnimationFrame(animate);
  };
  $("timeline").oninput = () => {stop();seek(Number($("timeline").value));};
  function showPage() {
    const list = $("events"); list.replaceChildren();
    for (const e of selected.slice(page*PAGE,(page+1)*PAGE)) {
      const li=document.createElement("li"), btn=document.createElement("button");
      btn.textContent=`${(e.tick/replay.header.tick_hz).toFixed(1)}s · ${e.kind === "flag" ? "OFFICIAL REVIEW · " : ""}${e.detail}`;
      btn.onclick=()=>{stop();seek(e.tick);}; li.append(btn);list.append(li);
    }
    list.scrollTop=0;$("prev").disabled=page===0;$("next").disabled=(page+1)*PAGE>=selected.length;
    $("page").textContent=`${selected.length} entries · ${page+1}/${Math.max(1,Math.ceil(selected.length/PAGE))}`;
  }
  $("filter").onchange=()=>{
    const f=$("filter").value;
    selected=(replay?.events??[]).filter(e=>f==="all" || (f==="flag" ? e.kind==="flag" : e.label===f));
    page=0;showPage();
  };
  $("prev").onclick=()=>{page--;showPage();};$("next").onclick=()=>{page++;showPage();};
  $("file").onchange=async()=>{
    const gen=++generation, file=$("file").files[0];
    stop(); replay=null;painted=null;$("controls").disabled=true;
    ctx.clearRect(0,0,size,size);
    for(const id of ["objectives","roster","clock","meta"]) $(id).textContent="";
    $("filter").onchange();
    if(!file) { $("status").textContent="Choose a replay."; return; }
    $("status").textContent="Reading local frames…";
    try {
      const result=await parseReplay(file,()=>gen===generation);
      if(gen!==generation)return;
      replay=result;$("status").textContent=(result.end ? `Complete · winner ${sq(result.end.winner)}` :
        "Warning: truncated or interrupted recording. Showing available frames only; no final result.")+
        ` · ${result.frames.length} frames`;
      const h=result.header;
      $("meta").textContent=`Round ${h.match_number ?? "—"} · arena ${h.arena ?? "—"} · map seed ${h.map_seed ?? "—"} · protocol ${h.protocol ?? "—"} · zone speed ${h.zone_speed ?? 1}×`;
      $("timeline").max=maxTick();$("controls").disabled=false;$("filter").onchange();seek(0);
    } catch(e) { if(gen===generation)$("status").textContent=e.message; }
  };
  showPage();
}
