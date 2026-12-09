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
    type Change: ChangeTransaction + Send;

    async fn begin(&self, digest: &str) -> Result<Lookup<Self::Change>, ()>;
}

#[async_trait]
pub(crate) trait ChangeTransaction {
    fn current_hash(&self) -> &str;
    async fn finish(self, new_hash: &str, email: &str) -> Result<PasswordOutcome, ()>;
}

#[async_trait]
pub(crate) trait PasswordPageDao: Sync {
    async fn read_and_renew(&self, digest: &str, idle: i64) -> Result<Lookup<i64>, ()>;
}
