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

/// 用管理 Session 讀取一位會員的基本詳情。
pub(crate) async fn member_detail(
    dao: &impl MemberListDao,
    token: &str,
    id: &str,
    idle: i64,
) -> Result<super::sql_mapper::Inspection<super::sql_dto::MemberDetail>, ()> {
    if token.len() != 64 || !token.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Ok(super::sql_mapper::Inspection::SignedOut);
    }
    dao.authorized_detail(&token_digest(token), id, idle).await
}

/// 只讀正常會員的有效會員角色指派。
pub(crate) async fn member_roles(
    dao: &impl MemberListDao,
    token: &str,
    id: &str,
    idle: i64,
) -> Result<super::sql_mapper::Inspection<(String, Vec<String>)>, ()> {
    if token.len() != 64 || !token.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Ok(super::sql_mapper::Inspection::SignedOut);
    }
    dao.authorized_roles(&token_digest(token), id, idle).await
}
