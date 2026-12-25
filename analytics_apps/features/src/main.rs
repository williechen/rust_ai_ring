use analytics_features::evi::evi1001::api_router::ingestion::IngestState;
use analytics_features::evi::evi1001::api_router::ingestion::IngestTokens;
use std::sync::Arc;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenv::dotenv().ok();
    telemetry::init("analytics")?;
    let result = application().await;
    if result.is_err() {
        telemetry::startup_failed("analytics");
        return Err(std::io::Error::other("Analytics 啟動失敗").into());
    }
    result
}

async fn application() -> Result<(), Box<dyn std::error::Error>> {
    let leptos_options = leptos_config::get_configuration(None)?.leptos_options;
    let pkg_path = leptos_axum::site_pkg_dir_service_route_path(&leptos_options);
    let pkg_service = leptos_axum::site_pkg_dir_service(&leptos_options);
    // 啟動驗證失敗即停止，不將金鑰值寫入日誌。
    let database_url = std::env::var("ANALYTICS_DATABASE_URL")?;

    let tokens = IngestTokens::new(
        std::env::var("ANALYTICS_CHAT_TOKEN")?,
        std::env::var("ANALYTICS_PET_TOKEN")?,
    )?;

    let pool = sqlx::PgPool::connect(&database_url).await?;
    sqlx::migrate!("./migrations").run(&pool).await?;

    analytics_features::sso::sso1001::api_router::bootstrap::ensure_default(&pool)
        .await
        .map_err(std::io::Error::other)?;

    let app = analytics_features::sso::sso1001::api_router::login::build(IngestState {
        pool,
        tokens: Arc::new(tokens),
    })
    .route_service(&pkg_path, pkg_service);

    let bind_addr = match std::env::var("ANALYTICS_BIND_ADDR") {
        Ok(value) => value,
        Err(std::env::VarError::NotPresent) => "127.0.0.1:3100".to_owned(),
        Err(error) => return Err(Box::new(error)),
    };
    let bind_addr: std::net::SocketAddr = bind_addr.parse()?;
    println!("Stats server running on http://{bind_addr}");

    // 本地教學切片；首次改密碼已接通，完整管理與角色授權另行完成
    let listener = tokio::net::TcpListener::bind(bind_addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}
