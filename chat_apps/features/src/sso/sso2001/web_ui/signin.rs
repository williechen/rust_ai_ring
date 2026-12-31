use leptos::prelude::*;

#[component]
pub(crate) fn SignInForm(next: String, username: String, message: String) -> impl IntoView {
    view! {
        <section class="sign-in">
            <h2>"使用者登入"</h2>
            <p role="alert">{message}</p>
              <form method="post" action="/sso/sso2001/rat/create-session">
                <input type="hidden" name="next" value=next />
                <div>
                    <label for="login-username">"帳號"</label>
                    <input
                        id="login-username"
                        value=username
                        name="username"
                        type="text"
                        autocomplete="username"
                        required
                        maxlength="32"
                    />
                </div>
                <div>
                    <label for="login-password">"密碼"</label>
                    <input
                        id="login-password"
                        name="password"
                        type="password"
                        autocomplete="current-password"
                        required
                        maxlength="128"
                    />
                </div>
                <button type="submit">"登入"</button>
            </form>
            <p>
               <a href="/mbr/mbr2001/index" rel="external">"建立會員"</a>
            </p>
            <p>
                  <a href="/rdi/rdi2001/index" rel="external">"回房間清單"</a>
            </p>
        </section>
    }
}

/// 與正常入口共用表單；密碼沒有可回填的參數。
pub fn render_login_failure(username: String, next: String) -> String {
    render_result(username, next, "帳號或密碼不正確，請重新輸入。".to_owned())
}

pub fn render_login_wait(username: String, next: String, seconds: String, invalid: bool) -> String {
    let message = if invalid {
        format!("帳號或密碼不正確，尚須等待 {seconds} 秒後重試。")
    } else {
        format!("登入暫停，尚須等待 {seconds} 秒後重試。")
    };
    render_result(username, next, message)
}

fn render_result(username: String, next: String, message: String) -> String {
    format!(
        "<!doctype html>{}",
        view! {
            <html lang="zh-Hant"><head><meta charset="utf-8"/><meta name="viewport" content="width=device-width, initial-scale=1"/><title>"登入未完成"</title><style data-project-style="chat">{include_str!("../../../../assets/ui/css/chat.css")}</style></head>
             <body><main class="account-workspace"><SignInForm username next message/></main></body></html>
         }
         .to_html()
    )
}
