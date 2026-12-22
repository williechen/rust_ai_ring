#[cfg(not(target_arch = "wasm32"))]
pub mod menu_scope;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod scan_jobs;
