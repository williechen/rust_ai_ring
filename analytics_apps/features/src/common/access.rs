//! 管理端 Session 與頁面／操作核權的跨功能介面。
//!
//! SSO1001 實作 Session、ACL1001 實作核權，由產品組裝位置注入 [`AppState`]；
//! 其他功能只依賴本介面，不匯入兩者的實作或 SQL。
use std::future::Future;
use std::pin::Pin;

use axum::http::HeaderMap;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::response::Response;
use sqlx::Postgres;
use sqlx::Transaction;

use crate::common::web::navigation::NavigationPage;
use crate::config::state::AppState;

/// 介面回傳的非同步結果，固定為可跨執行緒傳遞的盒裝 Future。
pub type AccessFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// 頁面或操作的權限種類，由伺服器依協定操作決定，呼叫者不得自訂權限名稱。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Crud {
    Create,
    Read,
    Update,
    Delete,
    /// 讀取他人登錄的來源；只供來源管理判定可見範圍。
    ReadAll,
}

impl Crud {
    /// 回傳權限資料表使用的操作鍵。
    pub fn key(self) -> &'static str {
        match self {
            Self::Create => "create",
            Self::Read => "read",
            Self::Update => "update",
            Self::Delete => "delete",
            Self::ReadAll => "read-all",
        }
    }
}

/// 權限資料暫時無法讀取；呼叫端統一映射為服務不可用。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AccessUnavailable;

/// 管理端變更操作的拒絕或失敗；由各功能的儲存層回傳，入口統一映射。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OperationError {
    Invalid,
    Unauthorized,
    Denied,
    NotFound,
    Conflict,
    Unavailable,
}

impl OperationError {
    /// 對應的 HTTP 狀態；資料庫失敗一律為服務不可用。
    pub(crate) fn http_status(self) -> StatusCode {
        match self {
            Self::Invalid => StatusCode::UNPROCESSABLE_ENTITY,
            Self::Unauthorized => StatusCode::UNAUTHORIZED,
            Self::Denied => StatusCode::FORBIDDEN,
            Self::NotFound => StatusCode::NOT_FOUND,
            Self::Conflict => StatusCode::CONFLICT,
            Self::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
        }
    }
}

impl From<sqlx::Error> for OperationError {
    /// 唯一鍵衝突回報重複，其餘資料庫錯誤不外露細節。
    fn from(error: sqlx::Error) -> Self {
        match error {
            sqlx::Error::Database(e) if e.is_unique_violation() => Self::Conflict,
            _ => Self::Unavailable,
        }
    }
}

impl From<AccessUnavailable> for OperationError {
    fn from(_: AccessUnavailable) -> Self {
        Self::Unavailable
    }
}

/// 已核實的管理端工作階段。
pub struct AdminSession {
    /// 受限 Session 或尚待首次改密時為真，只能進入改密流程。
    pub restricted: bool,
    /// 原始 Cookie 值，只供同一請求內續期與 CSRF 衍生使用。
    pub raw: String,
    /// 依目前政策計算的續期秒數。
    pub seconds: i64,
}

/// 由 SSO1001 實作的管理端 Session 介面。
pub trait AdminSessions: Send + Sync {
    /// 重新核對 Cookie、帳號狀態及密碼指紋；未登入回 401，資料庫失敗回 503。
    fn current<'a>(
        &'a self,
        headers: &'a HeaderMap,
    ) -> AccessFuture<'a, Result<AdminSession, StatusCode>>;

    /// 在已授權的回應附上續期 Cookie；拒絕的回應不得呼叫。
    fn renew_cookie(&self, response: Response, raw: &str, seconds: i64) -> Response;

    /// 未登入者開啟改密頁時的登入提示頁。
    fn password_login_page(&self) -> String;

    /// 讀取目前閒置秒數；缺少設定時視為服務不可用。
    fn idle_seconds(&self) -> AccessFuture<'_, Result<i64, AccessUnavailable>>;

    /// 閒置秒數是否在允許範圍內。
    fn valid_idle_seconds(&self, seconds: i64) -> bool;

    /// 在呼叫端已核權的交易內更新閒置秒數。
    fn set_idle_seconds_in<'a, 'c>(
        &'a self,
        tx: &'a mut Transaction<'c, Postgres>,
        seconds: i64,
    ) -> AccessFuture<'a, Result<(), AccessUnavailable>>
    where
        'c: 'a;

    /// 在改密交易內撤銷該帳號的等待狀態與所有工作階段。
    fn revoke_all_in<'a, 'c>(
        &'a self,
        tx: &'a mut Transaction<'c, Postgres>,
        user_id: &'a str,
    ) -> AccessFuture<'a, Result<(), AccessUnavailable>>
    where
        'c: 'a;
}

/// 由 ACL1001 實作的頁面／操作核權介面。
pub trait Permissions: Send + Sync {
    /// 核對工作階段在指定頁面是否具有該操作權限；個人拒絕優先。
    fn allowed<'a>(
        &'a self,
        raw: &'a str,
        path: &'a str,
        operation: Crud,
    ) -> AccessFuture<'a, Result<bool, AccessUnavailable>>;

    /// 在呼叫端的交易內重驗權限，以 Session 摘要識別，供寫入前核權使用。
    fn allowed_in<'a, 'c>(
        &'a self,
        tx: &'a mut Transaction<'c, Postgres>,
        token_hash: &'a str,
        path: &'a str,
        operation: Crud,
    ) -> AccessFuture<'a, Result<bool, AccessUnavailable>>
    where
        'c: 'a;

    /// 取得工作階段可見的導覽頁面；讀取失敗回 503。
    fn pages<'a>(
        &'a self,
        raw: &'a str,
    ) -> AccessFuture<'a, Result<Vec<NavigationPage>, StatusCode>>;
}

/// 由 ACL1001 判定檢視者報表的有效 Read；路徑不外露給呼叫功能。
#[derive(Clone, Copy)]
pub(crate) enum ReportRead {
    Summary,
    Chat,
    Pet,
}

/// 跨功能核權 Port。實作必須沿呼叫方同一交易快照查詢。
pub(crate) trait PermissionReadPort {
    async fn can_read_accounts(&mut self, token_hash: &str) -> Result<bool, ()>;

    async fn can_read_report(&mut self, viewer_id: &str, report: ReportRead) -> Result<bool, ()>;
}

/// 權限定義清單讀取成功的回應標記；Session 續期中介層據此續期。
#[derive(Clone)]
pub struct CatalogReadSucceeded;

/// 以注入的 Session 介面在已授權回應附上續期 Cookie。
pub fn renewed(state: &AppState, response: impl IntoResponse, raw: &str, seconds: i64) -> Response {
    state
        .sessions
        .renew_cookie(response.into_response(), raw, seconds)
}

/// 讀取目前管理端工作階段，回傳（受限、原始 Cookie、續期秒數）。
pub async fn session(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<(bool, String, i64), StatusCode> {
    let session = state.sessions.current(headers).await?;
    Ok((session.restricted, session.raw, session.seconds))
}
