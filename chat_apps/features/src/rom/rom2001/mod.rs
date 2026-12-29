pub mod api_dto;
pub mod api_router;
pub mod api_service;
#[cfg(not(target_arch = "wasm32"))]
pub mod sql_mapper;
pub mod sql_service;
#[cfg(not(target_arch = "wasm32"))]
pub mod web_service;
pub mod web_ui;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn routes(db: sqlx::SqlitePool, state: crate::config::state::AppState) -> axum::Router {
    use axum::routing::{get, post};
    let create_state = crate::config::composition::room_create_http_state(db.clone());
    let owned = api_router::owned_rooms::routes(
        db.clone(),
        std::sync::Arc::new(
            crate::sso::sso2001::api_router::session::SqliteMemberIdentity(db.clone()),
        ),
        std::sync::Arc::new(
            crate::mbr::mbr2002::sql_service::member_profile::SqlitePasswordStatus(db.clone()),
        ),
    );
    axum::Router::new()
        .route("/create-room", get(crate::common::web::ssr::app_handler))
        .with_state(state)
        .route(
            "/create-room/api",
            post(api_router::create::create_room_api).with_state(create_state.clone()),
        )
        .merge(api_router::create::routes(create_state))
        .merge(owned)
}
