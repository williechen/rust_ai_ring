use crate::common::admin_web;
use axum::{http::StatusCode, response::Response};
use leptos::prelude::*;

pub(in crate::acl::acl1001) fn roles(
    raw: &str,
    rows: Vec<(String, String, i64, String)>,
    can_create: bool,
    can_update: bool,
    can_read_permissions: bool,
    can_read_members: bool,
) -> Response {
    admin_web::page(
        StatusCode::OK,
        "管理角色",
        view! {
            <a href="/mbr/mbr1001/index">"會員清單"</a>
            {can_read_permissions.then(|| view! { <a href="/acl/acl1001/index">"權限定義"</a> })}
            {admin_web::logout_form(raw)}
            {can_create.then(|| view! {
                 <form method="post" action="/acl/acl1001/rat/create-role">
                    <label>"角色名稱"
                        <input name="name" maxlength="80" required/>
                    </label>
                    <input type="hidden" name="csrf" value=admin_web::csrf("create-role", raw)/>
                    <button type="submit">"建立角色"</button>
                </form>
            })}
            <table>
                <thead>
                    <tr>
                        <th scope="col">"角色"</th>
                        <th scope="col">"狀態"</th>
                        <th scope="col">"管理員數"</th>
                        <th scope="col">"操作"</th>
                    </tr>
                </thead>
                <tbody>{rows.into_iter().map(|(name,status,count,id)| view! {
                    <tr>
                        <td>{name.clone()}</td>
                        <td>{status.clone()}</td>
                        <td>{count}</td>
                        <td>
                            {can_read_permissions.then(|| view! {
                                <form method="get" action="/acl/acl1001/role-permissions">
                                    <input type="hidden" name="role" value=name.clone()/>
                                    <button type="submit">"檢視授權"</button>
                                </form>
                            })}
                            {(can_read_members && status == "active").then(|| view! {
                                  <form method="get" action="/acl/acl1001/role-members">
                                    <input type="hidden" name="role" value=id/>
                                    <button type="submit">"檢視成員"</button>
                                </form>
                            })}
                            {(can_update && name != "管理員").then(|| view! {
                            <form method="post" action="/acl/acl1001/rat/update-role-name">
                                <input type="hidden" name="from" value=name.clone()/>
                                <label>"新名稱"<input name="name" maxlength="80" required/></label>
                                <input type="hidden" name="csrf" value=admin_web::csrf("rename-role", raw)/>
                                <button type="submit">"重新命名"</button>
                            </form>
                            })}
                        </td>
                    </tr>
                }).collect_view()}
                </tbody>
            </table>
        },
    )
}
