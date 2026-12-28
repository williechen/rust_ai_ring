use crate::acl::acl1001::api_service::{PermissionReadPort, ReportRead};
use crate::usr::usr1001::api_dto::{InspectionError, ViewerAuditRow, ViewerDetail};
use crate::usr::usr1001::sql_mapper::{ViewerInspectionDao, ViewerInspectionTransaction};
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
    search: &str,
) -> Result<Vec<(String, String, String, String)>, sqlx::Error> {
    let escaped = search
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    let pattern = format!("%{escaped}%");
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
                AND u.user_acnt ILIKE $1 ESCAPE '\'
                AND NOT EXISTS(
                    SELECT 1 
                    FROM uac_user_role ar 
                    WHERE ar.user_id=u.id 
                        AND ar.role_id='analytics-admin') 
            ORDER BY u.user_acnt 
            LIMIT 100"#,
    )
    .bind(pattern)
    .fetch_all(pool)
    .await
}

/// 檢視者管理頁允許投影的最低必要資料。
#[derive(sqlx::FromRow)]
struct ViewerDetailRow {
    pub(crate) id: String,
    pub(crate) account: String,
    pub(crate) status: String,
    pub(crate) joined: String,
}

impl From<ViewerDetailRow> for ViewerDetail {
    fn from(row: ViewerDetailRow) -> Self {
        Self {
            id: row.id,
            account: row.account,
            status: row.status,
            joined: row.joined,
        }
    }
}

/// 在單一快照內核對帳號管理 Read 和目標檢視者身分。
pub(crate) async fn authorized_viewer<'a>(
    pool: &'a PgPool,
    hash: &str,
    id: &str,
) -> Result<(sqlx::Transaction<'a, sqlx::Postgres>, ViewerDetail), InspectionError> {
    let unavailable = |_| InspectionError::Unavailable;
    let mut tx = pool.begin().await.map_err(unavailable)?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ")
        .execute(&mut *tx)
        .await
        .map_err(unavailable)?;
    let allowed = tx
        .can_read_accounts(hash)
        .await
        .map_err(|_| InspectionError::Unavailable)?;
    if !allowed {
        return Err(InspectionError::Forbidden);
    }
    let viewer: ViewerDetailRow=sqlx::query_as(
        r#"SELECT u.id,u.user_acnt AS account,u.user_status AS status,to_char(u.created_at,'YYYY-MM-DD HH24:MI:SS') AS joined
           FROM uac_user u WHERE u.id=$1
           AND EXISTS(SELECT 1 FROM uac_user_role r WHERE r.user_id=u.id AND r.role_id='analytics-viewer')
           AND NOT EXISTS(SELECT 1 FROM uac_user_role r WHERE r.user_id=u.id AND r.role_id='analytics-admin')"#
    ).bind(id).fetch_optional(&mut *tx).await.map_err(unavailable)?.ok_or(InspectionError::NotFound)?;
    Ok((tx, viewer.into()))
}

/// 指定檢視者的帳號管理稽核投影。
#[derive(sqlx::FromRow)]
struct ViewerAuditRowDb {
    pub utc: String,
    pub actor: String,
    pub action: String,
    pub result: String,
}

impl From<ViewerAuditRowDb> for ViewerAuditRow {
    fn from(row: ViewerAuditRowDb) -> Self {
        Self {
            utc: row.utc,
            actor: row.actor,
            action: row.action,
            result: row.result,
        }
    }
}

pub(crate) async fn viewer_audit_rows(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    id: &str,
) -> Result<Vec<ViewerAuditRow>, sqlx::Error> {
    let rows: Vec<ViewerAuditRowDb> = sqlx::query_as(
        r#"SELECT to_char(a.created_at AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS"Z"') AS utc,
                 COALESCE(actor.user_acnt,'未知帳號') AS actor,a.action,a.result
            FROM analytics_account_audit a LEFT JOIN uac_user actor ON actor.id=a.actor_id
            WHERE a.target_id=$1 AND a.action IN ('create_viewer','disable_viewer','update_viewer_sources')
            ORDER BY a.created_at DESC,a.id DESC LIMIT 100"#
    ).bind(id).fetch_all(&mut **tx).await?;
    Ok(rows.into_iter().map(Into::into).collect())
}

pub(crate) async fn report_access(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    id: &str,
) -> Result<Vec<(&'static str, bool)>, InspectionError> {
    let summary = tx
        .can_read_report(id, ReportRead::Summary)
        .await
        .map_err(|_| InspectionError::Unavailable)?;
    let mut rows = Vec::new();
    for (label, report) in [("Chat", ReportRead::Chat), ("Desktop Pet", ReportRead::Pet)] {
        rows.push((
            label,
            summary
                && tx
                    .can_read_report(id, report)
                    .await
                    .map_err(|_| InspectionError::Unavailable)?,
        ));
    }
    Ok(rows)
}

impl ViewerInspectionDao for PgPool {
    type Transaction<'a> = sqlx::Transaction<'a, sqlx::Postgres>;

    async fn authorize<'a>(
        &'a self,
        token_hash: &str,
        viewer_id: &str,
    ) -> Result<(Self::Transaction<'a>, ViewerDetail), InspectionError> {
        authorized_viewer(self, token_hash, viewer_id).await
    }
}

impl ViewerInspectionTransaction for sqlx::Transaction<'_, sqlx::Postgres> {
    async fn audit_rows(
        &mut self,
        viewer_id: &str,
    ) -> Result<Vec<ViewerAuditRow>, InspectionError> {
        viewer_audit_rows(self, viewer_id)
            .await
            .map_err(|_| InspectionError::Unavailable)
    }

    async fn report_access(
        &mut self,
        viewer_id: &str,
    ) -> Result<Vec<(&'static str, bool)>, InspectionError> {
        report_access(self, viewer_id).await
    }

    async fn finish(self) -> Result<(), InspectionError> {
        self.commit()
            .await
            .map_err(|_| InspectionError::Unavailable)
    }
}
