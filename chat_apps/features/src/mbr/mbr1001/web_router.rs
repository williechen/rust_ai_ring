use super::api_router::{MemberRouteState, list};
use axum::{Router, routing::get};

/// 登錄伺服器呈現的管理頁；入口授權交由請求處理流程。
pub(super) fn routes() -> Router<MemberRouteState> {
    Router::new()
        .route("/index", get(list))
        .route("/detail", get(super::api_router::detail))
        .route("/roles", get(super::api_router::roles))
}
