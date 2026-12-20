use sqlx::PgPool;

pub async fn session_actor(pool: &PgPool, token_hash: &str) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar(
        r#"SELECT user_id 
        FROM uac_login_session 
        WHERE token_hash=$1"#,
    )
    .bind(token_hash)
    .fetch_optional(pool)
    .await
}

/// 只投影可管理且有效的檢視者，排除同時具有管理者角色的帳號。
pub async fn active_viewers(
    pool: &PgPool,
) -> Result<Vec<(String, String, String, String)>, sqlx::Error> {
    sqlx::query_as(
        r#"SELECT u.id
            ,u.user_acnt
            ,COALESCE((
                SELECT acl_filter 
                FROM uac_user_acl a 
                WHERE a.user_id=u.id 
                    AND a.acl_id='analytics-chat'),'inherit')
            ,COALESCE((
                SELECT acl_filter 
                FROM uac_user_acl a 
                WHERE a.user_id=u.id 
                    AND a.acl_id='analytics-pet'),'inherit') 
            FROM uac_user u 
            JOIN uac_user_role ur 
                ON ur.user_id=u.id 
            WHERE ur.role_id='analytics-viewer' 
                AND u.user_status='active' 
                AND NOT EXISTS(
                    SELECT 1 
                    FROM uac_user_role ar 
                    WHERE ar.user_id=u.id 
                        AND ar.role_id='analytics-admin') 
            ORDER BY u.user_acnt 
            LIMIT 100"#,
    )
    .fetch_all(pool)
    .await
}

/// 檢視者管理頁允許投影的最低必要資料。
#[derive(sqlx::FromRow)]
pub(crate) struct ViewerDetail {
    pub(crate) id: String,
    pub(crate) account: String,
    pub(crate) status: String,
    pub(crate) joined: String,
}

/// 在單一快照內核對帳號管理 Read 和目標檢視者身分。
pub(crate) async fn authorized_viewer<'a>(
    pool: &'a PgPool,
    hash: &str,
    id: &str,
) -> Result<(sqlx::Transaction<'a, sqlx::Postgres>, ViewerDetail), axum::http::StatusCode> {
    use axum::http::StatusCode;
    let unavailable = |_| StatusCode::SERVICE_UNAVAILABLE;
    let mut tx = pool.begin().await.map_err(unavailable)?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ")
        .execute(&mut *tx)
        .await
        .map_err(unavailable)?;
    let allowed: bool =
        sqlx::query_scalar(crate::acl::acl1001::sql_service::permissions::PERMISSION_SQL)
            .bind(hash)
            .bind("/accounts/new")
            .bind("read")
            .fetch_one(&mut *tx)
            .await
            .map_err(unavailable)?;
    if !allowed {
        return Err(StatusCode::FORBIDDEN);
    }
    let viewer=sqlx::query_as(
        r#"SELECT u.id,u.user_acnt AS account,u.user_status AS status,to_char(u.created_at,'YYYY-MM-DD HH24:MI:SS') AS joined
           FROM uac_user u WHERE u.id=$1
           AND EXISTS(SELECT 1 FROM uac_user_role r WHERE r.user_id=u.id AND r.role_id='analytics-viewer')
           AND NOT EXISTS(SELECT 1 FROM uac_user_role r WHERE r.user_id=u.id AND r.role_id='analytics-admin')"#
    ).bind(id).fetch_optional(&mut *tx).await.map_err(unavailable)?.ok_or(StatusCode::NOT_FOUND)?;
    Ok((tx, viewer))
}

/// 指定檢視者的帳號管理稽核投影。
#[derive(sqlx::FromRow)]
pub(crate) struct ViewerAuditRow {
    pub utc: String,
    pub actor: String,
    pub action: String,
    pub result: String,
}

pub(crate) async fn viewer_audit_rows(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    id: &str,
) -> Result<Vec<ViewerAuditRow>, sqlx::Error> {
    sqlx::query_as(
        r#"SELECT to_char(a.created_at AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS"Z"') AS utc,
                 COALESCE(actor.user_acnt,'未知帳號') AS actor,a.action,a.result
            FROM analytics_account_audit a LEFT JOIN uac_user actor ON actor.id=a.actor_id
            WHERE a.target_id=$1 AND a.action IN ('create_viewer','disable_viewer','update_viewer_sources')
            ORDER BY a.created_at DESC,a.id DESC LIMIT 100"#
    ).bind(id).fetch_all(&mut **tx).await
}
