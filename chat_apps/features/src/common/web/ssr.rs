use crate::config::state::AppState;
use axum::body::Body;
use axum::extract::OriginalUri;
use axum::extract::State;
use axum::http::Request;
use axum::response::IntoResponse;
use leptos_axum::render_app_to_stream;

pub async fn app_handler(
    State(state): State<AppState>,
    OriginalUri(original_uri): OriginalUri,
    mut request: Request<Body>,
) -> impl IntoResponse {
    // `nest` 會移除模組前綴；還原完整網址，伺服器與瀏覽器才會配到同一頁。
    *request.uri_mut() = original_uri;

    let options = state.leptos_options.clone();

    let handler = render_app_to_stream(move || crate::config::web_shell::shell(options.clone()));

    handler(request).await.into_response()
}
