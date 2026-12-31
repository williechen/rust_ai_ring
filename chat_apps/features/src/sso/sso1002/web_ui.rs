use crate::common::admin_web;
use axum::{http::StatusCode, response::Response};
use leptos::prelude::*;

pub(super) fn form(raw: &str) -> Response {
    admin_web::page(
        StatusCode::OK,
        "變更管理密碼",
        view! {
            <p>"首次登入須變更密碼並設定唯一 Email，成功後請重新登入。"</p>
            <form method="post" action="/sso/sso1002/rat/update-password">
                <input type="hidden" name="csrf" value=admin_web::csrf("password",raw)/>
                <label for="admin-current-password">"目前密碼"</label>
                <input required type="password" autocomplete="current-password" id="admin-current-password" name="current_password"/>
                <label for="admin-new-password">"新密碼"</label>
                <input required type="password" autocomplete="new-password" id="admin-new-password" name="new_password"/>
                <label for="admin-confirm-password">"確認新密碼"</label>
                <input required type="password" autocomplete="new-password" id="admin-confirm-password" name="confirm_password"/>
                <label for="admin-email">"Email"</label>
                <input required type="email" autocomplete="email" id="admin-email" name="email"/>
                <button type="submit">"儲存並重新登入"</button>
            </form>
            {admin_web::logout_form(raw)}
        },
    )
}

pub(super) fn rejected(title: &'static str) -> Response {
    admin_web::page(
        StatusCode::UNPROCESSABLE_ENTITY,
        title,
        view! { <a href="/sso/sso1002/index">"返回管理密碼頁"</a> },
    )
}
