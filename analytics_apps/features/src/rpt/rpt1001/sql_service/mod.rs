#[cfg(not(target_arch = "wasm32"))]
pub mod daily;
#[cfg(not(target_arch = "wasm32"))]
pub mod event_summary;
#[cfg(not(target_arch = "wasm32"))]
pub mod search;
#[cfg(not(target_arch = "wasm32"))]
pub mod summary;
