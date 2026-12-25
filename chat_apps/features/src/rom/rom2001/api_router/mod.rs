#[cfg(not(target_arch = "wasm32"))]
pub mod authorization;
#[cfg(not(target_arch = "wasm32"))]
pub mod path;

#[cfg(feature = "ssr")]
pub(crate) mod owned_rooms;
