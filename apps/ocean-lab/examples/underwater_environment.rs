#[cfg(not(target_arch = "wasm32"))]
fn main() {
    ocean_lab::dive();
}
#[cfg(target_arch = "wasm32")]
fn main() {
    ocean_lab::run(false, 0);
}
