#[cfg(not(target_arch = "wasm32"))]
pub mod ingestion;
#[cfg(not(target_arch = "wasm32"))]
pub mod store;
