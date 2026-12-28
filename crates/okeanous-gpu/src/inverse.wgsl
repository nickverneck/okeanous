// One workgroup per line. Both passes use bit-reversed loads and an in-place
// radix-2 butterfly. Positive phase and no normalization match RustFFT inverse.
const N: u32 = GRID_SIZE;
const BITS: u32 = GRID_BITS;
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
