// A16 / A02-A05. Requires PostgreSQL fixture, real analytics-server and Chromium WebDriver.
// Run serially (the server binds 127.0.0.1:3100). No product database.
#![cfg(all(feature = "postgres-integration", feature = "e2e-tests"))]

use ring_test::{Browser, Process, required, wait};
use serde_json::json;
use sqlx::ConnectOptions;
use std::{net::TcpStream, path::PathBuf};

const ORIGIN: &str = "http://127.0.0.1:3100";
const PASSWORD: &str = "Synthetic-Source104-safe";

fn spawn(database: &str, log: &std::path::Path) -> Process {
    assert!(
        TcpStream::connect(("127.0.0.1", 3100)).is_err(),
        "port already occupied"
    );
    let server = Process::spawn(
        &required("RING_ANALYTICS_BINARY"),
        &[],
        &[
            ("ANALYTICS_DATABASE_URL", database.into()),
            ("ANALYTICS_CHAT_TOKEN", "fixture-chat-token".into()),
            ("ANALYTICS_PET_TOKEN", "fixture-pet-token".into()),
        ],
        log,
    );
    wait("正式 analytics-server 啟動", || {
        TcpStream::connect(("127.0.0.1", 3100)).ok()
    });
    server
}

#[sqlx::test(migrations = "./migrations")]
async fn src1001_e2e_001_register_from_dashboard_and_read_back_after_restart(pool: sqlx::PgPool) {
    let artifacts = PathBuf::from(required("RING_ARTIFACTS")).join("src1001_e2e_001");
    let database = pool.connect_options().to_url_lossy().to_string();
    let server = spawn(&database, &artifacts.join("server.log"));
    let browser = Browser::start("src1001_e2e_001", None);
    let login = |password: &str| {
        browser.fill("form[action='/login'] [name=username]", "admin");
        browser.fill("form[action='/login'] [name=password]", password);
        browser.click("form[action='/login'] button[type=submit]");
    };
    browser.go(&format!("{ORIGIN}/login"));
    login("admin");
    browser.until(
        "首次改密與 Email",
        "return location.pathname==='/change-password';",
    );
    for (name, value) in [
        ("current_password", "admin"),
        ("new_password", PASSWORD),
        ("confirm_password", PASSWORD),
        ("email", "src1001@example.test"),
    ] {
        browser.fill(
            &format!("form[action='/change-password'] [name={name}]"),
            value,
        );
    }
    browser.click("form[action='/change-password'] button[type=submit]");
    browser.until("首次改密後必須重登", "return location.pathname==='/login';");
    login(PASSWORD);
    browser.until("正式 Dashboard", "return location.pathname==='/dashboard';");
    assert_eq!(
        browser.read(
            "return !!document.querySelector('nav[aria-label=功能樹] a[href=\"/sources\"]');",
            json!([])
        ),
        json!(true),
        "A16：正常 Dashboard 應提供認證管理下的來源配對可操作連結"
    );
    browser.click("nav a[href='/sources']");
    browser.until(
        "A16 頁面由真正授權外殼進入",
        "return location.pathname==='/sources' && !!document.querySelector('#register-source');",
    );
    assert_eq!(
        browser.read(
            "return !!document.querySelector('#sources-empty');",
            json!([])
        ),
        json!(true)
    );
    browser.save("來源清單空狀態");

    for (name, code, count) in [("聊天站甲", "ABC", 1), ("寵物站乙", "abc", 2)] {
        browser.fill("#register-source [name=display_name]", name);
        browser.fill("#register-source [name=source_code]", code);
        browser.click("#register-source button[type=submit]");
        browser.until("提交後清單標出真正的 UUID", &format!(
            "return /^#source-[0-9a-f-]{{36}}$/.test(location.hash) && document.querySelectorAll('#source-registry tbody tr').length==={count};"
        ));
        assert_eq!(
            browser.read(
                "return document.querySelector(location.hash).cells[1].textContent;",
                json!([])
            ),
            json!(code)
        );
    }
    assert_eq!(browser.read("return Array.from(document.querySelectorAll('#source-registry tbody tr'), r=>Array.from(r.cells,c=>c.textContent));", json!([])), json!([
        ["聊天站甲","ABC","admin","已登錄／未配對"],
        ["寵物站乙","abc","admin","已登錄／未配對"]
    ]));
    browser.fill("#register-source [name=display_name]", "不應被保存");
    browser.fill("#register-source [name=source_code]", "ABC");
    browser.click("#register-source button[type=submit]");
    browser.until(
        "相同代碼有明確錯誤且保留草稿",
        "return !!document.querySelector('#source-registration-error');",
    );
    assert_eq!(
        browser.read(
            "return document.querySelector('#register-source [name=source_code]').value;",
            json!([])
        ),
        json!("ABC")
    );
    let audited: i64=sqlx::query_scalar(
        "SELECT count(*) FROM service_source s JOIN analytics_account_audit a ON a.target_id=s.source_id::text AND a.actor_id=s.owner_id WHERE a.action='register_source' AND a.result='registered'",
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(audited, 2);

    drop(server);
    let _server = spawn(&database, &artifacts.join("server-restarted.log"));
    browser.go(&format!("{ORIGIN}/sources"));
    browser.until(
        "同一個 PostgreSQL 重新啟動 server 後仍讀到兩筆",
        "return document.querySelectorAll('#source-registry tbody tr').length===2;",
    );
    assert_eq!(browser.read("return document.querySelectorAll('#source-registry tbody tr')[0].cells[1].textContent+','+document.querySelectorAll('#source-registry tbody tr')[1].cells[1].textContent;",json!([])),json!("ABC,abc"));
    for (width, name) in [(1366, "重啟後桌面"), (390, "重啟後窄窗")] {
        browser
            .call("POST", "/window/rect", json!({"width":width,"height":900}))
            .unwrap();
        assert_eq!(browser.read("return document.documentElement.scrollWidth<=innerWidth && !!document.querySelector('#register-source');",json!([])), json!(true));
        browser.save(name);
    }
}
