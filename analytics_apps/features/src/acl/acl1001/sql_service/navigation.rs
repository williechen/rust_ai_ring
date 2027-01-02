//! 工作階段可見導覽頁面的查詢。
use crate::common::web::navigation::NavigationPage;

/// 查詢已授權且父分類有效的頁面。
const PAGE_SQL: &str = r#"
WITH person AS (
    SELECT s.user_id
    FROM uac_login_session s
    JOIN uac_user u
        ON u.id=s.user_id
    WHERE s.token_hash=$1
        AND s.expires_at>floor(extract(epoch from now()))::bigint
        AND u.user_status='active'
),
granted AS (
    SELECT a.*
    FROM uac_acl a
    CROSS JOIN person p
    WHERE a.acl_status='active'
        AND NOT EXISTS(
            SELECT 1
            FROM uac_user_acl x
            WHERE x.user_id=p.user_id
                AND x.acl_id=a.id
                AND x.acl_filter='deny'
        )
        AND (
            EXISTS(
                SELECT 1
                FROM uac_user_acl x
                WHERE x.user_id=p.user_id
                    AND x.acl_id=a.id
                    AND x.acl_filter='allow'
            )
            OR EXISTS(
                SELECT 1
                FROM uac_user_role ur
                JOIN uac_role r ON r.id=ur.role_id
                JOIN uac_role_acl ra ON ra.role_id=r.id
                WHERE ur.user_id=p.user_id
                AND r.role_status='active'
                AND ra.acl_id=a.id
            )
        )
)

SELECT c.id
    ,c.acl_name
    ,p.id
    ,p.acl_name
    ,p.acl_path
FROM granted p
JOIN uac_acl c
    ON c.id=p.acl_parent_id
    AND c.acl_category='category'
    AND c.acl_parent_id IS NULL
    AND c.acl_status='active'
CROSS JOIN person who
WHERE p.acl_category='page'
    AND (SELECT count(*)
         FROM uac_acl other
         WHERE other.acl_category='page'
           AND other.acl_path=p.acl_path)=1
    AND NOT EXISTS(
        SELECT 1
        FROM uac_user_acl x
        WHERE x.user_id=who.user_id
          AND x.acl_id=c.id
          AND x.acl_filter='deny'
    )
ORDER BY c.id,p.id
"#;

/// 讀取工作階段可見的頁面；每個頁面一列。
pub(super) async fn pages(
    pool: &sqlx::PgPool,
    token_hash: &str,
) -> Result<Vec<NavigationPage>, sqlx::Error> {
    let rows: Vec<(String, String, String, String, String)> = sqlx::query_as(PAGE_SQL)
        .bind(token_hash)
        .fetch_all(pool)
        .await?;
    Ok(rows
        .into_iter()
        .map(
            |(category_id, category_name, page_id, page_name, path)| NavigationPage {
                category_id,
                category_name,
                page_id,
                page_name,
                path,
            },
        )
        .collect())
}
