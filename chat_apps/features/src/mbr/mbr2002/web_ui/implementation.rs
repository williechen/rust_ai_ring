use leptos::prelude::*;

#[component]
fn AccountView(
    logout_csrf: String,
    create_csrf: String,
    message: String,
    name: String,
    room_id: Option<String>,
    categories: Vec<(String, String)>,
    selected_category: String,
) -> impl IntoView {
    let unknown_category = if categories
        .iter()
        .any(|(code, _)| code == &selected_category)
    {
        None
    } else {
        Some(selected_category.clone())
    };
    view! {
        <html lang="zh-Hant">
            <head>
                <meta charset="utf-8"/>
                <meta name="viewport" content="width=device-width, initial-scale=1"/>
                <title>"個人管理"</title>
                <style data-project-style="chat">{include_str!("../../../../assets/ui/css/chat.css")}</style>
            </head>
            <body>
                <main class="account-workspace">
                    <h1>"個人管理"</h1>
                    <p role="status">{message}</p>
                    {room_id.map(|id| view! {
                        <p>
                            <a href=format!("/msg/msg2001/room/{id}")>"進入剛建立的房間"</a>
                        </p>
                    })}
                     <form method="post" action="/rom/rom2001/rat/create-room">
                        <h2>"建立聊天室"</h2>
                        <input type="hidden" name="csrf" value=create_csrf/>
                        <label for="room-name">"聊天室名稱"</label>
                        <input id="room-name" name="name" value=name
                            required maxlength="200"/>
                        <label for="room-category">"聊天室分類"</label>
                        <select id="room-category" name="category">
                        {unknown_category.map(|code| view! {
                            <option value=code selected disabled>"原分類無效，請重新選擇"</option>
                        })}
                        {categories.into_iter().map(|(key, label)| {
                            let selected = key == selected_category;
                            view! { <option value=key selected=selected>{label}</option> }
                        }).collect_view()}
                        </select>
                        <button type="submit">"建立聊天室"</button>
                    </form>
                    <form method="post" action="/sso/sso2001/rat/delete-session">
                        <input type="hidden" name="csrf" value=logout_csrf/>
                        <button type="submit">"登出"</button>
                    </form>
                    <a href="/rdi/rdi2001/index">"回公開房間清單"</a>
                </main>
            </body>
        </html>
    }
}

pub fn render_account(
    logout_csrf: String,
    create_csrf: String,
    message: String,
    name: String,
    room_id: Option<String>,
) -> String {
    render_account_categories(
        logout_csrf,
        create_csrf,
        message,
        name,
        room_id,
        vec![("default-category".into(), "一般聊天室".into())],
        "default-category".into(),
    )
}

pub fn render_account_categories(
    logout_csrf: String,
    create_csrf: String,
    message: String,
    name: String,
    room_id: Option<String>,
    categories: Vec<(String, String)>,
    selected_category: String,
) -> String {
    format!(
        "<!doctype html>{}",
        view! {
            <AccountView logout_csrf create_csrf message name room_id categories selected_category/>
        }
        .to_html()
    )
}

#[component]
fn ProfileView(csrf: String, name: String, email: String, message: String) -> impl IntoView {
    view! {
        <html lang="zh-Hant">
            <head>
                <meta charset="utf-8"/>
                <meta name="viewport" content="width=device-width, initial-scale=1"/>
                <title>"修改本人資料"</title>
                <style data-project-style="chat">{include_str!("../../../../assets/ui/css/chat.css")}</style>
            </head>
            <body>
                 <main class="account-workspace">
                    <h1>"修改本人資料"</h1>
                     <p role="alert">{message}</p>
                    <form class="profile-form" method="post" action="/mbr/mbr2002/rat/update-profile">
                        <input type="hidden" name="csrf" value=csrf/>
                        <label for="profile-display-name">
                            "顯示名稱"
                            <input id="profile-display-name" name="display_name" value=name
                                required maxlength="32"/>
                        </label>
                        <label for="profile-email">
                            "Email"
                             <input id="profile-email" type="email" name="email" value=email
                                required maxlength="254"/>
                        </label>
                        <button type="submit">"儲存本人資料"</button>
                    </form>
                    <a href="/mbr/mbr2002/index">"取消並返回個人管理"</a>
                </main>
            </body>
        </html>
    }
}

/// 由 Leptos SSR 統一處理屬性跳脫，避免以字串拼接會員表單。
pub fn render_profile(csrf: String) -> String {
    render_profile_values(csrf, String::new(), String::new(), String::new())
}

pub fn render_profile_values(csrf: String, name: String, email: String, message: String) -> String {
    format!(
        "<!doctype html>{}",
        view! { <ProfileView csrf name email message/> }.to_html()
    )
}
