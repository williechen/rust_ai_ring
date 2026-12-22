pub mod api_router;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod api_service;
#[cfg(not(target_arch = "wasm32"))]
mod sql_mapper;
pub mod sql_service;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod web_router;
#[cfg(not(target_arch = "wasm32"))]
mod web_ui;

#[cfg(not(target_arch = "wasm32"))]
mod api_dto;
