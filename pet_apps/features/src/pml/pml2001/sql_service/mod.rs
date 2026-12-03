#[cfg(not(target_arch = "wasm32"))]
pub mod activity;
#[cfg(not(target_arch = "wasm32"))]
pub mod cage_query;
#[cfg(not(target_arch = "wasm32"))]
pub mod implementation;
#[cfg(not(target_arch = "wasm32"))]
pub mod storage;

#[cfg(not(target_arch = "wasm32"))]
pub mod idle;

#[cfg(not(target_arch = "wasm32"))]
mod life_window;
