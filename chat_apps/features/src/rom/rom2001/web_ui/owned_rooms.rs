use leptos::prelude::*;

pub(crate) fn render(rows: Vec<(String, String)>, query: &str) -> String {
    let empty = rows.is_empty();
    format!("<!doctype html>{}",view!{
        <html lang="zh-Hant"><head><meta charset="utf-8"/><title>"我管理的房間"</title></head><body><main>
         <h1>"我管理的房間"</h1><a href="/mbr/mbr2002/page">"返回個人管理"</a>
        <form method="get" action="/rom/rom2001/page/owned-rooms">
            <label for="owner-room-query">"搜尋房名"</label>
            <input id="owner-room-query" name="q" value=query.clone()/>
            <button type="submit">"搜尋"</button>
            <a href="/rom/rom2001/page/owned-rooms">"清除查詢"</a>
        </form>
        {empty.then(||view!{<p role="status">{if query.is_empty() {"目前沒有已登記房主的房間。"} else {"沒有符合條件的本人房間。"}}</p>})}
        <ul>{rows.into_iter().map(|(id,name)|view!{<li><a href=format!("/msg/msg2001/page/{id}")>{name}</a></li>}).collect_view()}</ul>
        </main></body></html>
    }.to_html())
}
