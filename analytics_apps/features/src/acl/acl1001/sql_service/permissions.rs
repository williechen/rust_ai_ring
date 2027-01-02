//! 頁面與操作權限的 PostgreSQL 核對，並實作共用核權介面供產品組裝位置注入。
use crate::common::access::{
    AccessFuture, AccessUnavailable, Crud, PermissionReadPort, Permissions, ReportRead,
};
use crate::common::web::navigation::NavigationPage;
use shared::auth::token_digest;
use sqlx::{PgPool, Postgres, Transaction};

// 共用頁面與動作判斷，正式 Session 及管理查詢只替換受查人的來源。
macro_rules! permission_sql {
    ($person:literal) => {concat!(r#"
WITH node AS (
    SELECT p.id AS page_id
        ,c.id AS category_id
        ,a.id AS action_id
    FROM uac_acl p 
    JOIN uac_acl c 
        ON c.id=p.acl_parent_id
    JOIN uac_acl a 
        ON a.acl_parent_id=p.id
    WHERE p.acl_category='page' 
        AND p.acl_path=$2 
        AND p.acl_status='active'
        AND c.acl_category='category' 
        AND c.acl_parent_id IS NULL 
        AND c.acl_status='active'
        AND a.acl_category='action' 
        AND a.acl_path=$3 
        AND a.acl_status='active'
        AND (
            SELECT count(*) 
            FROM uac_acl p2 
            WHERE p2.acl_category='page' 
                AND p2.acl_path=$2
        )=1
        AND (
            SELECT count(*) 
            FROM uac_acl a2 
            WHERE a2.acl_parent_id=p.id 
                AND a2.acl_category='action' 
                AND a2.acl_path=$3
        )=1
), 
"#,$person,r#")
        
SELECT EXISTS(
    SELECT 1 
    FROM node n 
    CROSS JOIN person p
    WHERE NOT EXISTS(
        SELECT 1 
        FROM uac_user_acl ua 
        WHERE ua.user_id=p.user_id
        AND ua.acl_id IN(n.category_id,n.page_id,n.action_id) 
        AND ua.acl_filter='deny'
    )
    AND NOT EXISTS(
        SELECT 1 
        FROM (VALUES(n.page_id),(n.action_id)) AS needed(id)
        WHERE NOT EXISTS(
            SELECT 1 
            FROM uac_user_role ur 
            JOIN uac_role r 
                ON r.id=ur.role_id
            JOIN uac_role_acl ra 
                ON ra.role_id=r.id 
                AND ra.acl_id=needed.id
            WHERE ur.user_id=p.user_id 
                AND r.role_status='active'
        )
            AND NOT EXISTS(
                SELECT 1 
                FROM uac_user_acl ua 
                WHERE ua.user_id=p.user_id
                    AND ua.acl_id=needed.id 
                    AND ua.acl_filter='allow'
            )
    )
)
"#)};
}

/// 正式請求由有效 Session 取得操作人。
const PERMISSION_SQL: &str = permission_sql!(
    r#"person AS (
    SELECT s.user_id
    FROM uac_login_session s
    JOIN uac_user u
        ON u.id=s.user_id
    WHERE s.token_hash=$1
        AND s.expires_at>floor(extract(epoch from now()))::bigint
        AND u.user_status='active'
"#
);

/// 管理頁診斷使用已獨立授權的目標 ID，判定報表 Read。
const VIEWER_PERMISSION_SQL: &str = permission_sql!(
    r#"
person AS (
    SELECT id AS user_id FROM uac_user
    WHERE id=$1 AND user_status='active' AND NOT is_init_pd
"#
);

/// 以指定連線或交易查核 Session 對頁面的操作權限；各入口共用同一條規則。
pub(crate) async fn allowed<'e>(
    executor: impl sqlx::Executor<'e, Database = sqlx::Postgres>,
    token_hash: &str,
    path: &str,
    operation: Crud,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(PERMISSION_SQL)
        .bind(token_hash)
        .bind(path)
        .bind(operation.key())
        .fetch_one(executor)
        .await
}

impl PermissionReadPort for sqlx::Transaction<'_, sqlx::Postgres> {
    async fn can_read_accounts(&mut self, token_hash: &str) -> Result<bool, ()> {
        allowed(&mut **self, token_hash, "/usr/usr1001/index", Crud::Read)
            .await
            .map_err(|_| ())
    }

    async fn can_read_report(&mut self, viewer_id: &str, report: ReportRead) -> Result<bool, ()> {
        let path = match report {
            ReportRead::Summary => "/rpt/rpt1001/rat/read-summary/{source}",
            ReportRead::Chat => "/rpt/rpt1001/index?source=web_chat",
            ReportRead::Pet => "/rpt/rpt1001/index?source=desktop_pet",
        };
        sqlx::query_scalar(VIEWER_PERMISSION_SQL)
            .bind(viewer_id)
            .bind(path)
            .bind("read")
            .fetch_one(&mut **self)
            .await
            .map_err(|_| ())
    }
}

