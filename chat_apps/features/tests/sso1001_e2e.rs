#![cfg(all(feature = "ssr", feature = "e2e-tests"))]

use ring_test::{Browser, Process, required, wait};
use sqlx::{ConnectOptions, SqlitePool};
use std::{
    io::{Read, Write},
    net::TcpStream,
    path::PathBuf,
    time::Duration,
};

/// 透過正式 Chat 測試執行檔確認管理登入頁可達，不以 UI 元件單測取代路由。
#[sqlx::test(migrations = "./migrations")]
async fn sso1001_e2e_002_chat_admin_signin_uses_the_registered_http_entry(pool: SqlitePool) {
    let root = PathBuf::from(required("RING_ARTIFACTS")).join("sso1001_e2e_002");
    let options = pool.connect_options();
    let database = options
        .as_ref()
        .clone()
        .filename(std::path::absolute(options.get_filename()).unwrap())
        .to_url_lossy()
        .to_string();
    assert!(
        TcpStream::connect(("127.0.0.1", 3000)).is_err(),
        "測試前 3000 埠不可已有其他服務"
    );
    let mut server = Process::spawn(
        &required("RING_CHAT_BINARY"),
        &[],
        &[
            ("CHAT_DATABASE_URL", database),
            ("LEPTOS_SITE_ROOT", required("RING_CHAT_SITE")),
            ("LEPTOS_OUTPUT_NAME", "rust_ai_chat".into()),
            ("LEPTOS_SITE_PKG_DIR", "pkg".into()),
            ("LEPTOS_SITE_ADDR", "127.0.0.1:3000".into()),
        ],
        &root.join("server.log"),
    );
    let mut stream = wait("正式 Chat 測試執行檔接受 HTTP", || {
        assert!(
            server.0.try_wait().unwrap().is_none(),
            "Chat 無法啟動，請核對測試伺服器輸出"
        );
        TcpStream::connect(("127.0.0.1", 3000)).ok()
    });
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    stream
        .write_all(
            b"GET /sso/sso1001/index HTTP/1.1\r\nHost: 127.0.0.1:3000\r\nConnection: close\r\n\r\n",
        )
        .unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    let status = response.lines().next().unwrap_or_default();
    assert_eq!(
        status.split_ascii_whitespace().nth(1),
        Some("200"),
        "管理登入入口必須接通，實際回應：{status}"
    );
    let (_, body) = response.split_once("\r\n\r\n").expect("缺少 HTTP 內文");
    assert!(
        body.contains("管理登入") && body.contains("action=\"/sso/sso1001/rat/create-session\"")
    );
    assert!(body.contains("type=\"password\""));
}

fn call(method: &str, path: &str, headers: &[(&str, &str)], body: &str) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", 3000)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    write!(
        stream,
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:3000\r\nConnection: close\r\n"
    )
    .unwrap();
    for (key, val) in headers {
        write!(stream, "{key}: {val}\r\n").unwrap();
    }
    if method == "POST" {
        write!(
            stream,
            "Content-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n",
            body.len()
        )
        .unwrap();
    }
    write!(stream, "\r\n{body}").unwrap();
    let mut out = String::new();
    stream.read_to_string(&mut out).unwrap();
    out
}
fn status(response: &str, expected: &str) {
    let line = response.lines().next().unwrap_or_default();
    assert_eq!(
        line.split_ascii_whitespace().nth(1),
        Some(expected),
        "{line}"
    );
}
fn field<'a>(response: &'a str, key: &str) -> &'a str {
    response
        .lines()
        .take_while(|l| !l.is_empty())
        .find_map(|line| {
            let (k, v) = line.split_once(':')?;
            k.eq_ignore_ascii_case(key).then_some(v.trim())
        })
        .expect("缺少回應標頭")
}
fn form_token(response: &str, action: &str) -> String {
    let fragment = response.split_once(action).unwrap().1;
    let fragment = fragment.split_once("name=\"csrf\"").unwrap().1;
    fragment
        .split_once("value=\"")
        .unwrap()
        .1
        .split('"')
        .next()
        .unwrap()
        .into()
}
fn session_cookie(response: &str) -> String {
    let cookie = field(response, "set-cookie");
    assert!(cookie.contains("HttpOnly") && cookie.contains("Path=/"));
    cookie.split(';').next().unwrap().to_owned()
}

#[sqlx::test(migrations = "./migrations")]
async fn sso1001_e2e_003_chat_admin_uses_first_password_revocation_and_real_acl(pool: SqlitePool) {
    journey(pool, None).await;
}

