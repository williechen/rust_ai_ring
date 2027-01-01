use std::sync::Arc;

use any_spawner::Executor;
use leptos_config::get_configuration;

/// 組裝 SSO2001 Session 與 MBR2002 首次改密、操作核權，供各會員變更操作共用。
pub fn member_checks() -> crate::common::member_access::MemberChecks {
    use crate::mbr::mbr2002::sql_service::member_profile::{
        SqliteActionCheck, SqlitePasswordCheck,
    };
    crate::common::member_access::MemberChecks {
        sessions: Arc::new(
            crate::sso::sso2001::sql_service::member_session::SqliteTransactionalMemberSession,
        ),
        passwords: Arc::new(SqlitePasswordCheck),
        actions: Arc::new(SqliteActionCheck),
    }
}

/// 注入 MBR2002 本人資料 DAO 與會員核對。
pub fn member_profile_store(
    db: sqlx::SqlitePool,
) -> Arc<dyn crate::mbr::mbr2002::sql_mapper::ProfileStore> {
    Arc::new(
        crate::mbr::mbr2002::sql_service::member_profile::SqliteProfileStore::new(
            db,
            member_checks(),
        ),
    )
}

/// 注入 SSO2001 的會員請求身分實作，供其他功能經共用介面使用。
pub fn member_identity(
    db: sqlx::SqlitePool,
) -> Arc<dyn crate::common::web::member_identity::MemberIdentity> {
    Arc::new(crate::sso::sso2001::api_router::session::SqliteMemberIdentity(db))
}

/// 注入 MBR2002 的首次改密狀態實作，供其他功能經共用介面查核。
pub fn password_status(
    db: sqlx::SqlitePool,
) -> Arc<dyn crate::common::member_access::PasswordStatus> {
    Arc::new(crate::mbr::mbr2002::sql_service::member_profile::SqlitePasswordStatus(db))
}

/// 組裝進房與訊息入口共用的會員身分及首次改密狀態。
pub fn member_access(db: sqlx::SqlitePool) -> crate::common::member_access::MemberAccessState {
    crate::common::member_access::MemberAccessState {
        identity: member_identity(db.clone()),
        password: password_status(db),
    }
}

/// 為 ROM2001 的 SSR 與 JSON 入口注入會員核對、身分與 MBR2002 本人入口頁。
pub fn room_create_http_state(
    db: sqlx::SqlitePool,
) -> crate::rom::rom2001::api_router::create::CreateRoomHttpState {
    let identity = member_identity(db.clone());
    crate::rom::rom2001::api_router::create::CreateRoomHttpState {
        store: crate::rom::rom2001::sql_service::create::CreateRoomState::new(
            db.clone(),
            member_checks(),
        ),
        page: Arc::new(
            crate::mbr::mbr2002::api_router::account::MemberAccountPage {
                pool: db,
                identity: identity.clone(),
            },
        ),
        identity,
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
