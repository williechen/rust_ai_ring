#[cfg(not(target_arch = "wasm32"))]
pub mod browser;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod commands;
#[cfg(not(target_arch = "wasm32"))]
pub mod organizer;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod scan;
