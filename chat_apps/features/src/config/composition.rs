use std::sync::Arc;

use any_spawner::Executor;
use axum::Router;
use axum::routing::any;
use axum::routing::get;
use leptos_axum::site_pkg_dir_service;
use leptos_axum::site_pkg_dir_service_route_path;
use leptos_config::get_configuration;

/// 將會員 Session、首次改密及 Action 查核實作注入 ROM2001 建房用例。
pub fn room_create_state(
    db: sqlx::SqlitePool,
) -> crate::rom::rom2001::sql_service::create::CreateRoomState {
    crate::rom::rom2001::sql_service::create::CreateRoomState::new(
        db,
        Arc::new(crate::sso::sso2001::sql_service::member_session::SqliteCreateRoomSession),
        Arc::new(crate::mbr::mbr2002::sql_service::member_profile::SqliteCreateRoomPassword),
        Arc::new(crate::mbr::mbr2002::sql_service::member_profile::SqliteCreateRoomAction),
    )
}

/// 為 ROM2001 的 SSR 與 JSON 入口注入 SSO2001 請求憑證介面。
pub fn room_create_http_state(
    db: sqlx::SqlitePool,
) -> crate::rom::rom2001::api_router::create::CreateRoomHttpState {
    crate::rom::rom2001::api_router::create::CreateRoomHttpState {
        store: room_create_state(db),
        request: Arc::new(crate::sso::sso2001::api_router::session::RoomCreateRequestAccess),
    }
}

