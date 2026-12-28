use std::sync::Arc;

use any_spawner::Executor;
use leptos_config::get_configuration;

/// 注入 MBR2002 本人資料 DAO 與 SSO2001 交易內 Session 查核。
pub fn member_profile_store(
    db: sqlx::SqlitePool,
) -> Arc<dyn crate::mbr::mbr2002::sql_mapper::ProfileStore> {
    Arc::new(
        crate::mbr::mbr2002::sql_service::member_profile::SqliteProfileStore::new(
            db,
            Arc::new(
                crate::sso::sso2001::sql_service::member_session::SqliteTransactionalMemberSession,
            ),
        ),
    )
}

/// 將會員 Session、首次改密及 Action 查核實作注入 ROM2001 建房用例。
pub fn room_create_state(
    db: sqlx::SqlitePool,
) -> crate::rom::rom2001::sql_service::create::CreateRoomState {
    crate::rom::rom2001::sql_service::create::CreateRoomState::new(
        db,
        Arc::new(
            crate::sso::sso2001::sql_service::member_session::SqliteTransactionalMemberSession,
        ),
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

    let database_url = std::env::var("CHAT_DATABASE_URL")?;
    let db = sqlx::SqlitePool::connect(&database_url).await?;

    crate::common::database::migrate(&db).await?;

    let app = crate::routes(db, leptos_options).await?;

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
