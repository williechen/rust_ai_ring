pub(crate) mod api_router;
mod api_service;
mod sql_mapper;
pub(crate) mod sql_service;
mod web_router;
mod web_ui;
const PERMISSION_PAGE: &str = "/admin/permissions";

mod api_dto;
#[cfg(test)]
mod tests;
