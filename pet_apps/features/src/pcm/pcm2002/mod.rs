pub mod api_dto;
pub mod api_router;
pub mod api_service;
#[cfg(not(target_arch = "wasm32"))]
mod sql_dto;
#[cfg(not(target_arch = "wasm32"))]
mod sql_mapper;
pub mod sql_service;
pub mod web_dto;
pub mod web_service;
#[cfg(target_arch = "wasm32")]
mod web_ui;