pub async fn application() -> Result<(), Box<dyn std::error::Error>> {
    let _ = Executor::init_tokio();

    let conf = get_configuration(None)?;
    let leptos_options = conf.leptos_options;

    let pkg_path = site_pkg_dir_service_route_path(&leptos_options);
    let pkg_service = site_pkg_dir_service(&leptos_options);

    let database_url = std::env::var("CHAT_DATABASE_URL")?;
    let db = sqlx::SqlitePool::connect(&database_url).await?;

    crate::common::database::migrate(&db).await?;

    #[cfg(feature = "ssr")]
    let admin_routes = {
        let admin_policy = crate::common::admin_web::AdminPolicy::load()?;
        let bootstrap = crate::sso::sso1001::sql_service::SqliteAdminAuth(db.clone());
        if crate::sso::sso1001::api_service::initialize(&bootstrap).await?
            == crate::sso::sso1001::sql_mapper::BootstrapOutcome::Incompatible
        {
            return Err("既有管理庫缺少唯一管理員；不自動重設".into());
        }
        crate::sso::sso1001::api_router::routes(db.clone(), admin_policy.clone())
            .merge(crate::sso::sso1002::api_router::routes(
                db.clone(),
                admin_policy.clone(),
            ))
            .merge(crate::mbr::mbr1001::api_router::routes(
                db.clone(),
                admin_policy.clone(),
            ))
            .merge(crate::sam::sam1001::api_router::routes(
                db.clone(),
                admin_policy.clone(),
            ))
            .merge(crate::acl::acl1001::api_router::routes(
                crate::acl::acl1001::sql_service::SqlitePermissionCatalog(db.clone()),
                admin_policy.clone(),
            ))
            .layer(axum::extract::DefaultBodyLimit::max(8192))
            .layer(axum::middleware::from_fn(
                crate::common::admin_web::private_response,
            ))
    };

    let room_repository =
        Arc::new(crate::rom::rom2001::sql_service::rooms::SqliteRoomRepository::new(db.clone()));
    let message_repository = Arc::new(
        crate::msg::msg2001::sql_service::messages::SqliteMessageRepository::new(db.clone()),
    );

    let signup_routes = crate::sso::sso2002::api_router::signup::routes(db.clone());
    let signin_routes = crate::sso::sso2001::api_router::signin::routes(db.clone());
    let create_room_state = room_create_http_state(db.clone());
    let create_room_routes =
        crate::rom::rom2001::api_router::create::routes(create_room_state.clone());
    let owned_room_routes = crate::rom::rom2001::api_router::owned_rooms::routes(
        db.clone(),
        Arc::new(crate::sso::sso2001::api_router::session::SqliteMemberIdentity(db.clone())),
        Arc::new(
            crate::mbr::mbr2002::sql_service::member_profile::SqlitePasswordStatus(db.clone()),
        ),
    );
    let logout_routes = crate::sso::sso2001::api_router::logout::routes(db.clone());

    let state =
        crate::config::state::AppState::new(leptos_options, room_repository, message_repository);

    let guarded_room = Router::new()
        .route("/room/{room_id}", get(crate::common::web::ssr::app_handler))
        .route_layer(axum::middleware::from_fn_with_state(
            crate::config::state::RoomAdmissionState {
                db: db.clone(),
                rooms: state.room_repository.clone(),
                access: crate::config::state::MemberAccessState::new(db.clone()),
            },
            crate::msg::msg2001::api_router::authorization::require_member,
        ));

    let guarded_ws = Router::new()
        .route(
            "/ws/{room_id}",
            any(crate::msg::msg2001::api_router::socket::ws_handler),
        )
        // 此 pool 僅給已存在的 WS handler 重驗 Session；不改其他路由的 State。
        .layer(axum::Extension(db.clone()))
        .layer(axum::Extension(
            crate::config::state::MemberAccessState::new(db.clone()),
        ))
        .route_layer(axum::middleware::from_fn_with_state(
            crate::config::state::MemberAccessState::new(db.clone()),
            crate::msg::msg2001::api_router::authorization::require_room_member,
        ));

    // 建立房間需要有效會員；公開列表保持可讀。
    // 公開 GET 列表不需會員；POST 建房仍經過會員工作階段驗證。
    let room_methods = get(crate::rdi::rdi2001::api_router::directory::list_rooms).merge(
        axum::routing::post(crate::rom::rom2001::api_router::create::create_room_api)
            .with_state(create_room_state),
    );

    let app = Router::new()
        .route_service(&pkg_path, pkg_service)
        .route(
            "/health",
            get(crate::rdi::rdi2001::api_router::directory::health),
        )
        .route("/api/rooms", room_methods)
        .route(
            "/api/room-categories",
            get(crate::rdi::rdi2001::api_router::directory::room_categories),
        )
        .route(
            "/api/rooms/{id}",
            get(crate::msg::msg2001::api_router::room_http::get_room),
        )
        .route(
            "/api/rooms/{id}/messages",
            get(crate::msg::msg2001::api_router::room_http::room_history)
                .layer::<_, std::convert::Infallible>(axum::Extension(db.clone()))
                .layer::<_, std::convert::Infallible>(axum::Extension(
                    crate::config::state::MemberAccessState::new(db.clone()),
                )),
        )
        .route(
            "/api/rooms/{id}/members",
            get(crate::msg::msg2001::api_router::room_http::room_members)
                .layer::<_, std::convert::Infallible>(axum::Extension(db.clone()))
                .layer::<_, std::convert::Infallible>(axum::Extension(
                    crate::config::state::MemberAccessState::new(db.clone()),
                )),
        )
        .route("/signin", get(crate::common::web::ssr::app_handler))
        .route("/", get(crate::common::web::ssr::app_handler))
        .merge(guarded_room)
        .merge(guarded_ws)
        .with_state(state)
        .merge(signup_routes)
        .merge(signin_routes)
        .merge(create_room_routes)
        .merge(owned_room_routes)
        .merge(logout_routes);

    #[cfg(feature = "ssr")]
    let app = app.merge(admin_routes);
    let app = app.fallback(crate::rdi::rdi2001::api_router::missing::missing_page);

    let bind_addr = match std::env::var("CHAT_BIND_ADDR") {
        Ok(value) => value,
        Err(std::env::VarError::NotPresent) => "127.0.0.1:3000".to_owned(),
        Err(error) => return Err(Box::new(error)),
    };
    let bind_addr: std::net::SocketAddr = bind_addr.parse()?;
    let listener = tokio::net::TcpListener::bind(bind_addr).await?;

    println!("Server running on http://{bind_addr}");

    axum::serve(listener, app).await?;

    Ok(())
}
