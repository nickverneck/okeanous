// One workgroup per line. Both passes use bit-reversed loads and an in-place
// radix-2 butterfly. Positive phase and no normalization match RustFFT inverse.
const N: u32 = GRID_SIZE;
const BITS: u32 = GRID_BITS;
@group(0) @binding(0) var<storage,read> modes: array<vec4<f32>>;
@group(0) @binding(1) var<storage,read_write> temporary: array<vec2<f32>>;
@group(0) @binding(2) var<storage,read_write> height: array<f32>;
@group(0) @binding(3) var<uniform> seconds: f32;
var<workgroup> line: array<vec2<f32>, N>;

fn inverse(thread:u32) {
    for(var half=1u;half<N;half*=2u){
        workgroupBarrier();
        for(var i=thread;i<N/2u;i+=64u){
            let j=i%half;
            let index=2u*(i-j)+j;
            let angle=3.14159265359*f32(j)/f32(half);
            let v=line[index+half];
            let twiddle=cos(angle)*v+sin(angle)*vec2<f32>(-v.y,v.x);
            let a=line[index];
            line[index]=a+twiddle;
            line[index+half]=a-twiddle;
        }
    }
    workgroupBarrier();
}

@compute @workgroup_size(64)
fn rows(@builtin(workgroup_id) group:vec3<u32>,@builtin(local_invocation_index) tid:u32){
    let offset=group.x*N;
    for(var i=tid;i<N;i+=64u){
        let m=modes[offset+i];
        let theta=m.y-seconds*m.z;
        line[reverseBits(i)>>(32u-BITS)]=m.x*vec2<f32>(cos(theta),sin(theta));
    }
    inverse(tid);
    for(var i=tid;i<N;i+=64u){temporary[offset+i]=line[i];}
}

@compute @workgroup_size(64)
fn columns(@builtin(workgroup_id) group:vec3<u32>,@builtin(local_invocation_index) tid:u32){
    for(var i=tid;i<N;i+=64u){
        line[reverseBits(i)>>(32u-BITS)]=temporary[group.x+N*i];
    }
    inverse(tid);
    for(var i=tid;i<N;i+=64u){height[group.x+N*i]=line[i].x;}
}
