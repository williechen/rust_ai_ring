#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenv::dotenv().ok();
    telemetry::init("pet")?;
    let result = application().await;
    if result.is_err() {
        telemetry::startup_failed("pet");
        return Err(std::io::Error::other("Pet 啟動失敗").into());
    }
    result
}

async fn application() -> Result<(), Box<dyn std::error::Error>> {
    // 啟動驗證失敗即停止，不將金鑰值寫入日誌。
    let database_url = std::env::var("PET_DATABASE_URL")?;

    let db = sqlx::SqlitePool::connect(&database_url).await?;
    sqlx::migrate!("./migrations").run(&db).await?;

    pet_features::config::native::application(db);

    Ok(())
}
