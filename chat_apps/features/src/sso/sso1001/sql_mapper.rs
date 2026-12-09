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

/// 開始同一個 SQLite 登入交易，未知或停用管理帳號不建立工作階段。
#[async_trait]
pub(crate) trait LoginDao: Sync {
    type Attempt: LoginAttempt + Send;

    async fn start(&self, account: &str) -> Result<Option<Self::Attempt>, ()>;
}

/// 已取得寫鎖的管理登入快照；落盤失敗時交易必須回滾。
#[async_trait]
pub(crate) trait LoginAttempt {
    fn password_hash(&self) -> &str;
    fn restricted(&self) -> bool;
    fn waiting(&self) -> &shared::login_wait::WaitState;
    async fn now(&mut self) -> Result<u64, ()>;
    async fn reject(self, state: shared::login_wait::WaitState) -> Result<(), ()>;
    async fn accept(self, digest: &str, idle_seconds: i64) -> Result<(), ()>;
}

#[async_trait]
pub(crate) trait LogoutDao: Sync {
    async fn revoke(&self, digest: &str) -> Result<(), ()>;
}
