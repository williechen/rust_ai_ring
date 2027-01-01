pub mod usr1001;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn routes() -> axum::Router<crate::config::state::AppState> {
    axum::Router::new().nest("/usr1001", usr1001::routes())
}
