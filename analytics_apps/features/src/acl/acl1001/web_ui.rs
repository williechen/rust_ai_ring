use super::api_dto::{PermissionDefinition, RoleGrantRow};
use crate::common::web::navigation::{Navigation, NavigationPage};
use leptos::prelude::*;

/// 已授權頁面的導覽片段。
pub(super) fn navigation(pages: Vec<NavigationPage>) -> String {
    view! { <Navigation pages=pages /> }.to_html()
}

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
                     <form method="post" action="/acl/acl1001/rat/create-role">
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
                                        <form method="get" action="/acl/acl1001/roles/permissions">
                                            <input type="hidden" name="role" value=name.clone()/>
                                            <button type="submit">"檢視授權"</button>
                                        </form>
                                    })}
                                    {(can_update && name != "system_admin").then(|| view! {
                                    <form method="post" action="/acl/acl1001/rat/update-role-name">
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
pub(super) fn permission_catalog(rows: Vec<PermissionDefinition>, keyword: &str) -> String {
    let empty = rows.is_empty();
    view! {
        <main>
            <h1>"管理權限定義"</h1>
            <a href="/acl/acl1001/roles">"返回角色管理"</a>
            <form method="get" action="/acl/acl1001/permissions">
                <label>"權限關鍵字"<input type="search" name="q" value=keyword.to_owned()/></label>
                <button type="submit">"搜尋"</button>
                <a href="/acl/acl1001/permissions">"清除搜尋"</a>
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

pub(super) fn role_grants(role: String, rows: Vec<RoleGrantRow>) -> String {
    view! {
        <main>
            <h1>"角色授權明細"</h1>
            <a href="/acl/acl1001/roles">"返回角色管理"</a>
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
            ("角色管理", "action", "/acl/acl1001/roles"),
        ]
        .into_iter()
        .map(|(name, kind, path)| (name.into(), kind.into(), path.into()))
        .collect();
        let rows = super::super::api_service::filter_catalog(rows, " REPORTS ");
        let html = super::permission_catalog(rows, "REPORTS");
        assert!(html.contains(r#"action="/acl/acl1001/permissions""#));
        assert!(html.contains(r#"name="q""#));
        assert!(html.contains(r#"value="REPORTS""#));
        assert!(html.contains("讀取報表"));
        assert!(!html.contains("角色管理</td>"));
        let empty = super::permission_catalog(Vec::new(), "查詢");
        assert!(empty.contains("沒有符合的權限定義"));
    }
}

#[cfg(test)]
mod navigation_tests {
    use super::*;

    #[test]
    fn navigation_groups_pages_once_and_escapes_names() {
        let page = NavigationPage {
            category_id: "category".into(),
            category_name: "<分類>".into(),
            page_id: "page".into(),
            page_name: "<頁面>".into(),
            path: "/usr/usr1001/index".into(),
        };
        let html = navigation(vec![page.clone(), page]);
        assert!(!html.contains("data-acl-action"));
        assert_eq!(html.matches("data-acl-category=").count(), 1);
        assert_eq!(html.matches("data-acl-page=").count(), 1);
        assert!(html.contains("href=\"/usr/usr1001/index\""));
        assert!(html.contains("&lt;分類&gt;"));
        assert!(html.contains("&lt;頁面&gt;"));
    }

    #[test]
    fn empty_grants_never_create_a_category_or_page() {
        let html = navigation(Vec::new());
        assert!(!html.contains("data-acl-category"));
        assert!(!html.contains("data-acl-page"));
    }
}
