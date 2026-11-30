use crate::config::state::AppState;
use axum::body::Body;
use axum::extract::State;
use axum::http::Request;
use axum::response::IntoResponse;
use leptos_axum::render_app_to_stream;

pub async fn app_handler(
    State(state): State<AppState>,
    request: Request<Body>,
) -> impl IntoResponse {
    let options = state.leptos_options.clone();

    let handler = render_app_to_stream(move || crate::config::web_shell::shell(options.clone()));

    handler(request).await.into_response()
}
