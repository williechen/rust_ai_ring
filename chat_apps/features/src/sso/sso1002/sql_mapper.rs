use async_trait::async_trait;

pub(crate) enum PasswordOutcome {
    Changed,
    SignedOut,
    Forbidden,
    Invalid,
    EmailTaken,
}

pub(crate) enum Lookup<T> {
    Ready(T),
    SignedOut,
    Forbidden,
}

#[async_trait]
pub(crate) trait PasswordDao: Sync {
    type Change: PasswordChange + Send;

    async fn begin(&self, digest: &str) -> Result<Lookup<Self::Change>, ()>;
}

/// 已讀取的改密請求；提交時須重驗工作階段、權限及原密碼未變。
#[async_trait]
pub(crate) trait PasswordChange {
    fn current_hash(&self) -> &str;
    async fn finish(self, new_hash: &str, email: &str) -> Result<PasswordOutcome, ()>;
}

#[async_trait]
pub(crate) trait PasswordPageDao: Sync {
    async fn read_and_renew(&self, digest: &str, idle: i64) -> Result<Lookup<i64>, ()>;
}
