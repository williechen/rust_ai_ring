use crate::sam::sam1001::web_ui::navigation::{Navigation, NavigationPage};
use leptos::prelude::*;

pub(super) fn roles(
    rows: Vec<(String, String, i64)>,
    pages: Vec<NavigationPage>,
    can_create: bool,
    can_update: bool,
    can_read_permissions: bool,
    csrf: String,
    rename_csrf: String,
) -> String {
    let html = view! {
        <html lang="zh-Hant">
            <head>
                <meta charset="utf-8"/>
                <title>"角色管理"</title>
            </head>
            <body>
                <main>
                    <h1>"角色管理"</h1>
                    <Navigation pages=pages />
                    {can_create.then(|| view! {
                    <form method="post" action="/acl/acl1001/create-role">
                        <label>"角色名稱"
                            <input name="name" maxlength="80" required/>
                        </label>
                        <input type="hidden" name="csrf" value=csrf/>
                        <button type="submit">"建立角色"</button>
                    </form>
                    })}
                    <table>
                        <thead>
                            <tr>
                                <th scope="col">"角色"</th>
                                <th scope="col">"狀態"</th>
                                <th scope="col">"人數"</th>
                                <th scope="col">"操作"</th>
                            </tr>
                        </thead>
                        <tbody>{rows.into_iter().map(|(name,status,count)| view! {
                            <tr>
                                <td>{name.clone()}</td>
                                <td>{status}</td>
                                <td>{count}</td>
                                <td>
                                    {can_read_permissions.then(|| view! {
                                        <form method="get" action="/acl/acl1001/page/roles/permissions">
                                            <input type="hidden" name="role" value=name.clone()/>
                                            <button type="submit">"檢視授權"</button>
                                        </form>
                                    })}
                                    {(can_update && name != "system_admin").then(|| view! {
                                    <form method="post" action="/acl/acl1001/update-role-name">
                                        <input type="hidden" name="from" value=name.clone()/>
                                        <label>"新名稱"<input name="name" maxlength="80" required/></label>
                                        <input type="hidden" name="csrf" value=rename_csrf.clone()/>
                                        <button type="submit">"重新命名"</button>
                                    </form>
                                    })}
                                </td>
                            </tr>
                        }).collect_view()}</tbody>
                    </table>
                </main>
            </body>
        </html>
    }
    .to_html();
    format!("<!doctype html>{html}")
}

/// 呈現權限定義搜尋表單、目前關鍵字及結果。
pub(super) fn permission_catalog(
    rows: Vec<super::sql_mapper::PermissionDefinition>,
    keyword: &str,
) -> String {
    let empty = rows.is_empty();
    view! {
        <main>
            <h1>"管理權限定義"</h1>
            <a href="/acl/acl1001/page/roles">"返回角色管理"</a>
            <form method="get" action="/acl/acl1001/page/permissions">
                <label>"權限關鍵字"<input type="search" name="q" value=keyword.to_owned()/></label>
                <button type="submit">"搜尋"</button>
                <a href="/acl/acl1001/page/permissions">"清除搜尋"</a>
            </form>
            {empty.then(|| view! { <p role="status">"沒有符合的權限定義。"</p> })}
            <table id="permission-catalog">
                <thead><tr><th scope="col">"名稱"</th><th scope="col">"類型"</th><th scope="col">"路徑或操作"</th></tr></thead>
                <tbody>{rows.into_iter().map(|(name,kind,path)| view! {
                    <tr><td>{name}</td><td>{kind}</td><td>{path}</td></tr>
                }).collect_view()}</tbody>
            </table>
        </main>
    }.to_html()
}

pub(super) fn role_grants(role: String, rows: Vec<super::sql_mapper::RoleGrantRow>) -> String {
    view! {
        <main>
            <h1>"角色授權明細"</h1>
             <a href="/acl/acl1001/page/roles">"返回角色管理"</a>
            <h2>{role}</h2>
            <p>"此處顯示直接授權；實際可用操作另依有效權限判定。"</p>
            <table id="role-permission-grants">
                <thead><tr><th scope="col">"名稱"</th><th scope="col">"類型"</th><th scope="col">"路徑或操作"</th><th scope="col">"定義狀態"</th></tr></thead>
                <tbody>{rows.into_iter().map(|(name,kind,path,status)| view! {
                    <tr><td>{name}</td><td>{kind}</td><td>{path}</td><td>{status}</td></tr>
                }).collect_view()}</tbody>
            </table>
        </main>
    }.to_html()
}

#[cfg(test)]
mod catalog_search_tests {
    /// 查詢入口位於現有權限定義頁，使用 GET 並提交關鍵字。
    #[test]
    fn acl1001_unit_002_permission_catalog_exposes_keyword_search() {
        let rows = [
            ("讀取報表", "page", "/Reports"),
            ("角色管理", "action", "/acl/acl1001/page/roles"),
        ]
        .into_iter()
        .map(|(name, kind, path)| (name.into(), kind.into(), path.into()))
        .collect();
        let rows = super::super::api_service::filter_catalog(rows, " REPORTS ");
        let html = super::permission_catalog(rows, "REPORTS");
        assert!(html.contains(r#"action="/acl/acl1001/page/permissions""#));
        assert!(html.contains(r#"name="q""#));
        assert!(html.contains(r#"value="REPORTS""#));
        assert!(html.contains("讀取報表"));
        assert!(!html.contains("角色管理</td>"));
        let empty = super::permission_catalog(Vec::new(), "查詢");
        assert!(empty.contains("沒有符合的權限定義"));
    }
}
