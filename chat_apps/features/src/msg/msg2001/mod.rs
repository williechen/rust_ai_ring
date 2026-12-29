pub mod api_router;
pub mod api_service;
pub mod sql_service;
pub mod web_service;
pub mod web_ui;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn routes(db: sqlx::SqlitePool, state: crate::config::state::AppState) -> axum::Router {
    use axum::routing::{any, get};
    let guarded_room = axum::Router::new()
        .route("/page/{room_id}", get(crate::common::web::ssr::app_handler))
        .route_layer(axum::middleware::from_fn_with_state(
            crate::config::state::RoomAdmissionState {
                db: db.clone(),
                rooms: state.room_repository.clone(),
                access: crate::config::state::MemberAccessState::new(db.clone()),
            },
            api_router::authorization::require_room_member,
        ));
    let guarded_ws = axum::Router::new()
        .route(
            "/create-message/{room_id}",
            any(api_router::socket::ws_handler),
        )
        .layer(axum::Extension(db.clone()))
        .layer(axum::Extension(
            crate::config::state::MemberAccessState::new(db.clone()),
        ))
        .route_layer(axum::middleware::from_fn_with_state(
            crate::config::state::MemberAccessState::new(db.clone()),
            api_router::authorization::require_member,
        ));
    let member_access = crate::config::state::MemberAccessState::new(db.clone());
    axum::Router::new()
        .route("/read-room/{id}", get(api_router::room_http::get_room))
        .route(
            "/list-message/{id}",
            get(api_router::room_http::room_history)
                .layer::<_, std::convert::Infallible>(axum::Extension(db.clone()))
                .layer::<_, std::convert::Infallible>(axum::Extension(member_access.clone())),
        )
        .route(
            "/list-member/{id}",
            get(api_router::room_http::room_members)
                .layer::<_, std::convert::Infallible>(axum::Extension(db))
                .layer::<_, std::convert::Infallible>(axum::Extension(member_access)),
        )
        .merge(guarded_room)
        .merge(guarded_ws)
        .with_state(state)
}
