use leptos::prelude::*;

pub(crate) fn render(rows: Vec<(String, String)>) -> String {
    let empty = rows.is_empty();
    format!("<!doctype html>{}",view!{
        <html lang="zh-Hant"><head><meta charset="utf-8"/><title>"我管理的房間"</title></head><body><main>
         <h1>"我管理的房間"</h1><a href="/mbr/mbr2002/page">"返回個人管理"</a>
        {empty.then(||view!{<p role="status">"目前沒有已登記房主的房間。"</p>})}
        <ul>{rows.into_iter().map(|(id,name)|view!{<li><a href=format!("/msg/msg2001/page/{id}")>{name}</a></li>}).collect_view()}</ul>
        </main></body></html>
    }.to_html())
}
