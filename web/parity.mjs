// Independent desktop WebGPU check of the exact WGSL function used by Bevy.
// No compute capability is required by Ocean XR.
import {chromium} from "playwright";
import {readFile} from "node:fs/promises";
import assert from "node:assert/strict";
const bytes=await readFile("target/parity.bin");
const floats=new Float32Array(bytes.buffer,bytes.byteOffset,bytes.length/4);
const source=await readFile("crates/okeanous-bevy/src/water.wesl","utf8");
const code=source.slice(source.indexOf("struct Parameters"),source.indexOf("@vertex"))
  .replace("constants::MATERIAL_BIND_GROUP","0")+ `
@group(0) @binding(1) var<storage,read_write> result: array<vec4<f32>>;
@compute @workgroup_size(64)
fn compare(@builtin(global_invocation_id) gid: vec3<u32>){
  let i=gid.x;
  let d=displace(vec3<f32>(f32(i%16u)-8.,0.,f32(i/16u)-8.));
  result[2u*i]=vec4<f32>(d.position,0.);
  result[2u*i+1u]=vec4<f32>(normalize(d.normal),0.);
}`;
const browser=await chromium.launch({executablePath:process.env.CHROMIUM||"/usr/bin/chromium",headless:!process.env.HEADED,
 args:["--enable-unsafe-webgpu","--enable-features=Vulkan"]});
try{
  const page=await browser.newPage();
  await page.route("http://localhost/",route=>route.fulfill({contentType:"text/html",body:"GPU parity"}));
  await page.goto("http://localhost/");
  const output=await page.evaluate(async ([code,values])=>{
    const adapter=await navigator.gpu.requestAdapter();
    if(!adapter)throw Error("No WebGPU adapter");
    const device=await adapter.requestDevice();
    const pipeline=await device.createComputePipelineAsync({layout:"auto",compute:{module:device.createShaderModule({code}),entryPoint:"compare"}});
    const input=device.createBuffer({size:400,usage:GPUBufferUsage.UNIFORM|GPUBufferUsage.COPY_DST});
    device.queue.writeBuffer(input,0,new Float32Array(values));
    const size=8192;
    const result=device.createBuffer({size,usage:GPUBufferUsage.STORAGE|GPUBufferUsage.COPY_SRC});
    const read=device.createBuffer({size,usage:GPUBufferUsage.MAP_READ|GPUBufferUsage.COPY_DST});
    const group=device.createBindGroup({layout:pipeline.getBindGroupLayout(0),
      entries:[input,result].map((buffer,binding)=>({binding,resource:{buffer}}))});
    const cmd=device.createCommandEncoder();
    const pass=cmd.beginComputePass();
    pass.setPipeline(pipeline);pass.setBindGroup(0,group);pass.dispatchWorkgroups(4);pass.end();
    cmd.copyBufferToBuffer(result,0,read,0,size);
    device.queue.submit([cmd.finish()]);
    await read.mapAsync(GPUMapMode.READ);
    return {vendor:adapter.info.vendor,architecture:adapter.info.architecture,data:Array.from(new Float32Array(read.getMappedRange()))};
  },[code,Array.from(floats.slice(0,100))]);
  const differences=output.data.filter((_,i)=>i%4!==3).map((x,i)=>Math.abs(x-floats[100+i]));
  const max=Math.max(...differences);
  console.log(output.vendor,output.architecture,"max component error",max);
  assert(max<1e-5);
}finally{await browser.close()}
