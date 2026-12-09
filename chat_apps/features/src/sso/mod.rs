#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod sso1001;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod sso1002;
pub mod sso2001;
pub mod sso2002;
