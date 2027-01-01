#![recursion_limit = "512"]
#[cfg(feature = "ssr")]
pub(crate) mod acl;
pub mod common;
pub mod config;
pub mod mbr;
pub mod msg;
pub mod rdi;
pub mod rom;
pub mod sso;

#[cfg(not(target_arch = "wasm32"))]
use axum::Router;
#[cfg(not(target_arch = "wasm32"))]
use axum::routing::get;
#[cfg(not(target_arch = "wasm32"))]
use leptos_axum::{site_pkg_dir_service, site_pkg_dir_service_route_path};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::Arc;

/// 產品入口僅組裝模組前綴與技術端點。
#[cfg(not(target_arch = "wasm32"))]
pub async fn routes(
    db: sqlx::SqlitePool,
    leptos_options: leptos_config::LeptosOptions,
) -> Result<Router, Box<dyn std::error::Error>> {
    use crate::config::composition;
    let pkg_path = site_pkg_dir_service_route_path(&leptos_options);
    let pkg_service = site_pkg_dir_service(&leptos_options);
    #[cfg(feature = "ssr")]
    let admin_policy = {
        let policy = crate::common::admin_web::AdminPolicy::load()?;
        let bootstrap = crate::sso::sso1001::sql_service::SqliteAdminAuth(db.clone());
        if crate::sso::sso1001::api_service::initialize(&bootstrap).await?
            == crate::sso::sso1001::sql_mapper::BootstrapOutcome::Incompatible
        {
            return Err("既有管理庫缺少唯一管理員；不自動重設".into());
        }
        policy
    };
    let room_repository =
        Arc::new(crate::rom::rom2001::sql_service::rooms::SqliteRoomRepository::new(db.clone()));
    let message_repository = Arc::new(
        crate::msg::msg2001::sql_service::messages::SqliteMessageRepository::new(db.clone()),
    );
    let state =
        crate::config::state::AppState::new(leptos_options, room_repository, message_repository);
    let access = composition::member_access(db.clone());
    let app = Router::new()
        .route_service(&pkg_path, pkg_service)
        .route(
            "/health",
            get(crate::rdi::rdi2001::api_router::directory::health),
        )
        .with_state(state.clone())
        .nest("/rdi", crate::rdi::routes(state.clone()))
        .nest(
            "/msg",
            crate::msg::routes(db.clone(), state.clone(), access.clone()),
        )
        .nest(
            "/rom",
            crate::rom::routes(
                db.clone(),
                composition::room_create_http_state(db.clone()),
                access.clone(),
            ),
        )
        .nest(
            "/sso",
            crate::sso::routes(
                db.clone(),
                state,
                access.identity.clone(),
                composition::member_checks(),
                #[cfg(feature = "ssr")]
                admin_policy.clone(),
            ),
        )
        .nest(
            "/mbr",
            crate::mbr::routes(
                db.clone(),
                access.identity,
                composition::member_profile_store(db.clone()),
                #[cfg(feature = "ssr")]
                admin_policy.clone(),
            ),
        );
    #[cfg(feature = "ssr")]
    let app = app.nest("/acl", crate::acl::routes(db, admin_policy));
    Ok(app.fallback(crate::rdi::rdi2001::api_router::missing::missing_page))
}
