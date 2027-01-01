pub(super) mod roles;

use super::sql_mapper::PermissionDefinition;
use crate::common::admin_web;
use axum::{http::StatusCode, response::Response};
use leptos::prelude::*;

/// 呈現權限定義搜尋表單、目前關鍵字及結果。
pub(super) fn catalog(raw: &str, rows: Vec<PermissionDefinition>, keyword: &str) -> Response {
    let empty = rows.is_empty();
    admin_web::page(
        StatusCode::OK,
        "管理權限定義",
        view! {
             <a href="/acl/acl1001/roles">"管理角色"</a>
            {admin_web::logout_form(raw)}
              <form method="get" action="/acl/acl1001/index">
                <label>"權限關鍵字"
                    <input type="search"
                        name="q"
                        value=keyword.to_owned()/>
                </label>
                <button type="submit">"搜尋"</button>
                 <a href="/acl/acl1001/index">"清除搜尋"</a>
            </form>
            {empty.then(|| view! { <p role="status">"沒有符合的權限定義。"</p> })}
            <table id="permission-catalog">
                <thead>
                    <tr>
                        <th scope="col">"名稱"</th>
                        <th scope="col">"類型"</th>
                        <th scope="col">"路徑或操作"</th>
                    </tr>
                </thead>
                <tbody>{rows.into_iter().map(|row|view! {
                    <tr>
                        <td>{row.name}</td>
                        <td>{row.kind}</td>
                        <td>{row.path}</td>
                    </tr>
                }).collect_view()}
                </tbody>
            </table>
        },
    )
}

pub(super) fn role_grants(raw: &str, role: &str, rows: Vec<PermissionDefinition>) -> Response {
    admin_web::page(
        StatusCode::OK,
        "角色授權明細",
        view! {
              <a href="/acl/acl1001/roles">"返回管理角色"</a>
            {admin_web::logout_form(raw)}
            <h1>{role.to_owned()}</h1>
            <p>"只列啟用中的直接授權；實際可用操作另依有效權限判定。"</p>
            <table id="role-permission-grants">
                <thead>
                    <tr>
                        <th scope="col">"名稱"</th>
                        <th scope="col">"類型"</th>
                        <th scope="col">"路徑或操作"</th>
                    </tr>
                </thead>
                <tbody>{rows.into_iter().map(|row| view! {
                    <tr>
                        <td>{row.name}</td>
                        <td>{row.kind}</td>
                        <td>{row.path}</td>
                    </tr>
                }).collect_view()}
                </tbody>
            </table>
        },
    )
}

#[cfg(test)]
mod catalog_search_tests {
    /// 查詢入口位於現有權限定義頁，使用 GET 並提交關鍵字。
    #[tokio::test]
    async fn acl1001_unit_001_permission_catalog_exposes_keyword_search() {
        let rows = [
            ("讀取報表", "page", "/Reports"),
            ("角色管理", "action", "/acl/acl1001/roles"),
        ]
        .into_iter()
        .map(|(name, kind, path)| super::PermissionDefinition {
            name: name.into(),
            kind: kind.into(),
            path: path.into(),
        })
        .collect();
        let rows = super::super::api_service::filter_catalog(rows, " REPORTS ");
        let body = super::catalog("fixture", rows, "REPORTS").into_body();
        let body = axum::body::to_bytes(body, 64 * 1024).await.unwrap();
        let html = String::from_utf8_lossy(&body);
        assert!(html.contains(r#"action="/acl/acl1001/index""#));
        assert!(html.contains(r#"name="q""#));
        assert!(html.contains(r#"value="REPORTS""#));
        assert!(html.contains("讀取報表"));
        assert!(!html.contains("角色管理</td>"));
        let body = super::catalog("fixture", Vec::new(), "查詢").into_body();
        let body = axum::body::to_bytes(body, 64 * 1024).await.unwrap();
        assert!(String::from_utf8_lossy(&body).contains("沒有符合的權限定義"));
    }
}

pub(super) fn role_members(raw: &str, role: String, members: Vec<String>) -> Response {
    let empty = members.is_empty();
    admin_web::page(
        StatusCode::OK,
        "角色成員",
        view! {
             <a href="/acl/acl1001/roles">"回到管理角色"</a>
            {admin_web::logout_form(raw)}
            <h2>{role}</h2>
            {empty.then(|| view!{ <p role="status">"此角色尚無指派帳號"</p> })}
            <ul>{members.into_iter().map(|account| view!{ <li>{account}</li> }).collect_view()}</ul>
        },
    )
}
