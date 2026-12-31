use super::api_dto::ChangeInput;
use super::{
    api_service,
    sql_mapper::{Lookup, PasswordOutcome},
    sql_service::SqlitePassword,
    web_ui,
};
use crate::common::admin_web::{self, AdminPolicy};
use axum::{
    Form, Router,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::Response,
    routing::post,
};

#[derive(Clone)]
pub(super) struct PasswordRouteState(AdminPolicy, sqlx::SqlitePool);

pub(crate) fn routes(pool: sqlx::SqlitePool, policy: AdminPolicy) -> Router {
    super::web_router::routes()
        .route("/rat/update-password", post(change))
        .with_state(PasswordRouteState(policy, pool))
}

pub(super) async fn form(
    State(PasswordRouteState(policy, pool)): State<PasswordRouteState>,
    headers: HeaderMap,
) -> Response {
    let Some(raw) = admin_web::token(&headers) else {
        return admin_web::redirect("/sso/sso1001/index");
    };
    match api_service::visit(&SqlitePassword(pool), &raw, policy.idle_seconds).await {
        Ok(Lookup::Ready(seconds)) => {
            let mut res = web_ui::form(&raw);
            policy.set_cookie(&mut res, &raw, seconds);
            res
        }
        Ok(Lookup::SignedOut) => admin_web::redirect("/sso/sso1001/index"),
        Ok(Lookup::Forbidden) => admin_web::notice(StatusCode::FORBIDDEN, "無權變更管理密碼"),
        Err(_) => admin_web::notice(StatusCode::SERVICE_UNAVAILABLE, "無法讀取管理密碼頁"),
    }
}

async fn change(
    State(PasswordRouteState(policy, pool)): State<PasswordRouteState>,
    headers: HeaderMap,
    Form(input): Form<ChangeInput>,
) -> Response {
    if !policy.trusted_origin(&headers) {
        return admin_web::notice(StatusCode::FORBIDDEN, "無法確認變更來源");
    }
    let Some(raw) = admin_web::token(&headers) else {
        return admin_web::redirect("/sso/sso1001/index");
    };
    if !admin_web::csrf_valid(&admin_web::csrf("password", &raw), &input.csrf) {
        return admin_web::notice(StatusCode::FORBIDDEN, "無法確認變更要求");
    }
    match api_service::change(
        &SqlitePassword(pool),
        &raw,
        &input.current_password,
        &input.new_password,
        &input.confirm_password,
        &input.email,
    )
    .await
    {
        Ok(PasswordOutcome::Changed) => {
            let mut res = admin_web::redirect("/sso/sso1001/index");
            policy.set_cookie(&mut res, "", 0);
            res
        }
        Ok(PasswordOutcome::SignedOut) => admin_web::redirect("/sso/sso1001/index"),
        Ok(PasswordOutcome::Forbidden) => {
            admin_web::notice(StatusCode::FORBIDDEN, "無權變更管理密碼")
        }
        Ok(PasswordOutcome::Invalid) => web_ui::rejected("請確認目前密碼、新密碼及 Email 格式"),
        Ok(PasswordOutcome::EmailTaken) => web_ui::rejected("此 Email 已由其他管理帳號使用"),
        Err(_) => admin_web::notice(StatusCode::SERVICE_UNAVAILABLE, "未能儲存管理密碼"),
    }
}
