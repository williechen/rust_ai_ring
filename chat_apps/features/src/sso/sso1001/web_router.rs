use super::api_router::{AdminRouteState, form};
use axum::{Router, routing::get};

/// 登錄伺服器呈現的管理頁；入口授權交由請求處理流程。
pub(super) fn routes() -> Router<AdminRouteState> {
    Router::new().route("/admin/login", get(form))
}
