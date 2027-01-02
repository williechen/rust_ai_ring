#[cfg(not(target_arch = "wasm32"))]
pub mod attempt;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod bootstrap;
#[cfg(not(target_arch = "wasm32"))]
pub mod session;
#[cfg(not(target_arch = "wasm32"))]
pub mod settings;
