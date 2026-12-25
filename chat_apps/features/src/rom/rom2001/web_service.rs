use axum::http::StatusCode;
use axum::response::Html;
use sqlx::SqlitePool;

/// 讀取分類顯示值並組成既有帳號建房頁；錯誤草稿由呼叫者傳入。
pub async fn account_html(
    pool: &SqlitePool,
    logout_csrf: String,
    create_csrf: String,
    message: String,
    name: String,
    room_id: Option<String>,
    selected_category: String,
) -> Result<Html<String>, StatusCode> {
    let categories = crate::rdi::rdi2001::api_service::implementation::categories(
        &crate::rom::rom2001::sql_service::rooms::SqliteRoomRepository::new(pool.clone()),
    )
    .await
    .map(|rows| {
        rows.into_iter()
            .map(|c| (c.code, c.label))
            .collect::<Vec<_>>()
    })
    .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    Ok(Html(
        crate::mbr::mbr2002::web_ui::implementation::render_account_categories(
            logout_csrf,
            create_csrf,
            message,
            name,
            room_id,
            categories,
            selected_category,
        ),
    ))
}
