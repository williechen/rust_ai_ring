use super::sql_dto::MemberRow;
use crate::common::admin_web;
use axum::{http::StatusCode, response::Response};
use leptos::prelude::*;

pub(super) fn members(raw: &str, keyword: String, rows: Vec<MemberRow>) -> Response {
    let empty = rows.is_empty();
    admin_web::page(
        StatusCode::OK,
        "會員清單",
        view! {
            <a href="/admin/password">"變更管理密碼"</a>
            <a href="/admin/roles">"管理角色"</a>
            {admin_web::logout_form(raw)}
            <form action="/admin/members" method="get">
                <label for="admin-member-search">"帳號或顯示名稱"</label>
                <input id="admin-member-search" name="q" value=keyword/>
                <button type="submit">"查詢"</button>
            </form>
            {empty.then(|| view! { <p role="status">"沒有符合條件的會員"</p> })}
            <table>
                <thead>
                    <tr>
                        <th scope="col">"帳號"</th>
                        <th scope="col">"顯示名稱"</th>
                        <th scope="col">"狀態"</th>
                    </tr>
                </thead>
                <tbody>{rows.into_iter().map(|row| view!{
                    <tr>
                        <td>{row.account}</td>
                        <td>{row.display_name}</td>
                        <td>{match row.status.as_str(){
                            "active"=>"啟用",
                            "disabled"=>"停用",_=>"未知"}}
                        </td>
                    </tr>
                }).collect_view()}
                </tbody>
            </table>
        },
    )
}
