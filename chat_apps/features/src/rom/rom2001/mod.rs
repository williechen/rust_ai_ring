pub mod api_dto;
pub mod api_router;
pub mod api_service;
#[cfg(not(target_arch = "wasm32"))]
pub mod sql_mapper;
pub mod sql_service;
pub mod web_ui;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn routes(
    db: sqlx::SqlitePool,
    create_state: api_router::create::CreateRoomHttpState,
    access: crate::common::member_access::MemberAccessState,
) -> axum::Router {
    use axum::routing::post;
    let create_state = crate::config::composition::room_create_http_state(db.clone());
    let owned = api_router::owned_rooms::routes(db, access.identity, access.password);
    axum::Router::new()
        .route(
            "/rat/create-room/api",
            post(api_router::create::create_room_api).with_state(create_state.clone()),
        )
        .merge(api_router::create::routes(create_state))
        .merge(owned)
}
