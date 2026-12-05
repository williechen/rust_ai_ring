use crate::sso::sso2001::sql_mapper::MemberSessionStore;

/// 以持有者憑證辨識有效會員，資料存取只收到摘要。
pub(crate) async fn identify_member<S: MemberSessionStore>(
    store: &S,
    credential: &str,
) -> Result<Option<String>, S::Error> {
    let digest = shared::auth::token_digest(credential);
    store.active_member_id(&digest).await
}
