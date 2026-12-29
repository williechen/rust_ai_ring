pub mod rdi2001;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn routes(state: crate::config::state::AppState) -> axum::Router {
    axum::Router::new().nest("/rdi2001", rdi2001::routes(state))
}
