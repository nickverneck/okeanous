import { chromium } from "playwright";
import assert from "node:assert/strict";
import { readFile, mkdir } from "node:fs/promises";

const browser = await chromium.launch({
  headless: !process.env.HEADED,
  executablePath: process.env.CHROMIUM || "/usr/bin/chromium",
  args: process.env.HEADED ? [] : ["--use-angle=swiftshader","--enable-unsafe-swiftshader"]
});
try {
  const page = await browser.newPage({viewport:{width:1440,height:1050}});
  const errors=[];
  page.on("pageerror", e=>{errors.push(e);console.error(e)});
  page.on("console", m=>{if(m.type()==="error")errors.push(m.text())});
  await page.goto(new URL("lab.html?paused=1&time=2&cells=80",process.env.XR_URL||"http://localhost:8042/").href);
  await page.waitForFunction(()=>window.oceanTrace?.[0]===2);
  assert.ok(await page.evaluate(()=>oceanTrace.length===1372&&oceanTrace.every(Number.isFinite)));
  await page.click('[data-action="step"]');
  await page.waitForFunction(()=>document.querySelector("time").textContent==="2.014 s");
  async function download(selector){
    const event=page.waitForEvent("download");
    await page.click(selector);
    return readFile(await (await event).path(),"utf8");
  }
  const csv=await download("#csv");
  assert.equal(csv.split("\n").length,130);
  const replay=JSON.parse(await download("#configFile"));
  await page.goto(replay.url);
  await page.waitForFunction(()=>window.oceanTrace?.[0]>2);
  assert.equal(await download("#csv"),csv);
  await page.selectOption("[name=solver]","fft");
  await page.selectOption("[name=shape]","tma");
  await page.click(".primary");
  await page.waitForFunction(()=>window.oceanTrace?.[0]>0 && window.xrOptions.solver==="fft");
  await page.click('[data-action="reset"]');
  await page.waitForFunction(()=>oceanTrace[0]===0);
  await page.click('[data-action="play"]');
  await page.waitForFunction(()=>oceanTrace[0]>1);
  await mkdir("web/artifacts",{recursive:true});
  await page.waitForFunction(()=>document.querySelector("#footnote").textContent.includes("0.247"));
  await page.selectOption("#reference","buoy");
  assert.match(await page.textContent("#footnote"),/0.647/);
  await page.screenshot({path:"web/artifacts/lab.png",fullPage:true});
  assert.deepEqual(errors,[]);
  console.log("Lab trace, controls, CSV, exact replay, TMA and reset passed");
} finally {await browser.close()}
