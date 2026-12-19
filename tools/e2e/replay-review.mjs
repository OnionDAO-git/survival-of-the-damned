// Run directly with the project's existing Playwright installation. No game server.
import assert from "node:assert/strict";
import {chromium} from "playwright";
import review from "../review/review.js";

const row=(tick,kind,data)=>JSON.stringify({tick,kind,data});
const p=(id,squad,x)=>({id,squad,pos:[x,0,0],state:"Alive",shield:25,hp:100,
  score:{objective_points:0,elimination_credit:1,damage_dealt:50}});
const frame=(tick,x)=>row(tick,"frame",{players:[p("7",0,x),p("18446744073709551615",1,50)],
  zone:{phase:1,center:[0,0],radius:250,next_center:[2,3],next_radius:150},
  board:{beacon_pos:[4,0,6],match_time:tick/30,beacon_progress:0,beacon_active:false,beacon_claimed_by:null,
    beacon_progress_squad:null,relays_unlocked:true,squad_scores:[1,4]},
  cores:[{id:0,state:"Carried",carrier:"7",pos:[20,0,0],channel:0,channel_total:0}],ports:[{id:1,pos:[-30,0,-30]}]});
const head=row(0,"header",{format:"sotd-review",version:1,tick_hz:30,map_half:300,match_seed:"18446744073709551615"});
const rows=[head,frame(0,0),row(1,"moves",[["7",{seq:4,sprint:true}]]),
  ...Array.from({length:54},(_,i)=>row(i+1,"event",{type:"fire",id:"7",ordinal:i})),
  row(55,"event",{type:"objective",kind:"RelayExtracted",squad:0}),
  row(60,"flag",{type:"mutual_kills",squads:[0,1],directional_counts:[2,1]}),
  row(61,"event",{type:"<img src=x onerror=alert(1)>"}),frame(90,25),row(90,"end",{winner:1})];
const source=rows.join("\n")+"\n";
const parsed=await review.parseReplay(new Blob([source]));
assert.equal(parsed.events.length,57);
assert.equal(review.frameAt(parsed.frames,89).data.players[0].pos[0],0);
assert.equal(review.frameAt(parsed.frames,90).data.players[0].pos[0],25);
assert.equal((await review.parseReplay(new Blob([rows.slice(0,-1).join("\n")+'\n{"kind":']))).end,undefined);
await assert.rejects(review.parseReplay(new Blob([head,"\n","x".repeat(131073)])),/limit/);
await assert.rejects(review.parseReplay({size:513*1024*1024}),/limit/);
await assert.rejects(review.parseReplay(new Blob([head,"\n",frame(9,0),"\n",frame(8,0)])),/tick/);

// Full 800-second round at the recorder's 2 Hz cadence and 48-player cap.
// Cross many chunk boundaries and exercise random seeks without retaining inputs.
{
  const crowded=JSON.parse(frame(0,0)).data;
  crowded.players=Array.from({length:48},(_,i)=>p(String(i+1),i%16,i*3));
  const body=JSON.stringify(crowded), parts=[head+"\n"];
  for(let i=0;i<=1600;i++) parts.push(`{"tick":${i*15},"kind":"frame","data":${body}}\n`);
  parts.push(row(24000,"end",{winner:1}));
  const blob=new Blob(parts), t=performance.now(), model=await review.parseReplay(blob);
  for(let i=0;i<24000;i+=7) assert.equal(review.frameAt(model.frames,i).tick,i-i%15);
  console.log(`48 × 1,601 frame workload: ${(blob.size/1048576).toFixed(1)} MiB, parse + 3,429 seeks in ${Math.round(performance.now()-t)} ms`);
}

const browser=await chromium.launch();
try {
  const page=await browser.newPage();
  const errors=[], remote=[];
  page.on("pageerror",e=>errors.push(e.message));
  page.on("request",r=>{if (/^https?:/.test(r.url())) remote.push(r.url());});
  await page.goto(new URL("../review/index.html",import.meta.url).href);
  const load=text=>page.locator("#file").setInputFiles({name:"synthetic.jsonl",mimeType:"application/jsonl",buffer:Buffer.from(text)});
  await load(source);
  await page.waitForFunction(()=>document.querySelector("#status").textContent.includes("Complete"));
  assert.match(await page.locator("#objectives").textContent(),/Carried · carrier 7/);
  assert.match(await page.locator("#roster").textContent(),/18446744073709551615/);
  assert.equal(await page.locator("#events li").count(),50);
  await page.locator("#next").click();
  assert.match(await page.locator("#events").textContent(),/<img src=x/);
  assert.equal(await page.locator("#events img").count(),0);
  await page.locator("#filter").selectOption("flag");
  await page.locator("#events button").click();
  assert.match(await page.locator("#clock").textContent(),/tick 60 · frame 0/);
  await page.locator("#speed").selectOption("2");
  await page.locator("#play").click();
  await page.waitForFunction(()=>Number(document.querySelector("#timeline").value)>60);
  await page.getByRole("button",{name:"Pause"}).click();
  await page.locator("#timeline").fill("90");
  assert.match(await page.locator("#clock").textContent(),/tick 90 · frame 90/);
  await load(rows.slice(0,-1).join("\n"));
  await page.waitForFunction(()=>document.querySelector("#status").textContent.includes("truncated"));
  assert.deepEqual(errors,[]);assert.deepEqual(remote,[]);
  console.log("PASS offline review: frames, file/row limits, truncation, seek, playback, bounded event list, flags, text safety, no HTTP.");
} finally { await browser.close(); }
