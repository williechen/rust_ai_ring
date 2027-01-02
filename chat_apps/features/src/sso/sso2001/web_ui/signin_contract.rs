use crate::config::web_shell::SignInPage;
use leptos::prelude::*;

use leptos_router::components::Route;
use leptos_router::components::Router;
use leptos_router::components::Routes;
use leptos_router::location::RequestUrl;
use leptos_router::path;

fn render_signin() -> String {
    let owner = Owner::new();
    owner.with(|| {
        provide_context(RequestUrl::new("http://localhost/sso/sso2001/index"));
        view! { <Router>
            <SignInPage />
        </Router> }
        .to_html()
    })
}

#[test]
fn leptos_signin_posts_to_existing_login_handler() {
    let html = render_signin();
    assert!(html.contains("<form"));
    assert!(html.contains("method=\"post\""));
    assert!(html.contains("action=\"/sso/sso2001/rat/create-session\""));
    assert!(html.contains("name=\"username\""));
    assert!(html.contains("name=\"password\""));
    assert!(html.contains("type=\"password\""));
    assert!(html.contains("autocomplete=\"current-password\""));
    assert!(html.contains("/mbr/mbr2001/index"));
}

#[test]
fn room_sidebar_has_only_a_popular_list_without_search_controls() {
    let owner = Owner::new();
    let html = owner.with(|| {
         provide_context(RequestUrl::new("http://localhost/rdi/rdi2001/index"));
        view! {
            <Router>
                <Routes fallback=|| ()>
                        <Route path=path!("/rdi/rdi2001/index") view=|| view! { <crate::config::web_shell::RoomList connected=RwSignal::new(false) /> } />
                </Routes>
            </Router>
        }
        .to_html()
    });
    assert!(html.contains("熱門聊天室"));
    assert!(html.contains("aria-label=\"熱門聊天室\""));
    assert!(!html.contains("<input"));
    assert!(!html.contains("<button"));
    assert!(!html.contains("清除搜尋"));
    assert!(!html.contains("查詢房間"));
}

#[test]
fn existing_signin_is_the_single_login_form() {
    let html = render_signin();
    assert_eq!(html.matches("<form").count(), 1);
    for marker in [
        "method=\"post\"",
        "action=\"/sso/sso2001/rat/create-session\"",
        "for=\"login-username\"",
        "id=\"login-username\"",
        "name=\"username\"",
        "for=\"login-password\"",
        "id=\"login-password\"",
        "name=\"password\"",
        "type=\"password\"",
        "autocomplete=\"current-password\"",
        "href=\"/mbr/mbr2001/index\"",
    ] {
        assert!(html.contains(marker), "missing {marker}");
    }
}
