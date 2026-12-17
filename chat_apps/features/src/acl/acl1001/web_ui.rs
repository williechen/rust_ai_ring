use super::sql_mapper::PermissionDefinition;
use crate::common::admin_web;
use axum::{http::StatusCode, response::Response};
use leptos::prelude::*;

pub(super) fn catalog(raw: &str, rows: Vec<PermissionDefinition>) -> Response {
    admin_web::page(
        StatusCode::OK,
        "管理權限定義",
        view! {
            <a href="/admin/roles">"管理角色"</a>
            {admin_web::logout_form(raw)}
            <table id="permission-catalog">
                <thead><tr><th scope="col">"名稱"</th><th scope="col">"類型"</th><th scope="col">"路徑或操作"</th></tr></thead>
                <tbody>{rows.into_iter().map(|row|view! {
                    <tr><td>{row.name}</td><td>{row.kind}</td><td>{row.path}</td></tr>
                }).collect_view()}</tbody>
            </table>
        },
    )
}
