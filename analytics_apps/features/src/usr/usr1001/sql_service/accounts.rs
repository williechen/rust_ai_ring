//! 檢視者帳號建立與停用的 PostgreSQL 交易。
use crate::common::access::{Crud, OperationError};
use crate::usr::usr1001::api_service::implementation::Actor;
use crate::usr::usr1001::sql_service::access::PgViewerAccess;

/// 已由入口驗證的新檢視者；密碼只接受雜湊值。
pub(crate) struct NewViewerAccount {
    pub(crate) username: String,
    pub(crate) password_hash: String,
    pub(crate) email: String,
    pub(crate) chat: bool,
    pub(crate) pet: bool,
}

impl PgViewerAccess {
    /// 在同一交易停用檢視者、撤銷其工作階段並寫入稽核。
    pub(crate) async fn disable(&self, actor: &Actor, target: &str) -> Result<(), OperationError> {
        let mut tx = self.authorized(actor, Crud::Delete).await?;
        let status: Option<String> = sqlx::query_scalar(
            r#"SELECT u.user_status
            FROM uac_user u
            JOIN uac_user_role ur
                ON ur.user_id=u.id
            WHERE u.id=$1
                AND ur.role_id='analytics-viewer'
                AND NOT EXISTS(
                    SELECT 1
                    FROM uac_user_role ar
                    WHERE ar.user_id=u.id
                        AND ar.role_id='analytics-admin')"#,
        )
        .bind(target)
        .fetch_optional(&mut *tx)
        .await?;
        if status.is_none() {
            return Err(OperationError::NotFound);
        }
        // 條件寫入確保同時停用只有一次生效，不需先鎖定帳號列。
        let disabled = sqlx::query(
            "UPDATE uac_user SET user_status='disabled',updated_at=now() WHERE id=$1 AND user_status='active'",
        )
        .bind(target)
        .execute(&mut *tx)
        .await?;
        if disabled.rows_affected() == 0 {
            return Err(OperationError::Conflict);
        }
        sqlx::query("DELETE FROM uac_login_session WHERE user_id=$1")
            .bind(target)
            .execute(&mut *tx)
            .await?;
        crate::common::audit::record(&mut *tx, &actor.id, target, "disable_viewer", "disabled")
            .await?;
        tx.commit().await?;
        Ok(())
    }

    /// 在同一交易建立唯讀帳號、角色、個人授權與稽核。
    pub(crate) async fn create(
        &self,
        actor: &Actor,
        account: NewViewerAccount,
    ) -> Result<(), OperationError> {
        let mut tx = self.authorized(actor, Crud::Create).await?;
        let id = uuid::Uuid::new_v4().to_string();
        sqlx::query(
            r#"INSERT INTO uac_user(id
                ,user_acnt
                ,user_pd
                ,user_email
                ,user_name
                ,user_status
                ,is_init_pd
                ,created_at
                ,updated_at
            ) VALUES($1,$2,$3,$4,$2,'active',TRUE,now(),now())"#,
        )
        .bind(&id)
        .bind(account.username)
        .bind(account.password_hash)
        .bind(account.email)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "INSERT INTO uac_user_role(user_id,role_id,created_at) VALUES($1,'analytics-viewer',now())",
        )
        .bind(&id)
        .execute(&mut *tx)
        .await?;
        // 檢視者角色不含密碼更新權限，因此以個人授權提供必要的本人操作，
        // 不藉此恢復已移除的角色權限。
        for (enabled, acl) in [
            (true, "analytics-password-update"),
            (account.chat, "analytics-chat"),
            (account.pet, "analytics-pet"),
        ] {
            if enabled {
                sqlx::query(
                    "INSERT INTO uac_user_acl(user_id,acl_id,acl_filter,created_at) VALUES($1,$2,'allow',now())",
                )
                .bind(&id)
                .bind(acl)
                .execute(&mut *tx)
                .await?;
            }
        }
        crate::common::audit::record(&mut *tx, &actor.id, &id, "create_viewer", "created").await?;
        tx.commit().await?;
        Ok(())
    }
}
