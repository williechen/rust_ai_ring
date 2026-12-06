use std::future::Future;

/// 透過憑證摘要查核有效會員的資料存取契約。
pub(crate) trait MemberSessionStore {
    type Error;

    fn active_member_id(
        &self,
        digest: &str,
    ) -> impl Future<Output = Result<Option<String>, Self::Error>> + Send;

    fn renew(
        &self,
        digest: &str,
        idle_seconds: i64,
    ) -> impl Future<Output = Result<bool, Self::Error>> + Send;
}
