#[cfg(not(target_arch = "wasm32"))]
pub mod deletion;
#[cfg(not(target_arch = "wasm32"))]
pub mod names;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod selection;
