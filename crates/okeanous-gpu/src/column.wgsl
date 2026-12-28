// Four complex transforms per depth, two real fields per transform.
// Each cascade has its own spectrum and work buffer, all share the output.
@group(0) @binding(0) var<storage,read> modes: array<vec4<f32>>;
@group(0) @binding(1) var<storage,read_write> temporary: array<vec2<f32>>;
@group(0) @binding(2) var<storage,read_write> field: array<vec2<f32>>;
@group(0) @binding(3) var<uniform> seconds: f32;
@group(0) @binding(4) var<storage,read> depths: array<f32>;
const OFFSET:u32 = BAND_OFFSET;
const DK:f32 = BAND_DK;

fn signed_bin(i:u32)->f32{
    return select(f32(i),f32(i)-f32(N),i>N/2u);
}

// Prevent cancellation for shallow columns and points near the bed.
fn deficit(x:f32)->f32{
    if(x<0.02){return x*(1.0-x*(0.5-x*(1.0/6.0-x/24.0)));}
    return 1.-exp(-x);
}

fn coefficient(x:u32,z:u32,pair:u32,depth:f32,mirror:bool)->vec2<f32>{
    let m=modes[z*N+x];
    if(m.x==0.){return vec2<f32>(0.);}
    let direction=vec2<f32>(signed_bin(x),signed_bin(z));
    let k=length(direction)*DK;
    let h=depths[arrayLength(&depths)-1u];
    let w=m.w;
    let phase=m.y-m.z*seconds;
    let eta=0.5*m.x*vec2<f32>(cos(phase),sin(phase));
    let quadrature=vec2<f32>(eta.y,-eta.x);
    let a=exp(-k*depth);
    let b=exp(-k*(2.*h-depth));
    let scale=w/deficit(2.*k*h);
    let uv=normalize(direction)*(scale*(a+b));
    let up=scale*a*deficit(2.*k*(h-depth));
    var first:vec2<f32>;
    var second:vec2<f32>;
    switch pair {
        case 0u: {first=eta*uv.x;second=quadrature*up;}
        case 1u: {first=eta*uv.y;second=eta*((a+b)/(1.+exp(-2.*k*h)));}
        case 2u: {first=quadrature*(w*uv.x);second=-eta*(w*up);}
        default: {first=quadrature*(w*uv.y);second=vec2<f32>(0.);}
    }
    let sign=select(1.,-1.,mirror);
    return vec2<f32>(first.x-sign*second.y,sign*first.y+second.x);
}

@compute @workgroup_size(64)
fn rows(@builtin(workgroup_id) group:vec3<u32>,@builtin(local_invocation_index) tid:u32){
    let z=group.x;
    let offset=((group.z*4u+group.y)*N+z)*N;
    for(var x=tid;x<N;x+=64u){
        let d=depths[group.z];
        let main=coefficient(x,z,group.y,d,false);
        let other=coefficient((N-x)%N,(N-z)%N,group.y,d,true);
        line[reverseBits(x)>>(32u-BITS)]=main+other;
    }
    inverse(tid);
    for(var i=tid;i<N;i+=64u){temporary[offset+i]=line[i];}
}

@compute @workgroup_size(64)
fn columns(@builtin(workgroup_id) group:vec3<u32>,@builtin(local_invocation_index) tid:u32){
    let x=group.x;
    let offset=(group.z*4u+group.y)*N*N;
    for(var i=tid;i<N;i+=64u){
        line[reverseBits(i)>>(32u-BITS)]=temporary[offset+x+N*i];
    }
    inverse(tid);
    for(var i=tid;i<N;i+=64u){
        field[(OFFSET+group.z*N*N+x+N*i)*4u+group.y]=line[i];
    }
}
