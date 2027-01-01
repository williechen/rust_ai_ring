pub mod sam1001;

pub(crate) fn routes() -> axum::Router<crate::config::state::AppState> {
    axum::Router::new().nest("/sam1001", sam1001::routes())
}
