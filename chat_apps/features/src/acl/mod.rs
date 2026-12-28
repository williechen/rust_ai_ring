pub(crate) mod acl1001;

#[cfg(feature = "ssr")]
pub(crate) fn routes(
    db: sqlx::SqlitePool,
    policy: crate::common::admin_web::AdminPolicy,
) -> axum::Router {
    axum::Router::new().nest("/acl1001", acl1001::routes(db, policy))
}
