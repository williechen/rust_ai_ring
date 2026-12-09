//! Chat 管理端在同一 SQLite 交易內查核 Session 及頁面／操作權限。
use sqlx::{Sqlite, Transaction};

pub(crate) struct AdminIdentity {
    pub(crate) id: String,
    pub(crate) restricted: bool,
}

/// 只能由已核實格式的管理工作階段摘要查身分，不讀會員 Session。
pub(crate) async fn identity(
    tx: &mut Transaction<'_, Sqlite>,
    digest: &str,
) -> Result<Option<AdminIdentity>, sqlx::Error> {
    let row: Option<(String, bool)> = sqlx::query_as(
        "SELECT s.user_id,s.restricted=1 OR u.is_init_pd=1 OR (u.expired_pd_at IS NOT NULL AND COALESCE(unixepoch(u.expired_pd_at)<=unixepoch(),1))
        FROM uac_login_session s JOIN uac_user u ON u.id=s.user_id
        WHERE s.token_hash=? AND s.expires_at>unixepoch() AND u.user_status='active'"
    ).bind(digest).fetch_optional(&mut **tx).await?;
    Ok(row.map(|(id, restricted)| AdminIdentity { id, restricted }))
}

/// category 是容器；page 及 action 各自需有效允許，個人 deny 優先。
pub(crate) async fn allows(
    tx: &mut Transaction<'_, Sqlite>,
    user: &str,
    page: &'static str,
    action: &'static str,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(r#"
    WITH node AS (
        SELECT c.id AS category_id,p.id AS page_id,a.id AS action_id
        FROM uac_acl p
        JOIN uac_acl c ON c.id=p.acl_parent_id
        JOIN uac_acl a ON a.acl_parent_id=p.id
        WHERE p.acl_category='page' AND p.acl_path=?2 AND p.acl_status='active'
        AND c.acl_category='category' AND c.acl_parent_id IS NULL AND c.acl_status='active'
        AND a.acl_category='action' AND a.acl_path=?3 AND a.acl_status='active'
        AND (SELECT COUNT(*) FROM uac_acl WHERE acl_category='page' AND acl_path=?2)=1
        AND (SELECT COUNT(*) FROM uac_acl WHERE acl_category='action' AND acl_parent_id=p.id AND acl_path=?3)=1
    ), required AS (
        SELECT page_id AS id FROM node UNION ALL SELECT action_id AS id FROM node
    ), grants AS (
        SELECT ra.acl_id FROM uac_user_role ur
        JOIN uac_role r ON r.id=ur.role_id AND r.role_status='active'
        JOIN uac_role_acl ra ON ra.role_id=r.id WHERE ur.user_id=?1
        UNION SELECT acl_id FROM uac_user_acl WHERE user_id=?1 AND acl_filter='allow'
    )
    SELECT EXISTS(
        SELECT 1 FROM node n WHERE NOT EXISTS(
            SELECT 1 FROM uac_user_acl
            WHERE user_id=?1 AND acl_id IN(n.category_id,n.page_id,n.action_id) AND acl_filter!='allow'
        ) AND NOT EXISTS(
            SELECT id FROM required WHERE id NOT IN (SELECT acl_id FROM grants)
        )
    )"#).bind(user).bind(page).bind(action).fetch_one(&mut **tx).await
}

/// 只更新尚未過期的管理工作階段，回傳要同步到 Cookie 的剩餘秒數。
pub(crate) async fn renew(
    tx: &mut Transaction<'_, Sqlite>,
    digest: &str,
    idle_seconds: i64,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(
        "UPDATE uac_login_session SET expires_at=MAX(expires_at,unixepoch()+?)
        WHERE token_hash=? AND expires_at>unixepoch() RETURNING expires_at-unixepoch()",
    )
    .bind(idle_seconds)
    .bind(digest)
    .fetch_one(&mut **tx)
    .await
}
