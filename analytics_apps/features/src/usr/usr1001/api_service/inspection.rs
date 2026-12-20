use crate::usr::usr1001::sql_service::directory;
use axum::http::StatusCode;

/// 核對管理讀取權限後取指定檢視者資料。
pub(crate) async fn viewer_detail(
    pool: &sqlx::PgPool,
    hash: &str,
    id: &str,
) -> Result<directory::ViewerDetail, StatusCode> {
    let (tx, viewer) = directory::authorized_viewer(pool, hash, id).await?;
    tx.commit()
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    Ok(viewer)
}

/// 取指定檢視者最近一百筆帳號操作，沿用同一快照的讀取核權。
pub(crate) async fn viewer_audit(
    pool: &sqlx::PgPool,
    hash: &str,
    id: &str,
) -> Result<(directory::ViewerDetail, Vec<directory::ViewerAuditRow>), StatusCode> {
    let (mut tx, viewer) = directory::authorized_viewer(pool, hash, id).await?;
    let rows = directory::viewer_audit_rows(&mut tx, id)
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    tx.commit()
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    Ok((viewer, rows))
}
