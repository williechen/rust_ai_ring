use super::PAGE_PATH;
use super::api_dto::{Error, RegisterForm};
use super::{api_service, sql_service::PgSources, web_router, web_service};
use crate::common::access::{renewed, session};
use crate::config::authentication::auth::ORIGIN;
use crate::config::state::AppState;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::{Extension, Form, Router, routing::get};
use shared::auth::token_digest as digest;

pub(crate) fn routes(
    pool: sqlx::PgPool,
    permissions: std::sync::Arc<dyn crate::common::access::Permissions>,
) -> Router<AppState> {
    Router::new()
        .route("/index", get(list))
        .route("/rat/register-source", axum::routing::post(register))
        .route(
            "/list-source-registration-audit/{id}",
            get(registration_audit),
        )
        .layer(Extension(PgSources { pool, permissions }))
}

fn csrf(raw: &str) -> String {
    digest(&format!("register-source:{raw}"))
}

async fn list(
    State(state): State<AppState>,
    Extension(store): Extension<PgSources>,
    headers: HeaderMap,
) -> Response {
    let auth = match session(&state, &headers).await {
        Ok(auth) => auth,
        Err(status) => return status.into_response(),
    };
    let (_, raw, seconds) = auth;
    catalog(&state, &store, &raw, seconds, RegisterForm::default(), None).await
}

async fn registration_audit(
    State(state): State<AppState>,
    Extension(store): Extension<PgSources>,
    Path(id): Path<uuid::Uuid>,
    headers: HeaderMap,
) -> Response {
    let (_, raw, seconds) = match session(&state, &headers).await {
        Ok(auth) => auth,
        Err(status) => return status.into_response(),
    };
    let audit = match api_service::read_registration_audit(&store, &digest(&raw), id).await {
        Ok(audit) => audit,
        Err(error) => return status(&error).into_response(),
    };
    let pages = match state.permissions.pages(&raw).await {
        Ok(pages) => pages,
        Err(status) => return status.into_response(),
    };
    let html = Html(web_router::registration_audit(
        audit,
        pages,
        digest(&format!("logout:{raw}")),
    ));
    renewed(&state, html, &raw, seconds)
}

async fn register(
    State(state): State<AppState>,
    Extension(store): Extension<PgSources>,
    headers: HeaderMap,
    Form(form): Form<RegisterForm>,
) -> Response {
    let (_, raw, seconds) = match session(&state, &headers).await {
        Ok(auth) => auth,
        Err(status) => return status.into_response(),
    };
    let origins = headers.get_all(header::ORIGIN);
    let mut origins = origins.iter();
    if origins.next().and_then(|value| value.to_str().ok()) != Some(ORIGIN)
        || origins.next().is_some()
        || form.csrf != csrf(&raw)
    {
        return StatusCode::FORBIDDEN.into_response();
    }

    match api_service::create_source(&store, &digest(&raw), &form.display_name, &form.source_code)
        .await
    {
        // A refresh is a GET. The anchor is the committed UUID, not a success flag supplied by the browser.
        Ok((id, true)) => Redirect::to(&format!("{PAGE_PATH}#source-{id}")).into_response(),
        // An explicitly delegated Create grant does not disclose the list.
        Ok((_, false)) => (
            StatusCode::CREATED,
            Html(web_router::notice(
                "來源已登錄",
                "此來源仍未配對，沒有上報資格。",
                "/rpt/rpt1001/index",
            )),
        )
            .into_response(),
        Err(error @ (Error::Duplicate | Error::Invalid)) => {
            catalog(&state, &store, &raw, seconds, form, Some(error)).await
        }
        Err(error) => fail(error),
    }
}

async fn catalog(
    state: &AppState,
    store: &PgSources,
    raw: &str,
    seconds: i64,
    form: RegisterForm,
    error: Option<Error>,
) -> Response {
    let data = match api_service::list_sources(store, &digest(raw)).await {
        Ok(value) => value,
        Err(Error::Denied) if error.is_some() => return fail(error.unwrap()),
        Err(e) => return fail(e),
    };
    let pages = match state.permissions.pages(raw).await {
        Ok(value) => value,
        Err(e) => return e.into_response(),
    };
    let message = error.as_ref().map(description);
    let html = Html(web_router::catalog(
        web_service::page(data, csrf(raw), form, message),
        pages,
        digest(&format!("logout:{raw}")),
    ));
    if let Some(error) = error {
        (status(&error), html).into_response()
    } else {
        renewed(&state, html, raw, seconds)
    }
}

fn fail(error: Error) -> Response {
    let status = status(&error);
    match error {
        Error::Unauthorized | Error::Denied => status.into_response(),
        _ => (
            status,
            Html(web_router::notice(
                "來源登錄",
                description(&error),
                PAGE_PATH,
            )),
        )
            .into_response(),
    }
}

fn status(error: &Error) -> StatusCode {
    match error {
        Error::Unauthorized => StatusCode::UNAUTHORIZED,
        Error::Denied => StatusCode::FORBIDDEN,
        Error::Invalid => StatusCode::UNPROCESSABLE_ENTITY,
        Error::Duplicate => StatusCode::CONFLICT,
        Error::Missing => StatusCode::NOT_FOUND,
        Error::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
    }
}

fn description(error: &Error) -> &'static str {
    match error {
        Error::Invalid => {
            "名稱需 1～100 字；代碼需 1～64 字元，以英數開頭，只可含英數、底線及連字號。"
        }
        Error::Duplicate => "你的來源代碼已存在。請修改代碼後再登錄。",
        Error::Unavailable => "暫時無法取得結果。請先重讀來源清單，再決定是否重新登錄。",
        _ => "沒有來源操作權限。",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::evi::evi1001::api_router::ingestion::IngestTokens;
    use axum::{body::Body, http::Request};
    use std::sync::Arc;
    use tower::ServiceExt;

    /// 正式來源稽核路由對無人員工作階段的請求拒絕。
    #[tokio::test]
    async fn sdm1001_unit_001_registration_audit_requires_human_session() {
        let pool = sqlx::postgres::PgPoolOptions::new()
            .connect_lazy("postgresql://fixture@127.0.0.1:1/unused")
            .unwrap();
        let tokens =
            Arc::new(IngestTokens::new("fixture-chat".into(), "fixture-pet".into()).unwrap());
        let state = AppState::new(pool.clone(), tokens);
        let app = Router::new()
            .nest("/sdm", crate::sdm::routes(pool, state.permissions.clone()))
            .with_state(state);
        let request = Request::get(
            "/sdm/sdm1001/list-source-registration-audit/00000000-0000-0000-0000-000000000001",
        )
        .header(header::AUTHORIZATION, "Bearer fixture-chat")
        .body(Body::empty())
        .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert!(!response.headers().contains_key(header::SET_COOKIE));
    }
}
