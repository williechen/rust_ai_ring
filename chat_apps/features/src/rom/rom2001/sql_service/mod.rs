#[cfg(not(target_arch = "wasm32"))]
pub mod rooms;

#[cfg(not(target_arch = "wasm32"))]
pub mod row;

#[cfg(not(target_arch = "wasm32"))]
pub mod create;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod ownership;
