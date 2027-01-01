#[cfg(not(target_arch = "wasm32"))]
pub mod navigation;
#[cfg(not(target_arch = "wasm32"))]
pub mod permissions;
pub(crate) mod roles;
