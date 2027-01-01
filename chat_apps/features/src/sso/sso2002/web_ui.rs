//! SSO2002 本人改密頁面。
use crate::common::ui::member_document::MemberDocument;
use leptos::prelude::*;

/// 呈現改密表單；首次登入時標示必須修改。
pub fn render_password(csrf: String, initial: bool) -> String {
    let title = if initial {
        "首次登入須修改本人密碼"
    } else {
        "修改本人密碼"
    };
    format!(
        "<!doctype html>{}",
        view! { <MemberDocument title>
            <form class="account-form" method="post" action="/sso/sso2002/rat/update-password">
                <input type="hidden" name="csrf" value=csrf/>
                <label for="self-current-password">"目前密碼"</label>
                <input id="self-current-password"
                    type="password"
                    name="current_password"
                    autocomplete="current-password"
                    required
                    maxlength="128"/>
                <label for="self-new-password">"新密碼"</label>
                <input id="self-new-password"
                    type="password"
                    name="new_password"
                    autocomplete="new-password"
                    required
                    minlength="8"
                    maxlength="128"/>
                <label for="self-confirm-password">"確認新密碼"</label>
                <input id="self-confirm-password"
                    type="password"
                    name="confirm_password"
                    autocomplete="new-password"
                    required
                    minlength="8"
                    maxlength="128"/>
                <button type="submit">"修改本人密碼"</button>
            </form><a href="/mbr/mbr2002/index">"個人管理"</a>
        </MemberDocument> }
        .to_html()
    )
}
