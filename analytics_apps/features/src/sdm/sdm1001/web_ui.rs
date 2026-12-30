use super::web_dto::SourcePage;
use crate::common::web::management::ManagementShell;
use crate::sam::sam1001::web_ui::navigation::NavigationPage;
use leptos::prelude::*;

pub(super) fn render_catalog(
    data: SourcePage,
    pages: Vec<NavigationPage>,
    logout_csrf: String,
) -> String {
    let rows_empty = data.rows.is_empty();
    let rows = data
        .rows
        .into_iter()
        .map(|row| {
            view! {
                <tr id=row.anchor>
                    <td>{row.name}</td><td><code>{row.code}</code></td>
                    <td>{row.registrant}</td><td>"已登錄／未配對"</td>
                    <td><a href=row.audit_href>"登錄稽核"</a></td>
                </tr>
            }
        })
        .collect_view();
    let page = view! {
        <html lang="zh-Hant">
            <head>
                <meta charset="utf-8"/>
                <meta name="viewport" content="width=device-width, initial-scale=1"/>
                <title>"來源清單與登錄"</title>
                <style data-project-style="analytics">{include_str!("../../../assets/server/css/dashboard.css")}</style>
                <style>{".source-table{overflow:auto;max-width:100%}.source-table table{width:100%;border-collapse:collapse}.source-table th,.source-table td{padding:.5rem;text-align:start;border-bottom:1px solid #dbe1eb;overflow-wrap:anywhere}.source-table tr:target{background:#efedff}.source-register label{display:block;margin:.7rem 0}.source-register input{display:block;width:min(100%,22rem)}"}</style>
            </head>
            <body>
                <ManagementShell pages logout_csrf>
                    <h2>"來源清單與登錄"</h2>
                    {data.notice.map(|msg| view!{<p role="alert" id="source-registration-error">{msg}</p>})}
                    <section aria-labelledby="source-list-heading">
                        <h3 id="source-list-heading">"已登錄來源"</h3>
                        {rows_empty.then(||view! {<p id="sources-empty">"目前沒有可見的登錄來源。"</p>})}
                        <div class="source-table" role="region" aria-label="已登錄來源" tabindex="0">
                            <table id="source-registry">
                                <thead><tr><th scope="col">"名稱"</th><th scope="col">"代碼"</th><th scope="col">"登錄人"</th><th scope="col">"狀態"</th><th scope="col">"操作"</th></tr></thead>
                                <tbody>{rows}</tbody>
                            </table>
                        </div>
                    </section>
                    {data.register.map(|form| view! {
                        <section aria-labelledby="source-register-heading">
                            <h3 id="source-register-heading">"登錄來源"</h3>
                            <p id="source-code-hint">"來源代碼區分大小寫，同一登錄人不能重複。登錄不會發放金鑰或開通上報。"</p>
                             <form class="source-register" id="register-source" method="post" action="/sdm/sdm1001/rat/register-source">
                                <input type="hidden" name="csrf" value=form.csrf/>
                                <label>"名稱"<input name="display_name" required maxlength="100" value=form.entered_name/></label>
                                <label>"代碼"<input name="source_code" required maxlength="64" autocomplete="off" aria-describedby="source-code-hint" value=form.entered_code/></label>
                                <button type="submit">"登錄"</button>
                            </form>
                        </section>
                    })}
                </ManagementShell>
            </body>
        </html>
    };
    format!("<!doctype html>{}", page.to_html())
}

pub(super) fn render_notice(
    title: &'static str,
    message: &'static str,
    action: &'static str,
) -> String {
    format!(
        "<!doctype html>{}",
        view! {
            <html lang="zh-Hant">
                <head><meta charset="utf-8"/><title>{title}</title></head>
                <body><main><h1>{title}</h1><p>{message}</p><a href=action>"返回"</a></main></body>
            </html>
        }
        .to_html()
    )
}

pub(super) fn render_registration_audit(
    data: super::api_dto::RegistrationAudit,
    pages: Vec<NavigationPage>,
    logout_csrf: String,
) -> String {
    let empty = data.entries.is_empty();
    let rows = data
        .entries
        .into_iter()
        .map(|row| {
            let datetime = row.occurred_at_utc.clone();
            view! {
                <tr>
                    <td><time datetime=datetime>{row.occurred_at_utc}</time></td>
                    <td>{row.actor}</td>
                    <td>{if row.result=="registered" { "已登錄" } else { "未知結果" }}</td>
                </tr>
            }
        })
        .collect_view();
    let page = view! {
        <html lang="zh-Hant">
            <head>
                <meta charset="utf-8"/>
                <meta name="viewport" content="width=device-width, initial-scale=1"/>
                <title>"來源登錄稽核"</title>
                <style data-project-style="analytics">{include_str!("../../../assets/server/css/dashboard.css")}</style>
            </head>
            <body>
                <ManagementShell pages logout_csrf>
                    <a href=super::PAGE_PATH>"返回來源清單"</a>
                    <h2>"來源登錄稽核"</h2>
                    <p>{data.source_name}</p>
                    {empty.then(|| view!{ <p role="status">"此來源沒有登錄稽核紀錄。"</p> })}
                    <table>
                        <thead><tr><th scope="col">"時間（UTC）"</th><th scope="col">"操作者"</th><th scope="col">"結果"</th></tr></thead>
                        <tbody>{rows}</tbody>
                    </table>
                </ManagementShell>
            </body>
        </html>
    };
    format!("<!doctype html>{}", page.to_html())
}
