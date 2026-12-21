import {startXR} from "./pkg/xr/runtime.js";
const $=s=>document.querySelector(s);
const params=new URLSearchParams(location.search);
if(document.body.id==="lab"){
  params.set("lab","1");
  if(!params.has("angle"))params.set("angle","0");
  if(!params.has("swell"))params.set("swell","26");
}
window.xrOptions=Object.fromEntries(params);
const report={options:xrOptions,embedded:params.has("iwer")};
for(const [key,value] of [["preset","1"],["cells","144"]]){
  const menu=$("#"+key);
  const grid={minimal:"80",vr:"144",balanced:"208",desktop:"256",high:"384",research:"512"};
  const selected=params.get(key)??(key==="cells"?grid[params.get("quality")]:null)??value;
  if(key==="cells" && !Array.from(menu.options).some(o=>o.value===selected))menu.add(new Option(selected,selected));
  menu.value=selected;
  menu.onchange=()=>{params.set(key,menu.value);location.search=params};
}
const status=text=>$("#status").textContent=text;
const fail=error=>{console.error(error);status(String(error))};
$("#save").onclick=()=>{
  const a=document.createElement("a");
  a.href=URL.createObjectURL(new Blob([JSON.stringify(report,null,2)],{type:"application/json"}));
  a.download="ocean-xr.json";a.click();setTimeout(()=>URL.revokeObjectURL(a.href),2000);
};
const samples=[];
let last,count=0,bucket=[],elapsed=0;
function summarize(frames){
  const sorted=[...frames].sort((a,b)=>a-b);
  const [median,p95,p99]=[.5,.95,.99].map(q=>+sorted[Math.ceil(sorted.length*q)-1].toFixed(3));
  return {median,p95,p99,max:sorted.at(-1),samples:frames.length,
    over72HzBudget:frames.filter(ms=>ms>1000/72).length};
}
function record(ms){
  samples[count++%720]=ms;
  if(report.running){
    elapsed+=ms;
    bucket.push(ms);
    if(elapsed>=60000){
      report.xrMinutes.push({...summarize(bucket),durationMs:elapsed,endFrame:count});
      if(report.xrMinutes.length>120)report.xrMinutes.shift();
      elapsed=0;bucket=[];
    }
  }
  if(count%30)return;
  const stats=summarize(samples);
  const {median,p95}=stats;
  report[report.running?"xrIntervalsMs":"desktopIntervalsMs"]={count,...stats};
  $("output").value=`${report.running?"XR":"Desktop"} · ${median} ms median · ${p95} ms p95`;
}
async function boot(){
  if(report.embedded)await import("./emulate.js");
  const wasm=await import("./pkg/ocean-lab.js");
  await startXR({enter:$("#enter"),leave:$("#exit"),report,status,onError:fail,
    scale:params.get("scale"),space:params.get("space")||"local-floor",debug:params.has("debug"),
    init:async()=>{
      await wasm.default();
      const tick=window.xrTick;
      return (frame,space,layer,t)=>{
        if(last?.xr===!!frame && t>last.t)record(t-last.t);
        else {samples.length=0;count=0;if(frame){
          report.xrIntervalsMs=null;report.xrMinutes=[];elapsed=0;bucket=[];
        }}
        last={xr:!!frame,t};
        tick(frame,space,layer,t);
      };
    }});
  setInterval(()=>{if($("details").open)$("pre").textContent=JSON.stringify(report,null,2)},500);
}
boot().catch(fail);
