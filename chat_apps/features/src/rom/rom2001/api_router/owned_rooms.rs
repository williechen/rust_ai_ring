use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    response::Html,
};
use sqlx::SqlitePool;

/// 以既有會員 Session 視為唯一身分來源，頁面沒有可自訂的會員欄位。
pub(crate) async fn page(
    State(pool): State<SqlitePool>,
    headers: HeaderMap,
) -> Result<Html<String>, StatusCode> {
    let member = crate::sso::sso2001::api_router::session::active_member(&pool, &headers).await?;
    if crate::mbr::mbr2002::api_router::profile::initial(&pool, &member).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let rows = super::super::sql_service::ownership::list_owned(&pool, &member)
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    Ok(Html(super::super::web_ui::owned_rooms::render(rows)))
}
