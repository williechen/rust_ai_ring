use crate::sam::sam1001::web_ui::navigation::{Navigation, NavigationPage};
use leptos::prelude::*;

pub(super) fn roles(rows: Vec<(String, String, i64)>, pages: Vec<NavigationPage>) -> String {
    let html = view! {
        <html lang="zh-Hant"><head><meta charset="utf-8"/><title>"角色管理"</title></head>
        <body><main><h1>"角色管理"</h1>
            <Navigation pages=pages />
            <table><thead><tr><th scope="col">"角色"</th><th scope="col">"狀態"</th><th scope="col">"人數"</th></tr></thead>
            <tbody>{rows.into_iter().map(|(name,status,count)| view! {
                <tr><td>{name}</td><td>{status}</td><td>{count}</td></tr>
            }).collect_view()}</tbody></table>
        </main></body></html>
    }.to_html();
    format!("<!doctype html>{html}")
}
