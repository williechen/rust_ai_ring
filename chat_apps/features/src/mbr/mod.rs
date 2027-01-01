#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod mbr1001;
#[cfg(not(target_arch = "wasm32"))]
pub mod mbr2001;
pub mod mbr2002;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn routes(
    db: sqlx::SqlitePool,
    identity: std::sync::Arc<dyn crate::common::web::member_identity::MemberIdentity>,
    profiles: std::sync::Arc<dyn mbr2002::sql_mapper::ProfileStore>,
    #[cfg(feature = "ssr")] policy: crate::common::admin_web::AdminPolicy,
) -> axum::Router {
    let app = axum::Router::new()
        .nest("/mbr2001", mbr2001::routes(db.clone(), identity.clone()))
        .nest("/mbr2002", mbr2002::routes(db.clone(), identity, profiles));
    #[cfg(feature = "ssr")]
    let app = app.nest(
        "/mbr1001",
        mbr1001::api_router::routes(db, policy)
            .layer(axum::extract::DefaultBodyLimit::max(8192))
            .layer(axum::middleware::from_fn(
                crate::common::admin_web::private_response,
            )),
    );
    app
}
