#[cfg(not(target_arch = "wasm32"))]
pub mod acl;
#[cfg(not(target_arch = "wasm32"))]
pub mod common;
#[cfg(not(target_arch = "wasm32"))]
pub mod config;
#[cfg(not(target_arch = "wasm32"))]
pub mod evi;
#[cfg(not(target_arch = "wasm32"))]
pub mod rpt;
#[cfg(not(target_arch = "wasm32"))]
pub mod sam;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod sdm;
pub mod sso;
#[cfg(not(target_arch = "wasm32"))]
pub mod usr;

#[cfg(not(target_arch = "wasm32"))]
use axum::Router;
#[cfg(not(target_arch = "wasm32"))]
use axum::extract::DefaultBodyLimit;
#[cfg(not(target_arch = "wasm32"))]
use axum::http::StatusCode;
#[cfg(not(target_arch = "wasm32"))]
use axum::http::header;
#[cfg(not(target_arch = "wasm32"))]
use axum::response::Redirect;
#[cfg(not(target_arch = "wasm32"))]
use axum::response::Response;
#[cfg(not(target_arch = "wasm32"))]
use axum::routing::get;

/// 產品主入口 `/index` 導向的報表首頁；未登入者由該頁轉往登入。
#[cfg(not(target_arch = "wasm32"))]
const HOME: &str = "/rpt/rpt1001/index";

/// 回報服務已可接受請求。
#[cfg(not(target_arch = "wasm32"))]
async fn health() -> StatusCode {
    StatusCode::OK
}

/// 由產品入口組裝包含 Leptos 靜態資產的路由。
#[cfg(not(target_arch = "wasm32"))]
pub fn routes(
    state: crate::config::state::AppState,
    leptos_options: &leptos_config::LeptosOptions,
) -> Router {
    let pkg_path = leptos_axum::site_pkg_dir_service_route_path(leptos_options);
    let pkg_service = leptos_axum::site_pkg_dir_service(leptos_options);
    Router::new()
        .route_service(&pkg_path, pkg_service)
        .route(
            "/assets/source-report.css",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
                    include_str!("../assets/server/css/source_report.css"),
                )
            }),
        )
        .route("/index", get(|| async { Redirect::to(HOME) }))
        .nest("/usr", crate::usr::routes())
        .nest(
            "/sdm",
            crate::sdm::routes(state.pool.clone(), state.permissions.clone()),
        )
        .nest("/acl", crate::acl::routes(state.pool.clone()))
        .nest("/sam", crate::sam::routes())
        .nest("/sso", crate::sso::routes())
        .nest("/rpt", crate::rpt::routes(state.pool.clone()))
        .nest("/evi", crate::evi::routes())
        .route("/healthz", get(health))
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            crate::acl::acl1001::api_router::acl::require,
        ))
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            crate::sso::sso1001::api_router::session::renew_authorized_session,
        ))
        .layer(DefaultBodyLimit::max(4096))
        .layer(axum::middleware::map_response(
            |mut r: Response| async move {
                r.headers_mut()
                    .insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
                r
            },
        ))
        .with_state(state)
}
