#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod sso1001;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod sso1002;
pub mod sso2001;
pub mod sso2002;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn routes(
    db: sqlx::SqlitePool,
    state: crate::config::state::AppState,
    identity: std::sync::Arc<dyn crate::common::web::member_identity::MemberIdentity>,
    checks: crate::common::member_access::MemberChecks,
    #[cfg(feature = "ssr")] policy: crate::common::admin_web::AdminPolicy,
) -> axum::Router {
    let app = axum::Router::new()
        .nest("/sso2001", sso2001::routes(db.clone(), state))
        .nest("/sso2002", sso2002::routes(db.clone(), identity, checks));
    #[cfg(feature = "ssr")]
    let app = app.merge(
        axum::Router::new()
            .nest(
                "/sso1001",
                sso1001::api_router::routes(db.clone(), policy.clone()),
            )
            .nest("/sso1002", sso1002::api_router::routes(db, policy))
            .layer(axum::extract::DefaultBodyLimit::max(8192))
            .layer(axum::middleware::from_fn(
                crate::common::admin_web::private_response,
            )),
    );
    app
}
