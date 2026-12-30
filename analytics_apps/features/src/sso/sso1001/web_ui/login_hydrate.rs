use leptos::prelude::*;

#[component]
pub fn LoginBody(username: String, message: String, next: String) -> impl IntoView {
    view! {
        <main class="analytics-auth">
            <h1>"Analytics 帳密登入"</h1>
            <p id="analytics-login-feedback" role="alert">{message}</p>
            <form method="post" action="/sso/sso1001/rat/create-session">
                <input id="analytics-login-next" type="hidden" name="next" value=next/>
                <div>
                    <label for="analytics-username">"帳號"</label>
                    <input id="analytics-username" name="username" value=username
                        autocomplete="username" required/>
                </div>
                <div>
                    <label for="analytics-password">"密碼"</label>
                    <input id="analytics-password" name="password"
                        type="password"
                        autocomplete="current-password" required/>
                    <button id="analytics-password-visibility" type="button"
                        on:click=move |_| {
                            #[cfg(target_arch = "wasm32")]
                            toggle_password_visibility();
                        }>
                        "顯示密碼"
                    </button>
                </div>
                <button type="submit">"登入"</button>
            </form>
        </main>
    }
}

#[cfg(target_arch = "wasm32")]
fn toggle_password_visibility() {
    use wasm_bindgen::JsCast;

    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return;
    };
    let Some(input) = document
        .get_element_by_id("analytics-password")
        .and_then(|element| element.dyn_into::<web_sys::HtmlInputElement>().ok())
    else {
        return;
    };
    let visible = input.type_() == "password";
    input.set_type(if visible { "text" } else { "password" });
    if let Some(button) = document.get_element_by_id("analytics-password-visibility") {
        button.set_text_content(Some(if visible {
            "隱藏密碼"
        } else {
            "顯示密碼"
        }));
    }
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn hydrate() {
    use wasm_bindgen::JsCast;

    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return;
    };
    let input_value = |id| {
        document
            .get_element_by_id(id)
            .and_then(|element| element.dyn_into::<web_sys::HtmlInputElement>().ok())
            .map(|input| input.value())
            .unwrap_or_default()
    };
    let username = input_value("analytics-username");
    let next = input_value("analytics-login-next");
    let message = document
        .get_element_by_id("analytics-login-feedback")
        .and_then(|element| element.text_content())
        .unwrap_or_default();
    leptos::mount::hydrate_body(move || view! { <LoginBody username message next/> });
}
