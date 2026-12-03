pub mod api_dto;
pub mod api_router;
pub mod api_service;
pub mod sql_service;
pub mod web_service;
pub mod web_ui;

#[cfg(not(target_arch = "wasm32"))]
mod sql_mapper;
