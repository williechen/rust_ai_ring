//! A16：獨立人員入口的來源清單與登錄，不建立配對或發憑證。
mod api_dto;
pub(crate) mod api_router;
mod api_service;
mod sql_dto;
mod sql_mapper;
mod sql_service;
mod web_dto;
mod web_router;
mod web_service;
mod web_ui;

pub(crate) const PAGE_PATH: &str = "/sdm/sdm1001/index";
