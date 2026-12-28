struct Node {flow:vec4<f32>, acceleration:vec4<f32>}
struct Band {offset:u32,n:u32,scale:f32}
struct Result {
    normal_height:vec4<f32>,
    velocity_gauge:vec4<f32>,
    acceleration_wave:vec4<f32>,
    wet:vec4<f32>
}
struct Environment {current:vec2<f32>,level:f32,rho_g:f32}
@group(0) @binding(0) var<storage,read> field:array<Node>;
@group(0) @binding(1) var<storage,read> bands:array<Band>;
@group(0) @binding(2) var<storage,read> depths:array<f32>;
@group(0) @binding(3) var<storage,read> points:array<vec4<f32>>;
@group(0) @binding(4) var<storage,read_write> results:array<Result>;
@group(0) @binding(5) var<uniform> env:Environment;

struct Cell {index:vec4<u32>,f:vec2<f32>}
fn cell(b:Band,p:vec2<f32>)->Cell{
    let q=p*b.scale;
    let i=vec2<u32>(vec2<i32>(floor(q))) & vec2<u32>(b.n-1u);
    let j=(i+1u)%vec2<u32>(b.n);
    return Cell(vec4<u32>(i.x,j.x,i.x,j.x)+vec4<u32>(i.y,i.y,j.y,j.y)*b.n+b.offset,fract(q));
}
fn blend(a:Node,b:Node,t:f32)->Node{
    return Node(mix(a.flow,b.flow,t),mix(a.acceleration,b.acceleration,t));
}
fn layer(c:Cell,offset:u32)->Node{
    let i=c.index+offset;
    return blend(blend(field[i.x],field[i.y],c.f.x),blend(field[i.z],field[i.w],c.f.x),c.f.y);
}

@compute @workgroup_size(64)
fn sample_column(@builtin(global_invocation_id) id:vec3<u32>){
    if(id.x>=arrayLength(&points)){return;}
    let p=points[id.x].xyz;
    var height=0.;
    var slope=vec2<f32>(0.);
    for(var j=0u;j<arrayLength(&bands);j++){
        let b=bands[j];
        let c=cell(b,p.xz);
        let i=c.index;
        let a=field[i.x].flow.w;
        let right=field[i.y].flow.w;
        let below=field[i.z].flow.w;
        let corner=field[i.w].flow.w;
        height+=mix(mix(a,right,c.f.x),mix(below,corner,c.f.x),c.f.y);
        slope+=b.scale*vec2<f32>(mix(right-a,corner-below,c.f.y),mix(below-a,corner-right,c.f.x));
    }
    let top=env.level+height;
    var result:Result;
    result.normal_height=vec4<f32>(normalize(vec3<f32>(-slope.x,1.,-slope.y)),top);
    let h=depths[arrayLength(&depths)-1u];
    let bed=env.level-h;
    if(top<=bed){result.wet.x=-1.;}
    else if(p.y>=bed && p.y<=top){
        let d=h*clamp((top-p.y)/(top-bed),0.,1.);
        var hi=1u;
        while(hi+1u<arrayLength(&depths) && depths[hi]<d){hi++;}
        let t=(d-depths[hi-1u])/(depths[hi]-depths[hi-1u]);
        var flow=vec4<f32>(env.current.x,0.,env.current.y,0.);
        var accel=vec3<f32>(0.);
        for(var j=0u;j<arrayLength(&bands);j++){
            let b=bands[j];
            let c=cell(b,p.xz);
            let l=blend(layer(c,(hi-1u)*b.n*b.n),layer(c,hi*b.n*b.n),t);
            flow+=l.flow;
            accel+=l.acceleration.xyz;
        }
        if(p.y==bed){flow.y=0.;accel.y=0.;}
        if(p.y==top){flow.w=top-env.level;}
        result.velocity_gauge=vec4<f32>(flow.xyz,env.rho_g*(env.level-p.y+flow.w));
        result.acceleration_wave=vec4<f32>(accel,env.rho_g*flow.w);
        result.wet.x=1.;
    }
    results[id.x]=result;
}
