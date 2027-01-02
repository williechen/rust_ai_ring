//! SAM2001 桌面控制台：視窗、選單範圍與功能區導覽。
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod api_router;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod api_service;
pub(crate) mod web_ui;
