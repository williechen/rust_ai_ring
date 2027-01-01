pub mod msg2001;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn routes(
    db: sqlx::SqlitePool,
    state: crate::config::state::AppState,
    access: crate::common::member_access::MemberAccessState,
) -> axum::Router {
    axum::Router::new().nest("/msg2001", msg2001::routes(db, state, access))
}
