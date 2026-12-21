const $ = s=>document.querySelector(s);
const form=$("#config");
const query=new URLSearchParams(location.search);
function fields(id,rows){
  for(const [key,name,value,min,max,step] of rows){
    const label=document.createElement("label");
    label.textContent=name;
    const input=document.createElement("input");
    Object.assign(input,{name:key,value,min,max,step,type:"number",required:true});
    label.append(input);$(id).append(label);
  }
}
fields("#env",[
  ["amplitude","Amplitude ×",1,0,1.25,.01],["waves","Modes",8,1,8,1],
  ["depth","Depth m",80,5,1000,.5],["current","East m/s",0,-5,5,.1],
  ["angle","Direction °",0,-360,360,1],["speed","Speed ×",1,0,8,.125],
]);
fields("#spectral",[
  ["hs","Hs m",1,.05,3,.05],["period","Peak s",5,3,8,.1],
  ["wind","Wind m/s",8,5,10,.1],["swell","Swell °",26,-360,360,1],
  ["seed","Seed",42,0,1e9,1],["cascades","Cascades",2,1,2,1],
  ["fft","FFT size",64,32,512,32],["hz","FFT Hz",30,1,120,1],
  ["chop","Chop",0,0,1,.05],
]);
for(const field of form.elements){
  if(field.name && query.has(field.name))field.value=query.get(field.name);
  field.onchange=null;
}
if(query.has("wind"))form.elements.forcing.value="wind";
function forcing(){
  const wind=form.elements.forcing.value==="wind";
  form.elements.wind.disabled=!wind;
  form.elements.hs.disabled=wind;
  form.elements.period.disabled=wind;
}
form.elements.forcing.onchange=forcing;forcing();
for(const button of document.querySelectorAll("button[data-action]")){
  button.onclick=()=>window.xrOptions.action=button.dataset.action;
}
function download(name,body,type){
  const a=document.createElement("a");
  a.href=URL.createObjectURL(new Blob([body],{type}));
  a.download=name;a.click();setTimeout(()=>URL.revokeObjectURL(a.href),1000);
}
$("#configFile").onclick=()=>{
  const replay=new URL(location.href);
  replay.searchParams.set("time",last?.[0]??0);
  replay.searchParams.set("paused","1");
  download("ocean-replay.json",JSON.stringify({url:replay.href,options:Object.fromEntries(replay.searchParams)},null,2),"application/json");
};
const plots=document.querySelectorAll(".plots canvas");
function draw(canvas,lines,left,right,limit=0,x=null){
  const c=canvas.getContext("2d"),w=canvas.width,h=canvas.height;
  const vals=lines.flat().filter(Number.isFinite);
  const hi=limit||Math.max(.01,...vals)*1.06;
  const lo=limit?-limit:Math.min(0,...vals);
  c.clearRect(0,0,w,h);
  c.fillStyle="#9ebbc6";c.font="13px monospace";
  for(let i=0;i<=4;i++){
    const y=10+i*(h-40)/4;
    c.fillText((hi-(hi-lo)*i/4).toFixed(2),0,y+4);
    c.fillStyle="#26424e";c.fillRect(57,y,w-65,1);c.fillStyle="#9ebbc6";
  }
  c.fillText(left,57,h-5);c.fillText(right,w-64,h-5);
  lines.forEach((values,index)=>{
    c.strokeStyle=["#66e4c7","#ffc47b"][index];c.lineWidth=2;c.beginPath();
    values.forEach((v,i)=>c.lineTo(57+(w-65)*(x?(x[i]-x[0])/(x.at(-1)-x[0]):i/(values.length-1)),10+(hi-v)*(h-40)/(hi-lo)));
    c.stroke();
  });
}
let last;
setInterval(()=>{
  const d=window.oceanTrace;
  if(!d||d===last)return;
  last=d;$("#csv").disabled=false;
  $("time").textContent=d[0].toFixed(3)+" s";
  $("#energy").textContent="Linear energy "+d[1].toFixed(0)+" J/m²";
  const column=j=>Array.from({length:129},(_,i)=>d[82+10*i+j]);
  const lines=[column(1),column(2)];
  draw(plots[0],lines,"−32 m","+32 m",Math.max(1,Math.ceil(Math.max(...lines.flat().map(Math.abs)))));
  draw(plots[1],[Array.from(d.slice(2,82))],"0 Hz","0.8 Hz");
  draw(plots[2],[column(9).map(x=>x/1000)],"−32 m","+32 m");
},50);
$("#csv").onclick=()=>{
  const lines=["time_s,x_m,gerstner_m,fft_m,nx,ny,nz,airy_east_m_s,airy_up_m_s,airy_south_m_s,airy_gauge_pa"];
  for(let i=82;i<last.length;i+=10)lines.push([last[0],...last.slice(i,i+10)].join(","));
  download("transect.csv",lines.join("\n"),"text/csv");
};

async function references(){
  const {tank,fine,buoy}=await (await fetch("./pkg/references.json")).json();
  const el=$("#reference");
  const canvas=$("#referenceChart");
  const legend=(a,b)=>$("#series").innerHTML="<b>━ "+a+"</b> &nbsp; ━ "+b;
  const note=t=>$("#footnote").textContent=t;
  function update(){
    if(el.value==="buoy"){
      legend("Measured","JONSWAP fit · m²/Hz");
      const error=buoy.reduce((v,r)=>v+r.width_hz*Math.abs(r.measured_m2_hz-r.jonswap_m2_hz),0);
      const m0=buoy.reduce((v,r)=>v+r.width_hz*r.measured_m2_hz,0);
      draw(canvas,[buoy.map(r=>r.measured_m2_hz),buoy.map(r=>r.jonswap_m2_hz)],"0.0325 Hz","0.485 Hz",0,buoy.map(r=>r.frequency_hz));
      note("NOAA NDBC · 21 Dec 2026 04:50 UTC · Hm0 "+(4*Math.sqrt(m0)).toFixed(2)+" m · Normalized absolute error "+(error/m0).toFixed(3));
    }else{
      const swe=el.value==="swe";
      if(swe)legend("Finite volume","Long-wave theory · mm");
      else legend("interFoam 80 × 30","160 × 60 · mm");
      const a=tank.map(r=>1000*((swe?r.finite_volume_m:r.vof_m)-r.airy_m));
      const b=swe?tank.map(r=>1000*(r.long_wave_m-r.airy_m)):fine.map(r=>1000*(r.vof_mode_m-r.linear_mode_m));
      const rms=v=>Math.sqrt(v.reduce((s,y)=>s+y*y,0)/v.length).toFixed(3);
      draw(canvas,[a,b],"0 s","5.237 s",swe?7:.6);
      note("First mode · 8 m tank · 1 m depth · RMS errors "+rms(a)+" and "+rms(b)+" mm");
    }
  }
  el.onchange=update;
  update();
}
references().catch(e=>$("#footnote").textContent=String(e));
