pub mod rom2001;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn routes(
    db: sqlx::SqlitePool,
    create: rom2001::api_router::create::CreateRoomHttpState,
    access: crate::common::member_access::MemberAccessState,
) -> axum::Router {
    axum::Router::new().nest("/rom2001", rom2001::routes(db, create, access))
}