/// 使用與統一工作流程相同的 ChromeDriver 走真實 SSR 表單；不取代 HTTP 拒絕驗證。
#[sqlx::test(migrations = "./migrations")]
async fn sso1001_e2e_004_chat_admin_browser_entry_and_logout(pool: SqlitePool) {
    journey(pool, Some("sso1001_e2e_004")).await;
}

async fn journey(pool: SqlitePool, browser_case: Option<&str>) {
    let root =
        PathBuf::from(required("RING_ARTIFACTS")).join(browser_case.unwrap_or("sso1001_e2e_003"));
    let options = pool.connect_options();
    let database = options
        .as_ref()
        .clone()
        .filename(std::path::absolute(options.get_filename()).unwrap())
        .to_url_lossy()
        .to_string();
    sqlx::query("INSERT INTO mbr_user(id,user_acnt,user_pd,user_email,user_name,user_status,is_init_pd,created_at,updated_at) VALUES('fixture-mbr','fixture-member','private-hash-fixture','private@example.test','%測試會員','active',0,CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)")
        .execute(&pool).await.unwrap();
    let member_token = "b".repeat(64);
    sqlx::query("INSERT INTO mbr_session(id,mbr_user_id,token_hash,expires_at) VALUES('fixture-mbr-session','fixture-mbr',?,unixepoch()+300)")
        .bind(shared::auth::token_digest(&member_token)).execute(&pool).await.unwrap();
    assert!(TcpStream::connect(("127.0.0.1", 3000)).is_err());
    let mut server = Process::spawn(
        &required("RING_CHAT_BINARY"),
        &[],
        &[
            ("CHAT_DATABASE_URL", database),
            ("LEPTOS_SITE_ROOT", required("RING_CHAT_SITE")),
            ("LEPTOS_OUTPUT_NAME", "rust_ai_chat".into()),
            ("LEPTOS_SITE_PKG_DIR", "pkg".into()),
            ("LEPTOS_SITE_ADDR", "127.0.0.1:3000".into()),
            ("CHAT_ADMIN_ORIGIN", "http://127.0.0.1:3000".into()),
            ("CHAT_ADMIN_SESSION_IDLE_SECONDS", "1800".into()),
        ],
        &root.join("server.log"),
    );
    wait("Chat 可接受連線", || {
        assert!(server.0.try_wait().unwrap().is_none());
        TcpStream::connect(("127.0.0.1", 3000)).ok()
    });
    let origin = ("Origin", "http://127.0.0.1:3000");
    let home = call("GET", "/rdi/rdi2001/index", &[], "");
    status(&home, "200");
    assert!(home.contains("href=\"/sso/sso1001/index\""));
    let start = call(
        "GET",
        "/mbr/mbr1001/index",
        &[("Cookie", &format!("chat_session={member_token}"))],
        "",
    );
    status(&start, "303");
    assert_eq!(field(&start, "location"), "/sso/sso1001/index");

    let login = || {
        call(
            "POST",
            "/sso/sso1001/rat/create-session",
            &[origin],
            "account=admin&password=admin",
        )
    };
    let initial = login();
    status(&initial, "303");
    assert_eq!(field(&initial, "location"), "/sso/sso1002/index");
    let restricted = session_cookie(&initial);
    let other_initial = session_cookie(&login());
    let blocked = call("GET", "/mbr/mbr1001/index", &[("Cookie", &restricted)], "");
    assert_eq!(field(&blocked, "location"), "/sso/sso1002/index");
    assert!(!blocked.contains("%測試會員"));
    let page = call("GET", "/sso/sso1002/index", &[("Cookie", &restricted)], "");
    status(&page, "200");
    let csrf = form_token(&page, "action=\"/sso/sso1002/rat/update-password\"");
    let form = format!(
        "current_password=admin&new_password=N3wLocalFixture%21&confirm_password=N3wLocalFixture%21&email=owner%40example.test&csrf={csrf}"
    );
    let no_origin = call(
        "POST",
        "/sso/sso1002/rat/update-password",
        &[("Cookie", &restricted)],
        &form,
    );
    status(&no_origin, "403");

    sqlx::query("CREATE TRIGGER test_password_audit_failure BEFORE INSERT ON chat_action_log WHEN NEW.action_type='admin-password-changed' BEGIN SELECT RAISE(ABORT,'fixture'); END")
        .execute(&pool).await.unwrap();
    status(
        &call(
            "POST",
            "/sso/sso1002/rat/update-password",
            &[origin, ("Cookie", &restricted)],
            &form,
        ),
        "503",
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM uac_login_session")
            .fetch_one(&pool)
            .await
            .unwrap(),
        2
    );
    assert!(
        sqlx::query_scalar::<_, bool>("SELECT is_init_pd FROM uac_user")
            .fetch_one(&pool)
            .await
            .unwrap()
    );
    sqlx::query("DROP TRIGGER test_password_audit_failure")
        .execute(&pool)
        .await
        .unwrap();
    let changed = call(
        "POST",
        "/sso/sso1002/rat/update-password",
        &[origin, ("Cookie", &restricted)],
        &form,
    );
    status(&changed, "303");
    assert_eq!(field(&changed, "location"), "/sso/sso1001/index");
    assert!(field(&changed, "set-cookie").contains("Max-Age=0"));
    assert_eq!(sqlx::query_scalar::<_,i64>("SELECT COUNT(*) FROM chat_action_log WHERE action_type='admin-password-changed' AND ref_id=created_user_id")
        .fetch_one(&pool).await.unwrap(),1);
    for old in [restricted, other_initial] {
        assert_eq!(
            field(
                &call("GET", "/mbr/mbr1001/index", &[("Cookie", &old)], ""),
                "location"
            ),
            "/sso/sso1001/index"
        );
    }

    let relogin = || {
        call(
            "POST",
            "/sso/sso1001/rat/create-session",
            &[origin],
            "account=admin&password=N3wLocalFixture%21",
        )
    };
    let signed_in = relogin();
    assert_eq!(field(&signed_in, "location"), "/mbr/mbr1001/index");
    let admin = session_cookie(&signed_in);
    let other_device = session_cookie(&relogin());
    let duplicate = format!("{admin}; {admin}");
    assert_eq!(
        field(
            &call("GET", "/mbr/mbr1001/index", &[("Cookie", &duplicate)], ""),
            "location"
        ),
        "/sso/sso1001/index"
    );

    let list = call("GET", "/mbr/mbr1001/index?q=%25", &[("Cookie", &admin)], "");
    status(&list, "200");
    assert!(list.contains("%測試會員"));
    assert!(list.contains("fixture-member"));
    assert!(!list.contains("private@example.test") && !list.contains("private-hash-fixture"));
    let empty = call(
        "GET",
        "/mbr/mbr1001/index?q=absent",
        &[("Cookie", &admin)],
        "",
    );
    assert!(empty.contains("沒有符合條件的會員"));
    let revoke = "INSERT INTO uac_user_acl(user_id,acl_id,acl_filter,created_at) SELECT id,?,'deny',CURRENT_TIMESTAMP FROM uac_user";
    for acl in [
        "chat-admin-root",
        "chat-admin-members",
        "chat-admin-members-read",
    ] {
        sqlx::query(revoke).bind(acl).execute(&pool).await.unwrap();
        let denied = call("GET", "/mbr/mbr1001/index", &[("Cookie", &admin)], "");
        status(&denied, "403");
        assert!(!denied.contains("fixture-member"));
        sqlx::query("DELETE FROM uac_user_acl WHERE acl_id=?")
            .bind(acl)
            .execute(&pool)
            .await
            .unwrap();
    }
    let csrf = form_token(&list, "action=\"/sso/sso1001/rat/delete-session\"");
    let logout = call(
        "POST",
        "/sso/sso1001/rat/delete-session",
        &[origin, ("Cookie", &admin)],
        &format!("csrf={csrf}"),
    );
    status(&logout, "303");
    assert_eq!(
        field(
            &call("GET", "/mbr/mbr1001/index", &[("Cookie", &admin)], ""),
            "location"
        ),
        "/sso/sso1001/index"
    );
    status(
        &call(
            "GET",
            "/mbr/mbr1001/index",
            &[("Cookie", &other_device)],
            "",
        ),
        "200",
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM mbr_session WHERE id='fixture-mbr-session'"
        )
        .fetch_one(&pool)
        .await
        .unwrap(),
        1
    );
    if let Some(case) = browser_case {
        let browser = Browser::start(case, None);
        browser.go("http://127.0.0.1:3000/rdi/rdi2001/index");
        browser.click("a[href='/sso/sso1001/index']");
        browser.until(
        "以瀏覽器看到管理登入表單",
         "return location.pathname==='/sso/sso1001/index' && !!document.querySelector('#admin-secret');",
    );
        browser.fill("#admin-account", "admin");
        browser.fill("#admin-secret", "N3wLocalFixture!");
        browser.click("form[action='/sso/sso1001/rat/create-session'] button[type=submit]");
        browser.until("以瀏覽器看到 SQLite 的實際會員","return location.pathname==='/mbr/mbr1001/index' && document.querySelector('tbody')?.textContent.includes('fixture-member');");
        browser.click("form[action='/sso/sso1001/rat/delete-session'] button[type=submit]");
        browser.until(
        "瀏覽器登出後返回管理登入",
         "return location.pathname==='/sso/sso1001/index' && !!document.querySelector('#admin-secret');",
    );
    }
}
