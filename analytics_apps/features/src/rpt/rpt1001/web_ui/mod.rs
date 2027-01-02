pub mod arithmetic;
#[cfg(not(target_arch = "wasm32"))]
pub mod dashboard;
#[cfg(not(target_arch = "wasm32"))]
pub mod implementation;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod text_query;
//1874
