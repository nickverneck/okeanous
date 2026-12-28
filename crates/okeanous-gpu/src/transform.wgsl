@group(0) @binding(0) var<storage,read> modes: array<vec4<f32>>;
@group(0) @binding(1) var<storage,read_write> temporary: array<vec2<f32>>;
@group(0) @binding(2) var<storage,read_write> height: array<f32>;
@group(0) @binding(3) var<uniform> seconds: f32;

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
