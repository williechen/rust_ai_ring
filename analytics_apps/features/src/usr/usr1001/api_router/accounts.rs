use crate::common::access::OperationError;
use crate::common::access::renewed;
use crate::common::access::session;
use crate::common::web::management::ManagementShell;
use crate::config::state::AppState;
use crate::usr::usr1001::api_service::implementation::{Actor, SourceChanges, SourceChoice};
use crate::usr::usr1001::sql_service::access::PgViewerAccess;
use crate::usr::usr1001::sql_service::accounts::NewViewerAccount;

use argon2::Argon2;
use argon2::PasswordHasher;
use axum::Form;
use axum::extract::Path;
use axum::extract::Query;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::http::StatusCode;
use axum::http::header;
use axum::response::Html;
use axum::response::Redirect;
use axum::response::Response;
use leptos::prelude::*;
use shared::auth::token_digest as digest;

async fn account_manager(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<(String, String, i64), StatusCode> {
    let (restricted, raw, seconds) = session(state, headers).await?;
    if restricted {
        return Err(StatusCode::FORBIDDEN);
    }
    // 頁面與操作權限依存取控制清單判斷，包含使用者個別新增的授權。
    // 正式頁面權限中介層也會驗證同一項能力。
    let actor =
        crate::usr::usr1001::sql_service::directory::session_actor(&state.pool, &digest(&raw))
            .await
            .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    Ok((actor.ok_or(StatusCode::UNAUTHORIZED)?, raw, seconds))
}

#[derive(Default, serde::Deserialize)]
pub(crate) struct Notice {
    created: Option<String>,
    disabled: Option<String>,
    updated: Option<String>,
    q: Option<String>,
}

pub(crate) async fn page(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<Notice>,
) -> Result<Response, StatusCode> {
    let (_, raw, seconds) = account_manager(&state, &headers).await?;
    let search = query.q.as_deref().unwrap_or("").trim().to_string();
    if search.len() > 200 || search.chars().count() > 80 || search.chars().any(char::is_control) {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let csrf = digest(&format!("create-account:{raw}"));
    let message = if query.created.as_deref() == Some("1") {
        "已建立唯讀帳號；請安全交付初始密碼，首次登入須改密碼。"
    } else if query.disabled.as_deref() == Some("1") {
        "已停用檢視者，既有登入工作階段已撤銷。"
    } else if query.updated.as_deref() == Some("1") {
        "已儲存來源權限；既有Session下次查詢立即重新核權。"
    } else {
        ""
    };

    let can_delete = state
        .permissions
        .allowed(
            &raw,
            "/usr/usr1001/index",
            crate::common::access::Crud::Delete,
        )
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;

    let can_update = state
        .permissions
        .allowed(
            &raw,
            "/usr/usr1001/index",
            crate::common::access::Crud::Update,
        )
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;

    let can_read = state
        .permissions
        .allowed(
            &raw,
            "/usr/usr1001/index",
            crate::common::access::Crud::Read,
        )
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;

    let viewers: Vec<(String, String, String, String)> = if can_delete || can_update || can_read {
        crate::usr::usr1001::sql_service::directory::active_viewers(&state.pool, &search)
            .await
            .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?
    } else {
        Vec::new()
    };

    let viewers_count = viewers.len();
    let search_empty = search.is_empty();
    let viewer_forms = viewers
        .into_iter()
        .map(|(id, username, chat, pet)| {
            let delete_action = format!("/usr/usr1001/rat/update-account-status/{id}");
            let delete_token = digest(&format!("disable-account:{raw}:{id}"));
            let update_action = format!("/usr/usr1001/rat/update-source-permission/{id}");
            let update_token = digest(&format!("update-sources:{raw}:{id}"));

            let delete_form = can_delete.then(|| {
                view! {
                <form method="post"
                    action=delete_action>
                    <input type="hidden"
                        name="csrf"
                        value=delete_token/>
                    <button type="submit">"停用帳號"</button>
                </form> }
            });

            let update_form = can_update.then(|| {
                view! {
                    <form method="post"
                        action=update_action>
                        <input type="hidden"
                            name="csrf"
                            value=update_token/>
                        <label>"Chat來源"
                            <select name="chat">
                                <option value="inherit"
                                    selected=chat=="inherit">"沿用角色"</option>
                                <option value="allow"
                                    selected=chat=="allow">"個人允許"</option>
                                <option value="deny"
                                    selected=chat=="deny">"個人拒絕"</option>
                            </select>
                        </label>
                        <label>"Pet來源"
                            <select name="pet">
                                <option value="inherit"
                                    selected=pet=="inherit">"沿用角色"</option>
                                <option value="allow"
                                    selected=pet=="allow">"個人允許"</option>
                                <option value="deny"
                                    selected=pet=="deny">"個人拒絕"</option>
                            </select>
                        </label>
                        <button type="submit">"儲存來源權限"</button>
                    </form>
                }
            });
            let detail = can_read.then(|| {
                view! {
                     <form method="get" action="/usr/usr1001/viewer-detail">
                        <input type="hidden" name="id" value=id/>
                        <button type="submit">"檢視者詳情"</button>
                    </form>
                }
            });
            view! { <li><span>{username}</span>{detail}{update_form}{delete_form}</li> }
        })
        .collect_view();

    let can_create = state
        .permissions
        .allowed(
            &raw,
            "/usr/usr1001/index",
            crate::common::access::Crud::Create,
        )
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    let pages = state.permissions.pages(&raw).await?;
    let logout_csrf = digest(&format!("logout:{raw}"));
    let html = view! {
        <html lang="zh-Hant">
            <head>
                <meta charset="utf-8"/>
                <meta name="viewport" content="width=device-width, initial-scale=1"/>
                <title>"新增唯讀帳號"</title>
                <style data-project-style="analytics">{include_str!("../../../../assets/server/css/dashboard.css")}</style>
            </head>
            <body>
                <ManagementShell pages logout_csrf>
                    <h1>"新增唯讀帳號"</h1>
                    <p role="status">{message}</p>
                    {if can_create {
                        view! {
                       <form method="post" action="/usr/usr1001/rat/create-account">
                            <input type="hidden"
                                name="csrf"
                                value=csrf/>
                            <label>"帳號"
                                <input name="username"
                                    required minlength="3"
                                    maxlength="64"
                                    autocomplete="off"/>
                            </label>
                            <label>"初始密碼"
                                <input type="password"
                                    name="password"
                                    required minlength="8"
                                    maxlength="128"
                                    autocomplete="new-password"/>
                            </label>
                            <label>"Email"
                                <input type="email"
                                    name="email"
                                    required
                                    maxlength="254"/>
                            </label>
                            <label>
                                <input type="checkbox"
                                    name="chat"/>"可讀 Chat"
                            </label>
                            <label>
                                <input type="checkbox"
                                    name="pet"/>"可讀 Pet"
                            </label>
                            <button type="submit">"建立唯讀帳號"</button>
                        </form> }.into_any()
                    } else {
                        view! { <p>"沒有新增 action。"</p> }.into_any()
                    }}
                    <section>
                        <h2>"檢視者帳號"</h2>
                        <form method="get" action="/usr/usr1001/index">
                            <label>"搜尋帳號"
                                <input name="q" value=search maxlength="80"/>
                            </label>
                            <button type="submit">"搜尋"</button>
                            <a href="/usr/usr1001/index">"清除搜尋"</a>
                        </form>
                        {if !search_empty && viewers_count == 0 {
                            view! { <p>"沒有符合搜尋條件的檢視者。"</p> }.into_any()
                        } else {
                            view! { <span></span> }.into_any()
                        }}
                        <ul>{viewer_forms}</ul>
                    </section>
                </ManagementShell>
            </body>
        </html>
    }
    .to_html();

    Ok(renewed(&state, Html(html), &raw, seconds))
}

#[derive(serde::Deserialize)]
pub(crate) struct DisableViewer {
    csrf: String,
}

/// 組裝檢視者帳號儲存；寫入前由儲存層在同一交易重驗權限。
fn viewer_accounts(state: &AppState) -> PgViewerAccess {
    PgViewerAccess {
        pool: state.pool.clone(),
        permissions: state.permissions.clone(),
    }
}

/// 停用檢視者並撤銷其工作階段。
pub(crate) async fn disable(
    State(state): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Form(form): Form<DisableViewer>,
) -> Result<Response, StatusCode> {
    let (actor, raw, seconds) = account_manager(&state, &headers).await?;
    if actor == id
        || headers.get(header::ORIGIN).and_then(|h| h.to_str().ok())
            != Some("http://127.0.0.1:3100")
        || form.csrf != digest(&format!("disable-account:{raw}:{id}"))
    {
        return Err(StatusCode::FORBIDDEN);
    }
    viewer_accounts(&state)
        .disable(
            &Actor {
                id: actor,
                token_hash: digest(&raw),
            },
            &id,
        )
        .await
        .map_err(OperationError::http_status)?;
    Ok(renewed(
        &state,
        Redirect::to("/usr/usr1001/index?disabled=1"),
        &raw,
        seconds,
    ))
}

#[derive(serde::Deserialize)]
pub(crate) struct NewViewer {
    username: String,
    password: String,
    email: String,
    chat: Option<String>,
    pet: Option<String>,
    csrf: String,
}

pub(crate) async fn create(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<NewViewer>,
) -> Result<Response, StatusCode> {
    let (actor, raw, seconds) = account_manager(&state, &headers).await?;
    if headers.get(header::ORIGIN).and_then(|h| h.to_str().ok()) != Some("http://127.0.0.1:3100")
        || form.csrf != digest(&format!("create-account:{raw}"))
    {
        return Err(StatusCode::FORBIDDEN);
    }
    let result = create_inner(&state, &actor, &raw, seconds, form).await;
    if let Err(status) = &result {
        crate::common::audit::record(
            &state.pool,
            &actor,
            "uncreated",
            "create_viewer_rejected",
            status.as_str(),
        )
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    }
    result
}

async fn create_inner(
    state: &AppState,
    actor: &str,
    raw: &str,
    seconds: i64,
    form: NewViewer,
) -> Result<Response, StatusCode> {
    let username = form.username.trim().to_ascii_lowercase();
    let email = form.email.trim().to_ascii_lowercase();
    let parts: Vec<_> = email.split('@').collect();
    if !crate::usr::usr1001::api_service::rules::valid_viewer_username(&username)
        || !(8..=128).contains(&form.password.len())
        || email.len() > 254
        || !email.is_ascii()
        || email
            .bytes()
            .any(|b| b.is_ascii_whitespace() || b.is_ascii_control())
        || parts.len() != 2
        || parts[0].is_empty()
        || !parts[1].contains('.')
        || parts[1].starts_with('.')
        || parts[1].ends_with('.')
        || (form.chat.is_none() && form.pet.is_none())
        || form.chat.as_deref().is_some_and(|v| v != "on")
        || form.pet.as_deref().is_some_and(|v| v != "on")
    {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let encoded = tokio::task::spawn_blocking(move || {
        Argon2::default()
            .hash_password(form.password.as_bytes())
            .map(|h| h.to_string())
    })
    .await
    .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?
    .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    viewer_accounts(state)
        .create(
            &Actor {
                id: actor.to_owned(),
                token_hash: digest(raw),
            },
            NewViewerAccount {
                username,
                password_hash: encoded,
                email,
                chat: form.chat.is_some(),
                pet: form.pet.is_some(),
            },
        )
        .await
        .map_err(OperationError::http_status)?;
    Ok(renewed(
        &state,
        Redirect::to("/usr/usr1001/index?created=1"),
        &raw,
        seconds,
    ))
}

#[derive(serde::Deserialize)]
pub(crate) struct SourceForm {
    csrf: String,
    chat: String,
    pet: String,
}

pub(crate) async fn update_sources(
    State(state): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Form(form): Form<SourceForm>,
) -> Result<Response, StatusCode> {
    let (actor, raw, seconds) = account_manager(&state, &headers).await?;
    if headers.get(header::ORIGIN).and_then(|h| h.to_str().ok()) != Some("http://127.0.0.1:3100")
        || form.csrf != digest(&format!("update-sources:{raw}:{id}"))
    {
        return Err(StatusCode::FORBIDDEN);
    }
    let changes = SourceChanges {
        chat: SourceChoice::parse(&form.chat).map_err(OperationError::http_status)?,
        pet: SourceChoice::parse(&form.pet).map_err(OperationError::http_status)?,
    };
    crate::usr::usr1001::api_service::implementation::update_sources(
        &viewer_accounts(&state),
        &Actor {
            id: actor,
            token_hash: digest(&raw),
        },
        &id,
        changes,
    )
    .await
    .map_err(OperationError::http_status)?;
    Ok(renewed(
        &state,
        Redirect::to("/usr/usr1001/index?updated=1"),
        &raw,
        seconds,
    ))
}

#[derive(serde::Deserialize)]
pub(crate) struct ViewerId {
    id: String,
}

fn inspection_status(error: crate::usr::usr1001::api_dto::InspectionError) -> StatusCode {
    use crate::usr::usr1001::api_dto::InspectionError;
    match error {
        InspectionError::Forbidden => StatusCode::FORBIDDEN,
        InspectionError::NotFound => StatusCode::NOT_FOUND,
        InspectionError::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
    }
}

pub(crate) async fn viewer_detail(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(target): Query<ViewerId>,
) -> Result<Response, StatusCode> {
    let (_, raw, seconds) = account_manager(&state, &headers).await?;
    let viewer = crate::usr::usr1001::api_service::inspection::viewer_detail(
        &state.pool,
        &digest(&raw),
        &target.id,
    )
    .await
    .map_err(inspection_status)?;
    let pages = state.permissions.pages(&raw).await?;
    Ok(renewed(
        &state,
        Html(crate::usr::usr1001::web_ui::detail(
            viewer,
            pages,
            digest(&format!("logout:{raw}")),
        )),
        &raw,
        seconds,
    ))
}

pub(crate) async fn viewer_audit(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(target): Query<ViewerId>,
) -> Result<Response, StatusCode> {
    let (_, raw, seconds) = account_manager(&state, &headers).await?;
    let (viewer, rows) = crate::usr::usr1001::api_service::inspection::viewer_audit(
        &state.pool,
        &digest(&raw),
        &target.id,
    )
    .await
    .map_err(inspection_status)?;
    let pages = state.permissions.pages(&raw).await?;
    Ok(renewed(
        &state,
        Html(crate::usr::usr1001::web_ui::audit(
            viewer,
            rows,
            pages,
            digest(&format!("logout:{raw}")),
        )),
        &raw,
        seconds,
    ))
}

pub(crate) async fn viewer_report_access(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(target): Query<ViewerId>,
) -> Result<Response, StatusCode> {
    let (_, raw, seconds) = account_manager(&state, &headers).await?;
    let (viewer, rows) = crate::usr::usr1001::api_service::inspection::report_access(
        &state.pool,
        &digest(&raw),
        &target.id,
    )
    .await
    .map_err(inspection_status)?;
    let pages = state.permissions.pages(&raw).await?;
    Ok(renewed(
        &state,
        Html(crate::usr::usr1001::web_ui::report_access(
            viewer,
            rows,
            pages,
            digest(&format!("logout:{raw}")),
        )),
        &raw,
        seconds,
    ))
}

#[cfg(test)]
mod inspection_tests {
    use super::*;

    #[tokio::test]
    async fn usr1001_unit_001_viewer_detail_requires_human_session() {
        use crate::evi::evi1001::api_router::ingestion::IngestTokens;
        use axum::{body::Body, http::Request};
        use std::sync::Arc;
        use tower::ServiceExt;
        let pool = sqlx::postgres::PgPoolOptions::new()
            .connect_lazy("postgresql://fixture@127.0.0.1:1/unused")
            .unwrap();
        let tokens =
            Arc::new(IngestTokens::new("fixture-chat".into(), "fixture-pet".into()).unwrap());
        let app = crate::routes(
            AppState::new(pool, tokens),
            &leptos_config::LeptosOptions::builder()
                .output_name("rust_ai_analytics")
                .build(),
        );
        let request = Request::get("/usr/usr1001/viewer-detail?id=fixture")
            .header(header::AUTHORIZATION, "Bearer fixture-chat")
            .body(Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert!(!response.headers().contains_key(header::SET_COOKIE));
    }
}

#[cfg(test)]
mod audit_entry_tests {
    use super::*;

    #[tokio::test]
    async fn usr1001_unit_002_viewer_audit_requires_human_session() {
        use crate::evi::evi1001::api_router::ingestion::IngestTokens;
        use axum::{body::Body, http::Request};
        use std::sync::Arc;
        use tower::ServiceExt;
        let pool = sqlx::postgres::PgPoolOptions::new()
            .connect_lazy("postgresql://fixture@127.0.0.1:1/unused")
            .unwrap();
        let tokens =
            Arc::new(IngestTokens::new("fixture-chat".into(), "fixture-pet".into()).unwrap());
        let app = crate::routes(
            AppState::new(pool, tokens),
            &leptos_config::LeptosOptions::builder()
                .output_name("rust_ai_analytics")
                .build(),
        );
        let request = Request::get("/usr/usr1001/viewer-audit?id=fixture")
            .header(header::AUTHORIZATION, "Bearer fixture-chat")
            .body(Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert!(!response.headers().contains_key(header::SET_COOKIE));
    }
}

#[cfg(test)]
mod viewer_report_access_tests {
    use super::*;
    use crate::evi::evi1001::api_router::ingestion::IngestTokens;
    use axum::{body::Body, http::Request};
    use std::sync::Arc;
    use tower::ServiceExt;

    #[tokio::test]
    async fn usr1001_unit_003_viewer_report_access_requires_a_human_session() {
        let pool = sqlx::postgres::PgPoolOptions::new()
            .connect_lazy("postgresql://fixture@127.0.0.1:1/unused")
            .unwrap();
        let tokens =
            Arc::new(IngestTokens::new("fixture-chat".into(), "fixture-pet".into()).unwrap());
        let app = crate::routes(
            AppState::new(pool, tokens),
            &leptos_config::LeptosOptions::builder()
                .output_name("rust_ai_analytics")
                .build(),
        );
        let request = Request::get("/usr/usr1001/viewer-report-access?id=fixture")
            .header(header::AUTHORIZATION, "Bearer fixture-chat")
            .body(Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert!(!response.headers().contains_key(header::SET_COOKIE));
    }
}
