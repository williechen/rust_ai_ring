//! 管理端會員清單，不承接前台會員本人資料。
#[cfg(feature = "ssr")]
mod api_dto;
#[cfg(feature = "ssr")]
pub(crate) mod api_router;
pub(crate) mod api_service;
pub(crate) mod sql_dto;
pub(crate) mod sql_mapper;
pub(crate) mod sql_service;
#[cfg(feature = "ssr")]
mod web_router;
#[cfg(feature = "ssr")]
mod web_ui;
