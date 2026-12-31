use super::api_dto::{LoginInput, LogoutInput};
use super::{
    api_service::{self, LoginOutcome},
    sql_service::SqliteAdminAuth,
    web_ui,
};
use crate::common::admin_web::{self, AdminPolicy};
use axum::{
    Form, Router,
    extract::State,
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::Response,
    routing::post,
};

#[derive(Clone)]
pub(super) struct AdminRouteState(AdminPolicy, sqlx::SqlitePool);

pub(crate) fn routes(pool: sqlx::SqlitePool, policy: AdminPolicy) -> Router {
    super::web_router::routes()
        .route("/rat/create-session", post(signin))
        .route("/rat/delete-session", post(signout))
        .with_state(AdminRouteState(policy, pool))
}

pub(super) async fn form() -> Response {
    web_ui::signin(StatusCode::OK, String::new(), "請使用管理帳號")
}

async fn signin(
    State(AdminRouteState(policy, pool)): State<AdminRouteState>,
    headers: HeaderMap,
    Form(input): Form<LoginInput>,
) -> Response {
    if !policy.trusted_origin(&headers) {
        return admin_web::notice(StatusCode::FORBIDDEN, "無法確認登入來源");
    }
    match api_service::login(
        &SqliteAdminAuth(pool),
        &input.account,
        &input.password,
        policy.idle_seconds,
    )
    .await
    {
        Ok(LoginOutcome::Accepted { token, restricted }) => {
            let mut res = admin_web::redirect(if restricted {
                "/sso/sso1002/index"
            } else {
                "/mbr/mbr1001/index"
            });
            policy.set_cookie(&mut res, &token, policy.idle_seconds);
            res
        }
        Ok(LoginOutcome::Denied) => web_ui::signin(
            StatusCode::UNAUTHORIZED,
            input.account,
            "管理帳號或密碼不正確",
        ),
        Ok(LoginOutcome::Waiting(wait)) => {
            let mut res = web_ui::signin(
                StatusCode::TOO_MANY_REQUESTS,
                input.account,
                "登入等待中，請稍後重試",
            );
            res.headers_mut().insert(
                header::RETRY_AFTER,
                HeaderValue::from_str(&wait).expect("等待秒數使用十進位字串"),
            );
            res
        }
        Err(_) => admin_web::notice(StatusCode::SERVICE_UNAVAILABLE, "目前無法登入管理後台"),
    }
}

async fn signout(
    State(AdminRouteState(policy, pool)): State<AdminRouteState>,
    headers: HeaderMap,
    Form(input): Form<LogoutInput>,
) -> Response {
    if !policy.trusted_origin(&headers) {
        return admin_web::notice(StatusCode::FORBIDDEN, "無法確認登出來源");
    }
    let Some(raw) = admin_web::token(&headers) else {
        return admin_web::redirect("/sso/sso1001/index");
    };
    if !admin_web::csrf_valid(&admin_web::csrf("logout", &raw), &input.csrf) {
        return admin_web::notice(StatusCode::FORBIDDEN, "無法確認管理登出要求");
    }
    if api_service::logout(&SqliteAdminAuth(pool), &raw)
        .await
        .is_err()
    {
        return admin_web::notice(StatusCode::SERVICE_UNAVAILABLE, "管理工作階段未能撤銷");
    }
    let mut res = admin_web::redirect("/sso/sso1001/index");
    policy.set_cookie(&mut res, "", 0);
    res
}
