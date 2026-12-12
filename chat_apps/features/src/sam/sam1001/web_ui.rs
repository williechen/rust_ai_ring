use crate::common::admin_web;
use axum::{http::StatusCode, response::Response};
use leptos::prelude::*;

pub(super) fn roles(raw: &str, rows: Vec<(String, String, i64)>) -> Response {
    admin_web::page(
        StatusCode::OK,
        "管理角色",
        view! {
            <a href="/admin/members">"會員清單"</a>
            {admin_web::logout_form(raw)}
            <table>
                <thead>
                    <tr>
                        <th scope="col">"角色"</th>
                        <th scope="col">"狀態"</th>
                        <th scope="col">"管理員數"</th>
                    </tr>
                </thead>
                <tbody>{rows.into_iter().map(|(name,status,count)| view! {
                    <tr>
                        <td>{name}</td>
                        <td>{status}</td>
                        <td>{count}</td>
                    </tr>
                }).collect_view()}
                </tbody>
            </table>
        },
    )
}
