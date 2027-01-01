use async_trait::async_trait;

/// 首次管理身分建立結果；非空但沒有既有管理員時不修復或覆寫。
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum BootstrapOutcome {
    Created,
    AlreadyPresent,
    Incompatible,
}

/// SQLite 轉接器須將帳號、角色、頁面與動作種子放在同一排他寫入交易。
#[async_trait]
pub(crate) trait BootstrapDao: Sync {
    async fn initialize(&self, password_hash: &str) -> Result<BootstrapOutcome, ()>;
}

/// 讀取管理登入狀態，未知或停用管理帳號不建立工作階段。
#[async_trait]
pub(crate) trait LoginDao: Sync {
    type Attempt: LoginAttempt + Send + Sync;

    async fn start(&self, account: &str) -> Result<Option<Self::Attempt>, ()>;
}

/// 管理登入讀到的快照；驗證密碼期間不占用交易。
/// 寫入時狀態已被其他登入更新則回傳 `false`，不留下任何變更。
#[async_trait]
pub(crate) trait LoginAttempt {
    fn password_hash(&self) -> &str;
    fn restricted(&self) -> bool;
    fn waiting(&self) -> &shared::login_wait::WaitState;
    async fn now(&self) -> Result<u64, ()>;
    async fn reject(&self, next: shared::login_wait::WaitState) -> Result<bool, ()>;
    async fn accept(&self, digest: &str, idle_seconds: i64) -> Result<bool, ()>;
}

#[async_trait]
pub(crate) trait LogoutDao: Sync {
    async fn revoke(&self, digest: &str) -> Result<(), ()>;
}
