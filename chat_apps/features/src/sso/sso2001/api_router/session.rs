use crate::common::member_access::AccessError;
use crate::common::web::member_identity::MemberIdentity;
use async_trait::async_trait;
use axum::http::HeaderMap;
use axum::http::StatusCode;
use axum::http::header;
use shared::auth::cookie_token;
use shared::auth::token_digest;
use sqlx::SqlitePool;

/// 對 ROM2001 提供既有 Cookie 與 CSRF 契約，不傳遞明文憑證至 SQL 層。
pub struct RoomCreateRequestAccess;

impl crate::rom::rom2001::api_router::create::CreateRoomRequestAccess for RoomCreateRequestAccess {
    fn session_digest(&self, headers: &HeaderMap) -> Result<String, StatusCode> {
        Ok(token_digest(&session_cookie(headers)?))
    }

    fn create_csrf(&self, headers: &HeaderMap) -> Result<String, StatusCode> {
        csrf_for_create_room(headers)
    }

    fn logout_csrf(&self, headers: &HeaderMap) -> Result<String, StatusCode> {
        csrf_for_logout(headers)
    }
}

pub struct SqliteMemberIdentity(pub SqlitePool);

#[async_trait]
impl MemberIdentity for SqliteMemberIdentity {
    async fn active_member(&self, headers: &HeaderMap) -> Result<String, AccessError> {
        active_member(&self.0, headers).await.map_err(|status| {
            if status == StatusCode::UNAUTHORIZED {
                AccessError::Unauthorized
            } else {
                AccessError::Unavailable
            }
        })
    }

    fn session_digest(&self, headers: &HeaderMap) -> Result<String, AccessError> {
        Ok(token_digest(
            &session_cookie(headers).map_err(|_| AccessError::Unauthorized)?,
        ))
    }
}

pub(crate) fn member_cookie(raw: &str) -> String {
    let seconds = crate::sso::sso2001::api_service::session_limits::MEMBER_SESSION_IDLE_SECONDS;
    format!("chat_session={raw}; HttpOnly; SameSite=Lax; Path=/; Max-Age={seconds}")
}

/// 只接受唯一的 Chat Cookie；其他名稱可以共存，缺少與畸形分開處理。
pub(crate) fn optional_session_cookie(headers: &HeaderMap) -> Result<Option<String>, StatusCode> {
    let mut found = None;
    for value in headers.get_all(header::COOKIE).iter() {
        let value = value.to_str().map_err(|_| StatusCode::UNAUTHORIZED)?;
        for part in value.split(';').map(str::trim) {
            let Some((key, _)) = part.split_once('=') else {
                if part == "chat_session" {
                    return Err(StatusCode::UNAUTHORIZED);
                }
                continue;
            };
            if key.trim() != "chat_session" {
                continue;
            }
            if key != "chat_session" || found.is_some() {
                return Err(StatusCode::UNAUTHORIZED);
            }
            found = Some(cookie_token(part, "chat_session").ok_or(StatusCode::UNAUTHORIZED)?);
        }
    }
    Ok(found)
}

pub(crate) fn session_cookie(headers: &HeaderMap) -> Result<String, StatusCode> {
    optional_session_cookie(headers)?.ok_or(StatusCode::UNAUTHORIZED)
}

/// 使用此應用程式獨立的 SQLite 連線池查核會員工作階段。
/// 資料庫只保存憑證摘要，不保存持有者憑證明碼。
pub async fn active_member(pool: &SqlitePool, headers: &HeaderMap) -> Result<String, StatusCode> {
    let raw = session_cookie(headers)?;
    let store = crate::sso::sso2001::sql_service::member_session::SqliteMemberSessions(pool);
    let member = crate::sso::sso2001::api_service::member_session::identify_member(&store, &raw)
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    member.ok_or(StatusCode::UNAUTHORIZED)
}

