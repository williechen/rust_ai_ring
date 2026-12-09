use super::sql_mapper::{MemberListDao, ReadMembers};
use shared::auth::token_digest;

/// 邊界只接受管理端 Cookie 取得的憑證，資料層只接收摘要。
pub(crate) async fn list_members(
    dao: &impl MemberListDao,
    token: &str,
    keyword: &str,
    idle: i64,
) -> Result<ReadMembers, ()> {
    if token.len() != 64 || !token.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Ok(ReadMembers::SignedOut);
    }
    dao.authorized_lookup(&token_digest(token), keyword.trim(), idle)
        .await
}
