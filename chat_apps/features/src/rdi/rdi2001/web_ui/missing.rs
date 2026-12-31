use leptos::prelude::*;

/// 呈現不存在頁面的共用恢復入口。
///
/// # 回傳與限制
/// 回傳靜態提示與由使用者明確點選的聊天室清單連結。
/// 不接收請求網址、查詢字串或會員資料，因此不會在錯誤畫面回顯敏感內容。
#[component]
pub(crate) fn MissingPage() -> impl IntoView {
    view! { <section class="panel" aria-labelledby="missing-page-title">
        <h1 id="missing-page-title">"找不到頁面"</h1>
        <p>"這個網址沒有對應的頁面，請返回聊天室清單。"</p>
         <a href="/rdi/rdi2001/index" rel="external">"返回聊天室清單"</a>
    </section> }
}
