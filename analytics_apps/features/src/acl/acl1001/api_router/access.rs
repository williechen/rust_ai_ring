//! ACL1001 對共用核權介面的實作；由產品組裝位置注入。
use crate::common::access::{AccessFuture, AccessUnavailable, Crud, Permissions};
use crate::common::web::navigation::NavigationPage;
use axum::http::StatusCode;
use shared::auth::token_digest;
use sqlx::{PgPool, Postgres, Transaction};

use crate::acl::acl1001::sql_service::permissions;

/// 以 PostgreSQL 權限樹核對頁面與操作的 ACL1001 實作。
pub(crate) struct PermissionAccess {
    pub(crate) pool: PgPool,
}

impl Permissions for PermissionAccess {
    fn allowed<'a>(
        &'a self,
        raw: &'a str,
        path: &'a str,
        operation: Crud,
    ) -> AccessFuture<'a, Result<bool, AccessUnavailable>> {
        Box::pin(async move {
            permissions::allowed(&self.pool, &token_digest(raw), path, operation)
                .await
                .map_err(|_| AccessUnavailable)
        })
    }

    fn allowed_in<'a, 'c>(
        &'a self,
        tx: &'a mut Transaction<'c, Postgres>,
        token_hash: &'a str,
        path: &'a str,
        operation: Crud,
    ) -> AccessFuture<'a, Result<bool, AccessUnavailable>>
    where
        'c: 'a,
    {
        Box::pin(async move {
            permissions::allowed(&mut **tx, token_hash, path, operation)
                .await
                .map_err(|_| AccessUnavailable)
        })
    }

    fn pages<'a>(
        &'a self,
        raw: &'a str,
    ) -> AccessFuture<'a, Result<Vec<NavigationPage>, StatusCode>> {
        Box::pin(super::acl::pages_in(&self.pool, raw))
    }
}
