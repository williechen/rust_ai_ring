pub mod evi1001;

pub(crate) fn routes() -> axum::Router<crate::config::state::AppState> {
    axum::Router::new().nest("/evi1001", evi1001::routes())
}
