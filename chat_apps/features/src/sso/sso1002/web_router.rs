use super::api_router::{PasswordRouteState, form};
use axum::{Router, routing::get};

/// 登錄伺服器呈現的管理頁；入口授權交由請求處理流程。
pub(super) fn routes() -> Router<PasswordRouteState> {
    Router::new().route("/admin/password", get(form))
}
