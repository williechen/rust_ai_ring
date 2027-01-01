//! SSO1001 對共用管理端 Session 介面的實作；由產品組裝位置注入。
use crate::common::access::{AccessFuture, AccessUnavailable, AdminSession, AdminSessions};
use crate::sso::sso1001::sql_service::session::revoke_after_password_change;
use crate::sso::sso1001::sql_service::settings;
use axum::http::HeaderMap;
use axum::http::StatusCode;
use axum::response::Response;
use sqlx::{PgPool, Postgres, Transaction};

/// 以 PostgreSQL Session 與政策設定核實管理端工作階段的 SSO1001 實作。
pub(crate) struct SessionAccess {
    pub(crate) pool: PgPool,
}

impl AdminSessions for SessionAccess {
    fn current<'a>(
        &'a self,
        headers: &'a HeaderMap,
    ) -> AccessFuture<'a, Result<AdminSession, StatusCode>> {
        Box::pin(async move {
            let (restricted, raw, seconds) =
                super::login::lookup_session(&self.pool, headers).await?;
            Ok(AdminSession {
                restricted,
                raw,
                seconds,
            })
        })
    }

    fn renew_cookie(&self, response: Response, raw: &str, seconds: i64) -> Response {
        super::login::renewed(response, raw, seconds)
    }

    fn password_login_page(&self) -> String {
        crate::sso::sso1001::web_ui::implementation::render_password_login_required()
    }

    fn idle_seconds(&self) -> AccessFuture<'_, Result<i64, AccessUnavailable>> {
        Box::pin(async move {
            settings::read(&self.pool)
                .await
                .map_err(|_| AccessUnavailable)
        })
    }

    fn valid_idle_seconds(&self, seconds: i64) -> bool {
        crate::sso::sso1001::api_service::policy::valid_idle_seconds(seconds)
    }

    fn set_idle_seconds_in<'a, 'c>(
        &'a self,
        tx: &'a mut Transaction<'c, Postgres>,
        seconds: i64,
    ) -> AccessFuture<'a, Result<(), AccessUnavailable>>
    where
        'c: 'a,
    {
        Box::pin(async move {
            settings::update(tx, seconds)
                .await
                .map(|_| ())
                .map_err(|_| AccessUnavailable)
        })
    }

    fn revoke_all_in<'a, 'c>(
        &'a self,
        tx: &'a mut Transaction<'c, Postgres>,
        user_id: &'a str,
    ) -> AccessFuture<'a, Result<(), AccessUnavailable>>
    where
        'c: 'a,
    {
        Box::pin(async move {
            revoke_after_password_change(tx, user_id)
                .await
                .map_err(|_| AccessUnavailable)
        })
    }
}