/// 以 PostgreSQL 權限樹核對頁面與操作的 ACL1001 實作。
pub(crate) struct PgPermissions {
    pub(crate) pool: PgPool,
}

impl Permissions for PgPermissions {
    fn allowed<'a>(
        &'a self,
        raw: &'a str,
        path: &'a str,
        operation: Crud,
    ) -> AccessFuture<'a, Result<bool, AccessUnavailable>> {
        Box::pin(async move {
            allowed(&self.pool, &token_digest(raw), path, operation)
                .await
                .map_err(|_| AccessUnavailable)
        })
    }

    fn allowed_in<'a, 'c>(
        &'a self,
        tx: &'a mut Transaction<'c, Postgres>,
        token_hash: &'a str,
        path: &'a str,
        operation: Crud,
    ) -> AccessFuture<'a, Result<bool, AccessUnavailable>>
    where
        'c: 'a,
    {
        Box::pin(async move {
            allowed(&mut **tx, token_hash, path, operation)
                .await
                .map_err(|_| AccessUnavailable)
        })
    }

    fn pages<'a>(
        &'a self,
        raw: &'a str,
    ) -> AccessFuture<'a, Result<Vec<NavigationPage>, AccessUnavailable>> {
        Box::pin(async move {
            super::navigation::pages(&self.pool, &token_digest(raw))
                .await
                .map_err(|_| AccessUnavailable)
        })
    }
}

pub(crate) struct PgPermissionCatalog(pub(crate) sqlx::PgPool);
impl super::super::sql_mapper::CatalogReader for PgPermissionCatalog {
    fn read_authorized<'a>(
        &'a self,
        digest: &'a str,
    ) -> std::pin::Pin<
        Box<
            dyn std::future::Future<
                    Output = Result<Option<Vec<super::super::api_dto::PermissionDefinition>>, ()>,
                > + Send
                + 'a,
        >,
    > {
        Box::pin(async move {
            async {
                let mut tx=self.0.begin().await?;
                sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY").execute(&mut *tx).await?;
                if !allowed(&mut *tx,digest,"/acl/acl1001/permissions",Crud::Read).await? {return Ok(None);}
                let rows=sqlx::query_as::<_,(String,String,String)>("SELECT acl_name,acl_category,acl_path FROM uac_acl WHERE acl_status='active' ORDER BY acl_category,acl_path,id").fetch_all(&mut *tx).await?;
                tx.commit().await?;
                Ok(Some(rows))
            }.await.map_err(|_:sqlx::Error|())
        })
    }

    fn read_role_grants<'a>(
        &'a self,
        digest: &'a str,
        role: &'a str,
    ) -> std::pin::Pin<
        Box<
            dyn std::future::Future<Output = Result<super::super::sql_mapper::RoleGrantRead, ()>>
                + Send
                + 'a,
        >,
    > {
        use super::super::sql_mapper::RoleGrantRead;
        Box::pin(async move {
            async {
                let mut tx = self.0.begin().await?;
                sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
                    .execute(&mut *tx).await?;
                for page in ["/acl/acl1001/roles", "/acl/acl1001/permissions"] {
                    if !allowed(&mut *tx, digest, page, Crud::Read).await? { return Ok(RoleGrantRead::Denied); }
                }
                let selected: Option<(String, String)> = sqlx::query_as(
                    "SELECT id,role_name FROM uac_role WHERE role_name=$1 AND role_status='active'",
                ).bind(role).fetch_optional(&mut *tx).await?;
                let Some((id, role)) = selected else { return Ok(RoleGrantRead::Missing); };
                let rows = sqlx::query_as::<_,(String,String,String,String)>(
                    "SELECT a.acl_name,a.acl_category,a.acl_path,a.acl_status FROM uac_role_acl g JOIN uac_acl a ON a.id=g.acl_id WHERE g.role_id=$1 ORDER BY a.acl_category,a.acl_path,a.id",
                ).bind(id).fetch_all(&mut *tx).await?;
                tx.commit().await?;
                Ok(RoleGrantRead::Visible { role, rows })
            }.await.map_err(|_:sqlx::Error|())
        })
    }
}
