use super::sql_mapper::{BootstrapDao, BootstrapOutcome};
use super::sql_mapper::{LoginAttempt, LoginDao};
use async_trait::async_trait;
use shared::login_wait::WaitState;
use sqlx::SqlitePool;

pub(crate) struct SqliteAdminAuth(pub(crate) SqlitePool);

#[async_trait]
impl BootstrapDao for SqliteAdminAuth {
    /// 取得寫入鎖後再確認空庫或既有帳號，重啟不補回已撤銷權限。
    async fn initialize(&self, password_hash: &str) -> Result<BootstrapOutcome, ()> {
        self.initialize_atomic(password_hash).await.map_err(|_| ())
    }
}

impl SqliteAdminAuth {
    async fn initialize_atomic(
        &self,
        password_hash: &str,
    ) -> Result<BootstrapOutcome, sqlx::Error> {
        let mut tx = self.0.begin_with("BEGIN IMMEDIATE").await?;
        let (total, admins): (i64, i64) = sqlx::query_as(
            "SELECT COUNT(*), COUNT(CASE WHEN lower(user_acnt)='admin' THEN 1 END) FROM uac_user",
        )
        .fetch_one(&mut *tx)
        .await?;
        if total != 0 {
            let result = if admins == 1 {
                BootstrapOutcome::AlreadyPresent
            } else {
                BootstrapOutcome::Incompatible
            };
            tx.rollback().await?;
            return Ok(result);
        }

        let id = uuid::Uuid::new_v4().to_string();
        sqlx::query("INSERT INTO uac_user(id,user_acnt,user_pd,user_email,user_name,user_status,is_init_pd,created_at,updated_at) VALUES(?,'admin',?,'admin@localhost.invalid','管理員','active',1,CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)")
            .bind(&id)
            .bind(password_hash)
            .execute(&mut *tx)
            .await?;
        sqlx::query("INSERT INTO uac_role(id,role_name,role_status,created_at,updated_at) VALUES('chat-admin','管理員','active',CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)")
            .execute(&mut *tx)
            .await?;
        sqlx::query("INSERT INTO uac_user_role(user_id,role_id,created_at) VALUES(?,'chat-admin',CURRENT_TIMESTAMP)")
            .bind(&id)
            .execute(&mut *tx)
            .await?;
        for (key, name, path, category, parent) in [
            (
                "chat-admin-root",
                "系統管理",
                "system-management",
                "category",
                None,
            ),
            (
                "chat-admin-members",
                "會員清單",
                "/mbr/mbr1001/index",
                "page",
                Some("chat-admin-root"),
            ),
            (
                "chat-admin-members-read",
                "查詢會員",
                "read",
                "action",
                Some("chat-admin-members"),
            ),
            (
                "chat-admin-password",
                "管理端改密",
                "/sso/sso1002/index",
                "page",
                Some("chat-admin-root"),
            ),
            (
                "chat-admin-password-update",
                "變更密碼",
                "update",
                "action",
                Some("chat-admin-password"),
            ),
        ] {
            sqlx::query("INSERT INTO uac_acl(id,acl_name,acl_path,acl_category,acl_parent_id,acl_status,created_at,updated_at) VALUES(?,?,?,?,?,'active',CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)")
                .bind(key).bind(name).bind(path).bind(category).bind(parent)
                .execute(&mut *tx).await?;
            // category 是容器，不藉由種子在子節點默認授權。
            if category != "category" {
                sqlx::query("INSERT INTO uac_role_acl(role_id,acl_id,created_at) VALUES('chat-admin',?,CURRENT_TIMESTAMP)")
                    .bind(key).execute(&mut *tx).await?;
            }
        }
        sqlx::query("INSERT INTO uac_role_acl(role_id,acl_id,created_at) SELECT 'chat-admin',id,CURRENT_TIMESTAMP FROM uac_acl WHERE id IN ('chat-admin-roles','chat-admin-roles-read','chat-admin-roles-create','chat-admin-roles-update','chat-admin-permissions','chat-admin-permissions-read')")
            .execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(BootstrapOutcome::Created)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sso::sso1001::api_service;
    use argon2::{Argon2, PasswordHash, PasswordVerifier};

    #[sqlx::test(migrations = "./migrations")]
    async fn sso1001_integration_012_admin_bootstrap_is_atomic_and_preserves_revocation(
        pool: SqlitePool,
    ) {
        let first = SqliteAdminAuth(pool.clone());
        let second = SqliteAdminAuth(pool.clone());
        let (a, b) = tokio::join!(
            api_service::initialize(&first),
            api_service::initialize(&second)
        );
        assert!(matches!(
            (a.unwrap(), b.unwrap()),
            (BootstrapOutcome::Created, BootstrapOutcome::AlreadyPresent)
                | (BootstrapOutcome::AlreadyPresent, BootstrapOutcome::Created)
        ));
        let (id, hash, initial): (String, String, bool) =
            sqlx::query_as("SELECT id,user_pd,is_init_pd FROM uac_user WHERE user_acnt='admin'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert!(initial);
        assert_ne!(hash, "admin");
        assert!(
            Argon2::default()
                .verify_password(b"admin", &PasswordHash::new(&hash).unwrap())
                .is_ok()
        );
        let grants: Vec<(String, String)> =
            sqlx::query_as("SELECT role_id,acl_id FROM uac_role_acl ORDER BY role_id,acl_id")
                .fetch_all(&pool)
                .await
                .unwrap();
        let expected: Vec<(String, String)> = [
            "chat-admin-members",
            "chat-admin-members-read",
            "chat-admin-password",
            "chat-admin-password-update",
            "chat-admin-permissions",
            "chat-admin-permissions-read",
            "chat-admin-roles",
            "chat-admin-roles-create",
            "chat-admin-roles-read",
            "chat-admin-roles-update",
        ]
        .into_iter()
        .map(|acl| ("chat-admin".into(), acl.into()))
        .collect();
        assert_eq!(grants, expected);

        sqlx::query("DELETE FROM uac_role_acl WHERE acl_id='chat-admin-members-read'")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("UPDATE uac_user SET user_status='disabled',is_init_pd=0 WHERE id=?")
            .bind(&id)
            .execute(&pool)
            .await
            .unwrap();
        assert_eq!(
            api_service::initialize(&first).await.unwrap(),
            BootstrapOutcome::AlreadyPresent
        );
        let unchanged: (String, String, bool) =
            sqlx::query_as("SELECT user_status,user_pd,is_init_pd FROM uac_user WHERE id=?")
                .bind(&id)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(unchanged, ("disabled".into(), hash, false));
        assert_eq!(
            sqlx::query_scalar::<_, i64>(
                "SELECT COUNT(*) FROM uac_role_acl WHERE acl_id='chat-admin-members-read'"
            )
            .fetch_one(&pool)
            .await
            .unwrap(),
            0
        );
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn sso1001_integration_013_failed_seed_rolls_back_identity_and_role(pool: SqlitePool) {
        sqlx::query("CREATE TRIGGER test_seed_failure BEFORE INSERT ON uac_role_acl BEGIN SELECT RAISE(ABORT,'test seed failure'); END")
            .execute(&pool).await.unwrap();
        assert!(
            api_service::initialize(&SqliteAdminAuth(pool.clone()))
                .await
                .is_err()
        );
        let count: i64 = sqlx::query_scalar("SELECT (SELECT COUNT(*) FROM uac_user) + (SELECT COUNT(*) FROM uac_role) + (SELECT COUNT(*) FROM uac_user_role) + (SELECT COUNT(*) FROM uac_role_acl)")
            .fetch_one(&pool).await.unwrap();
        assert_eq!(count, 0);
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn sso1001_integration_014_management_storage_rejects_wrong_identity(pool: SqlitePool) {
        sqlx::query("INSERT INTO mbr_user(id,user_acnt,user_pd,user_email,user_name,user_status,is_init_pd,created_at,updated_at) VALUES('member-only','member','fixture','member@example.test','會員','active',0,CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)")
            .execute(&pool).await.unwrap();
        let insert = "INSERT INTO uac_login_session(id,user_id,token_hash,restricted,expires_at) VALUES('test',?,?,?,unixepoch()+60)";
        let valid_hash = "a".repeat(64);
        assert!(
            sqlx::query(insert)
                .bind("member-only")
                .bind(&valid_hash)
                .bind(0)
                .execute(&pool)
                .await
                .unwrap_err()
                .as_database_error()
                .unwrap()
                .is_foreign_key_violation()
        );
        let dao = SqliteAdminAuth(pool.clone());
        assert_eq!(
            api_service::initialize(&dao).await.unwrap(),
            BootstrapOutcome::Created
        );
        let id: String = sqlx::query_scalar("SELECT id FROM uac_user WHERE user_acnt='admin'")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert!(
            sqlx::query(insert)
                .bind(&id)
                .bind("plain-invalid-token")
                .bind(0)
                .execute(&pool)
                .await
                .is_err()
        );
        assert!(
            sqlx::query(insert)
                .bind(&id)
                .bind(&valid_hash)
                .bind(2)
                .execute(&pool)
                .await
                .is_err()
        );
        sqlx::query(insert)
            .bind(&id)
            .bind(&valid_hash)
            .bind(1)
            .execute(&pool)
            .await
            .unwrap();
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM mbr_session")
                .fetch_one(&pool)
                .await
                .unwrap(),
            0
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM pragma_foreign_key_check")
                .fetch_one(&pool)
                .await
                .unwrap(),
            0
        );
    }

    #[sqlx::test(migrations = false)]
    async fn sso1001_integration_015_forward_upgrade_preserves_member_and_legacy_checksums(
        pool: SqlitePool,
    ) {
        let full = sqlx::migrate!("./migrations");
        let previous = sqlx::migrate::Migrator::with_migrations(
            full.iter()
                .filter(|m| m.version < 20261208020000)
                .cloned()
                .collect(),
        );
        previous.run(&pool).await.unwrap();
        let ledger_sql = "SELECT version,checksum FROM _sqlx_migrations WHERE success=1 AND version<20261208020000 ORDER BY version";
        let before: Vec<(i64, Vec<u8>)> =
            sqlx::query_as(ledger_sql).fetch_all(&pool).await.unwrap();
        assert!(!before.is_empty());
        sqlx::query("INSERT INTO mbr_user(id,user_acnt,user_pd,user_email,user_name,user_status,is_init_pd,created_at,updated_at) VALUES('legacy','legacy','fixture','legacy@example.test','原會員','active',0,CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)")
            .execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO mbr_session(id,mbr_user_id,token_hash,expires_at) VALUES('legacy-session','legacy','fixture',unixepoch()+60)")
            .execute(&pool).await.unwrap();

        // 如果安裝前已有衝突的管理帳號，整份遷移必須回滾，不能隱性改舊資料。
        for (id, name, email) in [
            ("u1", "Admin", "a@example.test"),
            ("u2", "admin", "b@example.test"),
        ] {
            sqlx::query("INSERT INTO uac_user(id,user_acnt,user_pd,user_email,user_name,user_status,is_init_pd,created_at,updated_at) VALUES(?,?,'fixture',?,'既有管理員','active',0,CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)")
                .bind(id).bind(name).bind(email).execute(&pool).await.unwrap();
        }
        assert!(full.run(&pool).await.is_err());
        assert_eq!(sqlx::query_scalar::<_,i64>("SELECT COUNT(*) FROM sqlite_schema WHERE name IN ('uac_login_session','uac_login_attempt','idx_uac_user_account_ci','idx_uac_user_email_ci')")
            .fetch_one(&pool).await.unwrap(),0);
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM uac_user")
                .fetch_one(&pool)
                .await
                .unwrap(),
            2
        );

        // 在測試庫移除特意放入的衝突 fixture，再驗證一般升級路徑。
        sqlx::query("DELETE FROM uac_user WHERE id='u2'")
            .execute(&pool)
            .await
            .unwrap();
        full.run(&pool).await.unwrap();
        let after: Vec<(i64, Vec<u8>)> = sqlx::query_as(ledger_sql).fetch_all(&pool).await.unwrap();
        assert_eq!(before, after);
        let preserved: (String, String) = sqlx::query_as(
            "SELECT m.user_name,s.id FROM mbr_user m JOIN mbr_session s ON s.mbr_user_id=m.id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(preserved, ("原會員".into(), "legacy-session".into()));
        let dao = SqliteAdminAuth(pool.clone());
        assert_eq!(
            api_service::initialize(&dao).await.unwrap(),
            BootstrapOutcome::AlreadyPresent
        );
        assert_eq!(
            sqlx::query_scalar::<_, String>("SELECT user_pd FROM uac_user WHERE id='u1'")
                .fetch_one(&pool)
                .await
                .unwrap(),
            "fixture"
        );
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn sso1001_integration_016_admin_login_waits_and_persists_only_digest(pool: SqlitePool) {
        use crate::sso::sso1001::api_service::{LoginOutcome, login};
        use shared::auth::token_digest;
        let auth = SqliteAdminAuth(pool.clone());
        api_service::initialize(&auth).await.unwrap();

        assert!(matches!(
            login(&auth, " Admin ", "invalid", 1800).await.unwrap(),
            LoginOutcome::Denied
        ));
        let state: (String, String, String) =
            sqlx::query_as("SELECT failures,next_delay,blocked_until FROM uac_login_attempt")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!((&*state.0, &*state.1), ("1", "15"));
        let reopened = SqliteAdminAuth(pool.clone());
        assert!(
            matches!(login(&reopened, "ADMIN", "admin", 1800).await.unwrap(), LoginOutcome::Waiting(n) if n.parse::<u64>().unwrap() <= 15)
        );
        let unchanged: (String, String, String) =
            sqlx::query_as("SELECT failures,next_delay,blocked_until FROM uac_login_attempt")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(state, unchanged);
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM uac_login_session")
                .fetch_one(&pool)
                .await
                .unwrap(),
            0
        );

        sqlx::query("UPDATE uac_login_attempt SET blocked_until='0'")
            .execute(&pool)
            .await
            .unwrap();
        let Ok(LoginOutcome::Accepted { token, restricted }) =
            login(&reopened, "admin", "admin", 1800).await
        else {
            panic!("等待解除後應以正確密碼建立工作階段")
        };
        assert!(restricted);
        let saved: (String, bool) =
            sqlx::query_as("SELECT token_hash,restricted FROM uac_login_session")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(saved.0, token_digest(&token));
        assert_ne!(saved.0, token);
        assert!(saved.1);
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM uac_login_attempt")
                .fetch_one(&pool)
                .await
                .unwrap(),
            0
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM mbr_session")
                .fetch_one(&pool)
                .await
                .unwrap(),
            0
        );
    }
}

/// 管理登入讀到的帳號與等待狀態；前台 Session 資料不參與。
pub(crate) struct SqliteLoginAttempt {
    pool: SqlitePool,
    user_id: String,
    hash: String,
    restricted: bool,
    waiting: WaitState,
}

#[async_trait]
impl LoginDao for SqliteAdminAuth {
    type Attempt = SqliteLoginAttempt;

    async fn start(&self, account: &str) -> Result<Option<Self::Attempt>, ()> {
        let row: Option<(String, String, bool, String, String, String)> = sqlx::query_as(
            "SELECT u.id,u.user_pd,u.is_init_pd=1 OR (u.expired_pd_at IS NOT NULL AND              COALESCE(unixepoch(u.expired_pd_at)<=unixepoch(),1)),             COALESCE(a.failures,'0'),COALESCE(a.next_delay,'0'),COALESCE(a.blocked_until,'0')              FROM uac_user u LEFT JOIN uac_login_attempt a ON a.user_id=u.id              WHERE lower(u.user_acnt)=lower(?) AND u.user_status='active'",
         ).bind(account).fetch_optional(&self.0).await.map_err(|_| ())?;
        let Some((user_id, hash, restricted, failures, delay, until)) = row else {
            return Ok(None);
        };
        Ok(Some(SqliteLoginAttempt {
            pool: self.0.clone(),
            user_id,
            hash,
            restricted,
            waiting: WaitState {
                failures,
                delay,
                until,
            },
        }))
    }
}

#[async_trait]
impl LoginAttempt for SqliteLoginAttempt {
    fn password_hash(&self) -> &str {
        &self.hash
    }
    fn restricted(&self) -> bool {
        self.restricted
    }
    fn waiting(&self) -> &WaitState {
        &self.waiting
    }

    async fn now(&self) -> Result<u64, ()> {
        let now: i64 = sqlx::query_scalar("SELECT unixepoch()")
            .fetch_one(&self.pool)
            .await
            .map_err(|_| ())?;
        u64::try_from(now).map_err(|_| ())
    }

    async fn reject(&self, next: WaitState) -> Result<bool, ()> {
        sqlx::query(
            "INSERT INTO uac_login_attempt(user_id,failures,next_delay,blocked_until) VALUES(?1,?2,?3,?4)
            ON CONFLICT(user_id) DO UPDATE SET failures=excluded.failures,next_delay=excluded.next_delay,blocked_until=excluded.blocked_until
            WHERE uac_login_attempt.failures=?5 AND uac_login_attempt.next_delay=?6 AND uac_login_attempt.blocked_until=?7",
        )
        .bind(&self.user_id)
        .bind(next.failures)
        .bind(next.delay)
        .bind(next.until)
        .bind(&self.waiting.failures)
        .bind(&self.waiting.delay)
        .bind(&self.waiting.until)
        .execute(&self.pool)
        .await
        .map(|done| done.rows_affected() == 1)
        .map_err(|_| ())
    }

    async fn accept(&self, digest: &str, idle_seconds: i64) -> Result<bool, ()> {
        let mut tx = self.pool.begin().await.map_err(|_| ())?;
        sqlx::query("DELETE FROM uac_login_attempt WHERE user_id=? AND failures=? AND next_delay=? AND blocked_until=?")
            .bind(&self.user_id)
            .bind(&self.waiting.failures)
            .bind(&self.waiting.delay)
            .bind(&self.waiting.until)
            .execute(&mut *tx)
            .await
            .map_err(|_| ())?;

        // 仍有等待資料表示其他登入已先記錄失敗；密碼或狀態改變時也不建立工作階段。
        let current = sqlx::query(
            "UPDATE uac_user SET last_login_at=CURRENT_TIMESTAMP
            WHERE id=? AND user_pd=? AND user_status='active'
            AND NOT EXISTS(SELECT 1 FROM uac_login_attempt a WHERE a.user_id=uac_user.id)",
        )
        .bind(&self.user_id)
        .bind(&self.hash)
        .execute(&mut *tx)
        .await
        .map_err(|_| ())?
        .rows_affected()
            == 1;
        if !current {
            return Ok(false);
        }
        sqlx::query("INSERT INTO uac_login_session(id,user_id,token_hash,restricted,expires_at) VALUES(?,?,?,?,unixepoch()+?)")
            .bind(uuid::Uuid::new_v4().to_string()).bind(&self.user_id).bind(digest)
            .bind(self.restricted).bind(idle_seconds).execute(&mut *tx).await.map_err(|_| ())?;
        tx.commit().await.map_err(|_| ())?;
        Ok(true)
    }
}

#[async_trait]
impl super::sql_mapper::LogoutDao for SqliteAdminAuth {
    async fn revoke(&self, digest: &str) -> Result<(), ()> {
        sqlx::query("DELETE FROM uac_login_session WHERE token_hash=?")
            .bind(digest)
            .execute(&self.0)
            .await
            .map_err(|_| ())?;
        Ok(())
    }
}
