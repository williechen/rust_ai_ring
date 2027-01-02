pub mod http;

use analytics_features::config::state::AppState;
use analytics_features::evi::evi1001::api_router::ingestion::IngestTokens;
use std::sync::Arc;

// 各整合測試分別編譯本模組，部分測試只使用 HTTP 輔助函式。
#[allow(dead_code)]
pub fn app(pool: sqlx::PgPool, chat: &str, pet: &str) -> axum::Router {
    analytics_features::routes(
        AppState::new(
            pool,
            Arc::new(IngestTokens {
                chat: chat.into(),
                pet: pet.into(),
            }),
        ),
        &leptos_config::LeptosOptions::builder()
            .output_name("rust_ai_analytics")
            .build(),
    )
}

/// 以正式啟動流程建立管理員，再把密碼換成測試值；仍保留首次改密狀態。
#[allow(dead_code)]
pub async fn admin(pool: &sqlx::PgPool, password: &str) -> String {
    use argon2::PasswordHasher;
    let id = analytics_features::sso::sso1001::api_service::bootstrap::ensure_default(pool)
        .await
        .unwrap();
    let hash = argon2::Argon2::default()
        .hash_password(password.as_bytes())
        .unwrap()
        .to_string();
    sqlx::query("UPDATE uac_user SET user_pd=$1 WHERE id=$2")
        .bind(hash)
        .bind(&id)
        .execute(pool)
        .await
        .unwrap();
    id
}
