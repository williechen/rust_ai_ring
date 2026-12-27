use crate::common::web::management::ManagementShell;
use crate::sam::sam1001::web_ui::navigation::NavigationPage;
use crate::usr::usr1001::api_dto::{ViewerAuditRow, ViewerDetail};
use leptos::prelude::*;

pub(crate) fn detail(
    viewer: ViewerDetail,
    pages: Vec<NavigationPage>,
    logout_csrf: String,
) -> String {
    format!("<!doctype html>{}",view!{
        <html lang="zh-Hant">
            <head>
                <meta charset="utf-8"/>
                <title>"檢視者詳情"</title>
                <style data-project-style="analytics">{include_str!("../../../assets/server/css/dashboard.css")}</style>
            </head>
            <body>
                <ManagementShell pages logout_csrf>
                   <a href="/usr/usr1001/page">"返回帳號管理"</a>
                    <h2>"檢視者詳情"</h2>
                   <form method="get" action="/usr/usr1001/page/viewer-audit">
                        <input type="hidden" name="id" value=viewer.id.clone()/>
                        <button type="submit">"帳號稽核"</button>
                    </form>
                     <form method="get" action="/usr/usr1001/page/viewer-report-access">
                        <input type="hidden" name="id" value=viewer.id/>
                        <button type="submit">"查看報表讀取權限"</button>
                    </form>
                    <dl>
                        <dt>"帳號"</dt>
                        <dd>{viewer.account}</dd>
                        <dt>"建立時間（資料庫記錄）"</dt>
                        <dd>{viewer.joined}</dd>
                        <dt>"狀態"</dt>
                        <dd>{match viewer.status.as_str() {"active"=>"啟用","disabled"=>"停用",_=>"未知"}}</dd>
                    </dl>
                </ManagementShell>
            </body>
        </html>
    }.to_html())
}

pub(crate) fn audit(
    viewer: ViewerDetail,
    rows: Vec<ViewerAuditRow>,
    pages: Vec<NavigationPage>,
    logout_csrf: String,
) -> String {
    let empty = rows.is_empty();
    format!("<!doctype html>{}",view!{
        <html lang="zh-Hant">
            <head>
                <meta charset="utf-8"/>
                <title>"檢視者帳號稽核"</title>
                <style data-project-style="analytics">{include_str!("../../../assets/server/css/dashboard.css")}</style>
            </head>
            <body>
                <ManagementShell pages logout_csrf>
                     <a href="/usr/usr1001/page">"返回帳號管理"</a>
                    <h2>"檢視者帳號稽核"</h2>
                    <p>{viewer.account}</p>
                    {empty.then(||view!{<p role="status">"尚無帳號稽核紀錄"</p>})}
                    <table>
                        <thead>
                            <tr>
                                <th scope="col">"時間（UTC）"</th>
                                <th scope="col">"操作者"</th>
                                <th scope="col">"操作"</th>
                                <th scope="col">"結果"</th>
                            </tr>
                        </thead>
                        <tbody>{rows.into_iter().map(|row|view!{<tr>
                            <td>{row.utc}</td>
                            <td>{row.actor}</td>
                            <td>{match row.action.as_str() {"create_viewer"=>"建立","disable_viewer"=>"停用",_=>"修改來源權限"}}</td>
                            <td>{match row.result.as_str() {"created"=>"已建立","disabled"=>"已停用",_=>"已變更"}}</td>
                            </tr>}).collect_view()}
                        </tbody>
                    </table>
                </ManagementShell>
            </body>
        </html>
    }.to_html())
}

pub(crate) fn report_access(
    viewer: ViewerDetail,
    rows: Vec<(&'static str, bool)>,
    pages: Vec<NavigationPage>,
    logout_csrf: String,
) -> String {
    format!(
        "<!doctype html>{}",
        view! {
            <html lang="zh-Hant">
                <head>
                    <meta charset="utf-8"/>
                    <title>"報表讀取權限"</title>
                </head>
                <body>
                    <ManagementShell pages logout_csrf>
                        <a href="/usr/usr1001/page">"返回帳號管理"</a>
                        <h2>"報表讀取權限"</h2>
                        <p>{viewer.account}</p>
                        <ul>{rows.into_iter().map(|(source,allowed)|view!{
                            <li>{source}"："{if allowed{"允許"}else{"拒絕"}}</li>
                        }).collect_view()}</ul>
                    </ManagementShell>
                </body>
            </html>
        }
        .to_html()
    )
}
