//! Analytics 產品 HTTP 組裝狀態；由產品入口建立後注入各功能 Router。
use std::sync::Arc;

use sqlx::PgPool;

use crate::common::access::{AdminSessions, Permissions};
use crate::evi::evi1001::api_service::IngestTokens;

/// 產品共用的連線池、EVI1001 機器憑證及注入的 Session／核權介面，只負責接線。
#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub tokens: Arc<IngestTokens>,
    pub(crate) sessions: Arc<dyn AdminSessions>,
    pub(crate) permissions: Arc<dyn Permissions>,
}

impl AppState {
    /// 組裝 SSO1001 Session 與 ACL1001 核權實作，功能只經介面使用。
    pub fn new(pool: PgPool, tokens: Arc<IngestTokens>) -> Self {
        Self {
            sessions: Arc::new(crate::sso::sso1001::api_router::access::SessionAccess {
                pool: pool.clone(),
            }),
            permissions: Arc::new(
                crate::acl::acl1001::sql_service::permissions::PgPermissions { pool: pool.clone() },
            ),
            pool,
            tokens,
        }
    }
}
