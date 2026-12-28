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
            <a href="/sso/sso1002/page">"變更管理密碼"</a>
            <a href="/acl/acl1001/page/roles">"管理角色"</a>
            {admin_web::logout_form(raw)}
            <form action="/mbr/mbr1001/page" method="get">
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
                        <td>{row.account}
                            <form action="/mbr/mbr1001/page/detail" method="get">
                                <input type="hidden" name="id" value=row.id/>
                                <button type="submit">"會員詳情"</button>
                            </form>
                        </td>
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

pub(super) fn detail(raw: &str, member: super::sql_dto::MemberDetail) -> Response {
    admin_web::page(
        StatusCode::OK,
        "會員詳情",
        view! {
            <a href="/mbr/mbr1001/page">"返回會員清單"</a>
            <form action="/mbr/mbr1001/page/roles" method="get">
                <input type="hidden" name="id" value=member.id/>
                <button type="submit">"查看會員角色"</button>
            </form>
            {admin_web::logout_form(raw)}
            <dl>
                <dt>"帳號"</dt>
                <dd>{member.account}</dd>
                <dt>"建立時間"</dt>
                <dd>{member.joined}</dd>
                <dt>"狀態"</dt>
                <dd>{match member.status.as_str() {"active"=>"啟用","disabled"=>"停用",_=>"未知"}}</dd>
            </dl>
        },
    )
}

pub(super) fn roles(raw: &str, (account, roles): (String, Vec<String>)) -> Response {
    let empty = roles.is_empty();
    admin_web::page(
        StatusCode::OK,
        "會員角色",
        view! {
            <a href="/mbr/mbr1001/page">"返回會員清單"</a>
            {admin_web::logout_form(raw)}
            <p>{account}</p>
            {empty.then(|| view!{<p role="status">"尚無有效會員角色"</p>})}
            <ul>{roles.into_iter().map(|role|view!{<li>{role}</li>}).collect_view()}</ul>
        },
    )
}
