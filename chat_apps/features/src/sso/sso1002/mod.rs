//! Chat 管理端本人密碼管理。
#[cfg(feature = "ssr")]
mod api_dto;
#[cfg(feature = "ssr")]
pub(crate) mod api_router;
pub(crate) mod api_service;
pub(crate) mod sql_mapper;
pub(crate) mod sql_service;
#[cfg(feature = "ssr")]
mod web_router;
#[cfg(feature = "ssr")]
mod web_ui;
