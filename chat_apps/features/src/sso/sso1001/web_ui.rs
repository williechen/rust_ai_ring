use crate::common::admin_web;
use axum::{http::StatusCode, response::Response};
use leptos::prelude::*;

pub(super) fn signin(status: StatusCode, account: String, notice: &'static str) -> Response {
    admin_web::page(
        status,
        "管理登入",
        view! {
            <p role="status">{notice}</p>
            <form method="post" action="/sso/sso1001/rat/create-session">
              <label for="admin-account">"管理帳號"</label>
              <input id="admin-account" name="account" autocomplete="username" required value=account/>
              <label for="admin-secret">"密碼"</label>
              <input id="admin-secret" type="password" name="password" autocomplete="current-password" required/>
              <button type="submit">"登入"</button>
            </form>
              <a href="/rdi/rdi2001/index" rel="external">"回聊天室"</a>
        },
    )
}
