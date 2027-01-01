use shared::login_wait::WaitState;
use shared::login_wait::failed;
use shared::login_wait::remaining;

use sqlx::Sqlite;
use sqlx::SqlitePool;

/// 一次登入讀到的帳號與等待狀態。驗證密碼期間不占用資料列或交易，
/// 寫入時才核對狀態仍與讀取時相同；不同表示其他登入已先更新。
pub struct LoginAttempt {
    pool: SqlitePool,
    user_id: String,
    pub password_hash: String,
    pub initial: bool,
    pub waiting: WaitState,
}

impl LoginAttempt {
    /// 讀取唯一且啟用中的帳號；找不到時回傳 `None`。
    pub async fn read(pool: &SqlitePool, name: &str) -> Result<Option<Self>, String> {
        let rows: Vec<(String, String, bool, String, String, String, String)> = sqlx::query_as(
            r#"SELECT u.id
                ,u.user_pd
                ,u.is_init_pd
                ,u.user_status
                ,COALESCE(a.failures,'0')
                ,COALESCE(a.next_delay,'0')
                ,COALESCE(a.blocked_until,'0')
            FROM mbr_user u
            LEFT JOIN mbr_login_attempt a
                ON a.user_id=u.id
            WHERE lower(u.user_acnt)=lower(?1)
            ORDER BY u.id
            LIMIT 2"#,
        )
        .bind(name)
        .fetch_all(pool)
        .await
        .map_err(|_| "無法讀取帳號")?;
        let mut rows = rows.into_iter();
        let (Some((user_id, password_hash, initial, status, failures, delay, until)), None) =
            (rows.next(), rows.next())
        else {
            return Ok(None);
        };
        if status != "active" {
            return Ok(None);
        }
        Ok(Some(Self {
            pool: pool.clone(),
            user_id,
            password_hash,
            initial,
            waiting: WaitState {
                failures,
                delay,
                until,
            },
        }))
    }

    async fn now(&self) -> Result<u64, String> {
        let now: i64 = sqlx::query_scalar("SELECT unixepoch()")
            .fetch_one(&self.pool)
            .await
            .map_err(|_| "無法讀取時鐘")?;
        u64::try_from(now).map_err(|_| "時鐘超出範圍".into())
    }

    /// 依資料庫時鐘計算尚須等待的秒數；`"0"` 表示可以驗證密碼。
    pub async fn wait(&self) -> Result<String, String> {
        remaining(&self.waiting, self.now().await?)
    }

    /// 記錄一次失敗並回傳等待秒數；其他登入已先更新時回傳 `None`。
    pub async fn reject(&self) -> Result<Option<String>, String> {
        let now = self.now().await?;
        let next = failed(&self.waiting, now)?;
        let wait = remaining(&next, now)?;
        Ok(self.replace(&self.pool, &next).await?.then_some(wait))
    }

    /// 清除等待並建立工作階段；等待狀態或密碼已變更時整筆回滾並回傳 `false`。
    pub async fn accept(&self, id: &str, digest: &str) -> Result<bool, String> {
        let mut tx = self.pool.begin().await.map_err(|_| "無法開始登入交易")?;
        if !self.replace(&mut *tx, &WaitState::default()).await? {
            return Ok(false);
        }
        let created = sqlx::query(
            r#"INSERT INTO mbr_session(id,mbr_user_id,token_hash,expires_at)
            SELECT ?1,u.id,?2,unixepoch()+?3 FROM mbr_user u
            WHERE u.id=?4 AND u.user_pd=?5 AND u.user_status='active'"#,
        )
        .bind(id)
        .bind(digest)
        .bind(crate::sso::sso2001::api_service::session_limits::MEMBER_SESSION_IDLE_SECONDS)
        .bind(&self.user_id)
        .bind(&self.password_hash)
        .execute(&mut *tx)
        .await
        .map_err(|_| "無法建立登入工作階段")?
        .rows_affected()
            == 1;
        if created {
            tx.commit().await.map_err(|_| "無法提交登入")?;
        }
        Ok(created)
    }

    /// 只有目前狀態仍等於讀取值時才寫入；已被其他登入更新時不寫入。
    async fn replace<'e>(
        &self,
        executor: impl sqlx::Executor<'e, Database = Sqlite>,
        next: &WaitState,
    ) -> Result<bool, String> {
        sqlx::query(
            r#"INSERT INTO mbr_login_attempt(user_id,failures,next_delay,blocked_until)
            VALUES(?1,?2,?3,?4)
            ON CONFLICT(user_id) DO UPDATE
            SET failures=excluded.failures
                ,next_delay=excluded.next_delay
                ,blocked_until=excluded.blocked_until
            WHERE mbr_login_attempt.failures=?5
                AND mbr_login_attempt.next_delay=?6
                AND mbr_login_attempt.blocked_until=?7"#,
        )
        .bind(&self.user_id)
        .bind(&next.failures)
        .bind(&next.delay)
        .bind(&next.until)
        .bind(&self.waiting.failures)
        .bind(&self.waiting.delay)
        .bind(&self.waiting.until)
        .execute(executor)
        .await
        .map(|done| done.rows_affected() == 1)
        .map_err(|_| "無法保存等待".into())
    }
}
