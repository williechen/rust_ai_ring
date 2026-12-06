use crate::sso::sso2001::sql_mapper::MemberSessionStore;

/// 以持有者憑證辨識有效會員，資料存取只收到摘要。
pub(crate) async fn identify_member<S: MemberSessionStore>(
    store: &S,
    credential: &str,
) -> Result<Option<String>, S::Error> {
    let digest = shared::auth::token_digest(credential);
    store.active_member_id(&digest).await
}

/// 延長仍有效的會員工作階段，期限沿服務的閒置政策。
pub(crate) async fn renew_member<S: MemberSessionStore>(
    store: &S,
    credential: &str,
) -> Result<bool, S::Error> {
    let digest = shared::auth::token_digest(credential);
    store
        .renew(&digest, super::session_limits::MEMBER_SESSION_IDLE_SECONDS)
        .await
}