pub(crate) async fn renew_member_cookie(
    pool: &SqlitePool,
    headers: &HeaderMap,
) -> Result<String, StatusCode> {
    let raw = session_cookie(headers)?;
    let store = crate::sso::sso2001::sql_service::member_session::SqliteMemberSessions(pool);
    let renewed = crate::sso::sso2001::api_service::member_session::renew_member(&store, &raw)
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    if !renewed {
        return Err(StatusCode::UNAUTHORIZED);
    }
    Ok(member_cookie(&raw))
}

pub fn csrf_for_logout(headers: &HeaderMap) -> Result<String, StatusCode> {
    let raw = session_cookie(headers)?;
    Ok(token_digest(&format!("logout:{raw}")))
}

pub fn csrf_for_create_room(headers: &HeaderMap) -> Result<String, StatusCode> {
    let raw = session_cookie(headers)?;
    Ok(token_digest(&format!("create-room:{raw}")))
}

// 核對 Cookie 解析與兩個 CSRF 呼叫者使用相同憑證契約。
#[cfg(test)]
mod tests {
    use crate::sso::sso2001::api_router::session::*;
    #[test]
    fn cookie_parser_and_both_csrf_callers_keep_the_same_contract() {
        let mut headers = HeaderMap::new();
        assert_eq!(session_cookie(&headers), Err(StatusCode::UNAUTHORIZED));
        headers.insert(header::COOKIE, "chat_session=bad".parse().unwrap());
        assert_eq!(session_cookie(&headers), Err(StatusCode::UNAUTHORIZED));
        let raw = "b".repeat(64);
        headers.insert(
            header::COOKIE,
            format!("x=1; chat_session={raw}").parse().unwrap(),
        );
        assert_eq!(session_cookie(&headers).unwrap(), raw);
        assert_eq!(
            csrf_for_logout(&headers).unwrap(),
            token_digest(&format!("logout:{raw}"))
        );
        assert_eq!(
            csrf_for_create_room(&headers).unwrap(),
            token_digest(&format!("create-room:{raw}"))
        );
    }

    #[tokio::test]
    async fn session_adapter_obeys_revocation_and_account_state() {
        let db = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::raw_sql(include_str!(
            "../../../../migrations/20261018073931_create_auth_user.sql"
        ))
        .execute(&db)
        .await
        .unwrap();
        sqlx::raw_sql(include_str!(
            "../../../../migrations/20261020152737_mbr_sessions.sql"
        ))
        .execute(&db)
        .await
        .unwrap();
        sqlx::query("INSERT INTO mbr_user
            (id,user_acnt,user_pd,user_email,user_name,user_status,is_init_pd,created_at,updated_at)
            VALUES('member-27','learner','hash','lesson@example.invalid','Learner','active',FALSE,CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)")
            .execute(&db).await.unwrap();
        let raw = "a".repeat(64);
        sqlx::query(
            "INSERT INTO mbr_session(id,mbr_user_id,token_hash,expires_at)
            VALUES('session-27','member-27',?1,unixepoch()+60)",
        )
        .bind(token_digest(&raw))
        .execute(&db)
        .await
        .unwrap();
        let mut headers = HeaderMap::new();
        headers.insert(
            header::COOKIE,
            format!("other=0; chat_session={raw}").parse().unwrap(),
        );
        assert_eq!(active_member(&db, &headers).await.unwrap(), "member-27");
        assert_eq!(
            csrf_for_logout(&headers).unwrap(),
            token_digest(&format!("logout:{raw}"))
        );
        sqlx::query("UPDATE mbr_user SET user_status='disabled' WHERE id='member-27'")
            .execute(&db)
            .await
            .unwrap();
        assert_eq!(
            active_member(&db, &headers).await.unwrap_err(),
            StatusCode::UNAUTHORIZED
        );
        sqlx::query("UPDATE mbr_user SET user_status='active' WHERE id='member-27'")
            .execute(&db)
            .await
            .unwrap();
        sqlx::query("DELETE FROM mbr_session WHERE id='session-27'")
            .execute(&db)
            .await
            .unwrap();
        assert_eq!(
            active_member(&db, &headers).await.unwrap_err(),
            StatusCode::UNAUTHORIZED
        );
    }
}
