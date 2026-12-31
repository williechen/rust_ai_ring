//! 管理 SSR 的安全回應與工作階段 Cookie 邊界。
use axum::{
    http::{HeaderMap, HeaderValue, StatusCode, Uri, header},
    response::{Html, IntoResponse, Response},
};
use leptos::prelude::*;
use shared::auth::{cookie_token, token_digest};

const COOKIE: &str = "chat_admin_session";

#[derive(Clone)]
pub(crate) struct AdminPolicy {
    pub(crate) origin: String,
    pub(crate) secure: bool,
    pub(crate) idle_seconds: i64,
}

impl AdminPolicy {
    /// 僅本機開發來源可使用 HTTP；其他來源一律 HTTPS。設定無效時拒絕啟動。
    pub(crate) fn load() -> Result<Self, &'static str> {
        let origin =
            std::env::var("CHAT_ADMIN_ORIGIN").unwrap_or_else(|_| "http://127.0.0.1:3000".into());
        let uri: Uri = origin.parse().map_err(|_| "管理來源設定無效")?;
        let secure = uri.scheme_str() == Some("https");
        if uri.authority().is_none_or(|a| a.as_str().contains('@'))
            || uri.path_and_query().is_some_and(|p| p.as_str() != "/")
            || origin.ends_with('/')
            || (!secure && origin != "http://127.0.0.1:3000")
        {
            return Err("管理來源必須是 HTTPS Origin 或本機開發 Origin");
        }
        let idle_seconds = match std::env::var("CHAT_ADMIN_SESSION_IDLE_SECONDS") {
            Ok(s) => s.parse().map_err(|_| "管理閒置期限不是整數")?,
            Err(std::env::VarError::NotPresent) => 1800,
            Err(_) => return Err("管理閒置期限格式錯誤"),
        };
        if !(60..=86_400).contains(&idle_seconds) {
            return Err("管理閒置期限須為 60–86400 秒");
        }
        Ok(Self {
            origin,
            secure,
            idle_seconds,
        })
    }

    /// 僅允許單一且完全相同的可信 Origin。
    pub(crate) fn trusted_origin(&self, headers: &HeaderMap) -> bool {
        let mut origins = headers.get_all(header::ORIGIN).iter();
        origins.next().and_then(|h| h.to_str().ok()) == Some(self.origin.as_str())
            && origins.next().is_none()
    }

    pub(crate) fn set_cookie(&self, res: &mut Response, token: &str, seconds: i64) {
        let secure = if self.secure { "; Secure" } else { "" };
        let value =
            format!("{COOKIE}={token}; HttpOnly; SameSite=Lax; Path=/; Max-Age={seconds}{secure}");
        res.headers_mut().insert(
            header::SET_COOKIE,
            HeaderValue::from_str(&value).expect("Cookie 由伺服器構造"),
        );
    }
}

/// 其他 Cookie 可共存；管理 Cookie 名稱重複、畸形或缺少均不建立身分。
pub(crate) fn token(headers: &HeaderMap) -> Option<String> {
    let mut result = None;
    for field in headers.get_all(header::COOKIE).iter() {
        for part in field.to_str().ok()?.split(';').map(str::trim) {
            let (name, _) = part.split_once('=').unwrap_or((part, ""));
            if name.trim() != COOKIE {
                continue;
            }
            if result.is_some() || name != COOKIE {
                return None;
            }
            result = Some(cookie_token(part, COOKIE)?);
        }
    }
    result
}

/// 用操作名稱分隔管理 Session 的 CSRF 權杖。
pub(crate) fn csrf(action: &str, token: &str) -> String {
    token_digest(&format!("chat-admin:{action}:{token}"))
}

pub(crate) fn csrf_valid(expected: &str, provided: &str) -> bool {
    expected.len() == provided.len()
        && expected
            .bytes()
            .zip(provided.bytes())
            .fold(0u8, |diff, (a, b)| diff | (a ^ b))
            == 0
}

pub(crate) fn no_cache(mut res: Response) -> Response {
    res.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    res.headers_mut().insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("same-origin"),
    );
    res
}

pub(crate) fn redirect(path: &'static str) -> Response {
    no_cache((StatusCode::SEE_OTHER, [(header::LOCATION, path)]).into_response())
}

pub(crate) fn page(status: StatusCode, title: &'static str, content: impl IntoView) -> Response {
    let html = view! {
        <html lang="zh-Hant"><head><meta charset="utf-8"/><meta name="viewport" content="width=device-width, initial-scale=1"/><title>{title}</title></head>
        <body><main><h1>{title}</h1>{content}</main></body></html>
    }.to_html();
    no_cache((status, Html(format!("<!doctype html>{html}"))).into_response())
}

pub(crate) fn notice(status: StatusCode, title: &'static str) -> Response {
    page(
        status,
        title,
        view! { <a href="/sso/sso1001/index">"管理登入"</a> },
    )
}

pub(crate) fn logout_form(raw: &str) -> impl IntoView {
    view! {
         <form method="post" action="/sso/sso1001/rat/delete-session">
            <input type="hidden" name="csrf" value=csrf("logout",raw)/>
            <button type="submit">"管理端登出"</button>
        </form>
    }
}

/// 錯誤與表單解析拒絕也不允許快取。
pub(crate) async fn private_response(
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> Response {
    no_cache(next.run(request).await)
}
