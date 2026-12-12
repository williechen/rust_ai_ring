#[cfg(feature = "ssr")]
pub(crate) mod api_router;
mod api_service;
mod sql_mapper;
#[cfg(feature = "ssr")]
mod sql_service;
#[cfg(feature = "ssr")]
mod web_router;
#[cfg(feature = "ssr")]
mod web_ui;
