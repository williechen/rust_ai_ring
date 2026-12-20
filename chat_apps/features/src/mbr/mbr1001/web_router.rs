use super::api_router::{MemberRouteState, list};
use axum::{Router, routing::get};

/// 登錄伺服器呈現的管理頁；入口授權交由請求處理流程。
pub(super) fn routes() -> Router<MemberRouteState> {
    Router::new()
        .route("/admin/members", get(list))
        .route("/admin/member-detail", get(super::api_router::detail))
        .route("/admin/member-roles", get(super::api_router::roles))
}
