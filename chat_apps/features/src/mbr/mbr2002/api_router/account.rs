//! MBR2002 會員本人管理入口頁；身分只來自已驗證的會員工作階段。
use std::sync::Arc;

use async_trait::async_trait;
use axum::Router;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::http::StatusCode;
use axum::response::Html;
use axum::routing::get;
use sqlx::SqlitePool;

use super::profile::{PROFILE, allowed, initial};
use crate::common::member_access::{AccessError, CREATE_ROOM_ACTION, PASSWORD_ACTION};
use crate::common::web::account_page::{AccountDraft, AccountPage};
use crate::common::web::member_identity::MemberIdentity;
use crate::common::web::member_request::csrf;

/// 以會員資料與房間分類組成本人入口頁；身分介面由組裝入口注入。
#[derive(Clone)]
pub struct MemberAccountPage {
    pub pool: SqlitePool,
    pub identity: Arc<dyn MemberIdentity>,
}

/// MBR2002 本人管理入口頁路由。
pub fn routes(pool: SqlitePool, identity: Arc<dyn MemberIdentity>) -> Router {
    Router::new()
        .route("/index", get(account))
        .with_state(MemberAccountPage { identity, pool })
}

async fn account(
    State(page): State<MemberAccountPage>,
    headers: HeaderMap,
) -> Result<Html<String>, StatusCode> {
    let user = page
        .identity
        .active_member(&headers)
        .await
        .map_err(AccessError::http_status)?;
    if initial(&page.pool, &user).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    page.page(
        &headers,
        AccountDraft {
            message: String::new(),
            name: String::new(),
            room_id: None,
            category: "default-category".into(),
        },
    )
    .await
}

#[async_trait]
impl AccountPage for MemberAccountPage {
    async fn page(
        &self,
        headers: &HeaderMap,
        draft: AccountDraft,
    ) -> Result<Html<String>, StatusCode> {
        let Html(html) = self.draft_page(headers, draft).await?;
        account_markup(&self.pool, self.identity.as_ref(), headers, html)
            .await
            .map(Html)
    }

    async fn draft_page(
        &self,
        headers: &HeaderMap,
        draft: AccountDraft,
    ) -> Result<Html<String>, StatusCode> {
        let logout_csrf = csrf(self.identity.as_ref(), headers, "logout")?;
        let create_csrf = csrf(self.identity.as_ref(), headers, "create-room")?;
        let categories = crate::common::room_categories::list(&self.pool)
            .await
            .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
        Ok(Html(
            crate::mbr::mbr2002::web_ui::implementation::render_account_categories(
                logout_csrf,
                create_csrf,
                draft.message,
                draft.name,
                draft.room_id,
                categories,
                draft.category,
            ),
        ))
    }
}

/// 依本人權限移除建房表單，並附上可用的本人操作連結。
async fn account_markup(
    pool: &SqlitePool,
    identity: &dyn MemberIdentity,
    headers: &HeaderMap,
    mut html: String,
) -> Result<String, StatusCode> {
    let user = identity
        .active_member(headers)
        .await
        .map_err(AccessError::http_status)?;
    let initial = initial(pool, &user).await?;
    if !allowed(pool, &user, CREATE_ROOM_ACTION).await? || initial {
        if let Some(start) =
            html.find("<form method=\"post\" action=\"/rom/rom2001/rat/create-room\"")
        {
            if let Some(end) = html[start..].find("</form>") {
                html.replace_range(start..start + end + 7, "");
            }
        }
    }
    let mut links = String::new();
    if !initial {
        links.push_str("<a href=\"/rom/rom2001/owned-rooms\">我管理的房間</a>");
    }
    for (action, path, label) in [
        (PROFILE, "/mbr/mbr2002/profile", "修改本人資料"),
        (PASSWORD_ACTION, "/sso/sso2002/index", "修改本人密碼"),
    ] {
        if allowed(pool, &user, action).await? && (!initial || action == PASSWORD_ACTION) {
            links.push_str(&format!("<a href=\"{path}\">{label}</a>"));
        }
    }
    Ok(html.replacen("</main>", &format!("{links}</main>"), 1))
}
