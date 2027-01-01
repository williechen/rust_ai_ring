//! 各管理功能共用的帳號稽核寫入。

/// 寫入一筆稽核；由呼叫端決定沿用既有交易或單獨寫入，只保存識別與固定結果。
pub(crate) async fn record<'e>(
    executor: impl sqlx::Executor<'e, Database = sqlx::Postgres>,
    actor: &str,
    target: &str,
    action: &str,
    result: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO analytics_account_audit(id,actor_id,target_id,action,result)
         VALUES($1,$2,$3,$4,$5)",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(actor)
    .bind(target)
    .bind(action)
    .bind(result)
    .execute(executor)
    .await
    .map(|_| ())
}
