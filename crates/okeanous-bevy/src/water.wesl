import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    mesh_functions::get_world_from_local,
    mesh_view_bindings::view,
    view_transformations::position_world_to_clip,
};

struct Parameters {
    info: vec4<f32>,
    waves: array<vec4<f32>,12>,
    shape: array<vec4<f32>,12>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> ocean: Parameters;

struct Outputs {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) compression: f32,
}

struct Displacement { position: vec3<f32>, normal: vec3<f32> }
fn displace(position: vec3<f32>) -> Displacement {
    var p = position;
    p.y += ocean.info.y;
    var dx = vec3<f32>(1.,0.,0.);
    var dz = vec3<f32>(0.,0.,1.);
    for (var i=0; i<i32(ocean.info.x); i++) {
        let m = ocean.waves[i];
        let a = ocean.shape[i].x;
        let r = ocean.shape[i].y;
        let theta = m.z*dot(m.xy,position.xz)+m.w;
        let s = sin(theta);
        let c = cos(theta);
        let dir = vec3<f32>(m.x,0.,m.y);
        p += dir*(r*c)+vec3<f32>(0.,a*s,0.);
        let dp = m.z*(dir*(-r*s)+vec3<f32>(0.,a*c,0.));
        dx += m.x*dp;
        dz += m.y*dp;
    }
    return Displacement(p,cross(dz,dx));
}

@vertex
fn vertex(input: Vertex) -> Outputs {
    let v = decompress_vertex(input,input.instance_index);
    let displacement = displace(v.position);
    let p = displacement.position;
    let world = (get_world_from_local(input.instance_index)*vec4<f32>(p,1.)).xyz;
    let n = select(displacement.normal,v.normal,ocean.info.x==0.);
    return Outputs(position_world_to_clip(world), world, normalize(n), 1.-n.y);
}

const sun = vec3<f32>(0.365,0.29,-0.8844);
const horizon = vec3<f32>(0.68,0.83,0.89);
fn sky(ray: vec3<f32>) -> vec3<f32> {
    let tint = mix(horizon,vec3<f32>(0.045,0.23,0.54),pow(clamp(ray.y*1.35,0.,1.),0.58));
    let light = clamp(dot(ray,sun),0.,1.);
    return tint + vec3<f32>(1.,0.74,0.4)*(0.38*pow(light,15.)+0.8*pow(light,480.)+3.*smoothstep(0.99987,0.99996,light));
}

// Analytic optical path to a level seabed. No scene texture or screen-space ray.
const extinction = vec3<f32>(0.38,0.114,0.072);
const scatter = vec3<f32>(0.009,0.155,0.206);
fn seabed(start:vec3<f32>,ray:vec3<f32>)->vec3<f32>{
    let d = clamp((start.y-ocean.shape[0].w)/max(0.001,-ray.y),0.,100.);
    let depth = max(0., ocean.shape[0].z-ocean.shape[0].w);
    let q = start.xz + d*ray.xz;
    let t = ocean.info.w;
    let ripple = sin(3.3*q.x+sin(q.y*2.+t))+cos(4.1*q.y+sin(q.x*2.3-t));
    let glint = pow(1.-min(abs(ripple),1.),6.);
    let sand = vec3<f32>(0.87,0.70,0.42)*(0.85+0.08*ripple+0.75*glint);
    return mix(scatter,sand*exp(-extinction*depth),exp(-extinction*d));
}

@fragment
fn fragment(v: Outputs) -> @location(0) vec4<f32> {
    let delta = view.world_position.xyz-v.world;
    let eye = normalize(delta);
    let immersion = ocean.shape[0].z-view.world_position.y;
    if (ocean.info.x<0.) {
        if (immersion>0.) {
            return vec4<f32>(seabed(view.world_position.xyz,-eye)*exp(-extinction*immersion*0.45),1.);
        }
        return vec4<f32>(sky(-eye),1.);
    }
    // Short cosmetic capillary ripples attenuate with distance. Diagnostic
    // views use the geometric normals without this shading perturbation.
    var n = normalize(v.normal);
    if (ocean.info.z==1.) {return vec4<f32>(0.5+0.5*n,1.);}
    if (ocean.info.z==2.) {return vec4<f32>(mix(vec3<f32>(0.01,0.03,0.22),vec3<f32>(0.12,1.,0.73),0.5+v.world.y-ocean.info.y),1.);}
    if (ocean.info.w >= 0.) {
        let q = v.world.xz;
        let t = ocean.info.w;
        let x = dot(q,vec2<f32>(7.2,18.3))-13.*t;
        let z = dot(q,vec2<f32>(-9.7,9.2))-10.*t;
        let detail = vec2<f32>(sin(x+1.3*sin(z)),cos(z+1.2*sin(x))) + 0.5*vec2<f32>(sin(2.3*z+x),cos(z-1.6*x));
        let weight = (1.-smoothstep(4.,25.,length(delta)))*0.033;
        n = normalize(n+weight*vec3<f32>(detail.x,0.,detail.y));
    }
    if (immersion>0.) {
        let through = refract(-eye,-n,1.333);
        let reflected = seabed(v.world,reflect(-eye,-n));
        let f = 0.0204+0.9796*pow(1.-max(0.,dot(-n,eye)),5.);
        let window = select(reflected,mix(sky(through),reflected,f),dot(through,through)>0.5);
        return vec4<f32>(mix(scatter,window,exp(-extinction*length(delta)))*exp(-extinction*immersion*0.45),1.);
    }
    let r = reflect(-eye,n);
    let fresnel = 0.0204+0.9796*pow(1.-clamp(dot(n,eye),0.,1.),5.);
    var body = mix(vec3<f32>(0.002,0.045,0.087),vec3<f32>(0.014,0.32,0.31),clamp(0.2+0.65*(v.world.y-ocean.info.y)+0.35*dot(n,sun),0.,1.));
    if (ocean.info.y-ocean.shape[0].w<30.){
        body = mix(seabed(v.world,refract(-eye,n,0.7502)),body,smoothstep(10.,30.,ocean.info.y-ocean.shape[0].w));
    }
    let glitter = pow(clamp(dot(r,sun),0.,1.),260.);
    var water = mix(body,sky(r),fresnel)+vec3<f32>(1.,0.75,0.46)*glitter*1.55;
    water = mix(water,vec3<f32>(0.8,0.94,1.),smoothstep(0.32,0.52,v.compression));
    return vec4<f32>(mix(water,sky(-eye),smoothstep(45.,275.,length(delta))),1.);
}
