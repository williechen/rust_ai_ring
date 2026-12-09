use super::sql_dto::MemberRow;
use async_trait::async_trait;

pub(crate) enum ReadMembers {
    SignedOut,
    PasswordRequired,
    Forbidden,
    Visible(Vec<MemberRow>, i64),
}

/// 在一致的讀取交易內查核管理身分、頁面與 Read，之後投影必要會員欄位。
#[async_trait]
pub(crate) trait MemberListDao: Sync {
    async fn authorized_lookup(
        &self,
        digest: &str,
        keyword: &str,
        idle: i64,
    ) -> Result<ReadMembers, ()>;
}
