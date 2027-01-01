//! A16／A02-A05 來源登錄測試。須序列執行，並提供正式伺服器執行檔、Chromium WebDriver
//! 及可安全重啟的獨立 PostgreSQL 測試服務。
#![cfg(all(feature = "postgres-integration", feature = "e2e-tests"))]

use ring_test::{Browser, Process, required, wait};
use serde_json::json;
use sqlx::{ConnectOptions, PgPool};
use std::{net::TcpStream, path::PathBuf, process::Command};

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
    wait("正式 analytics-features 啟動", || {
        TcpStream::connect(("127.0.0.1", 3100)).ok()
    });
    server
}

/// 讀回已登錄來源及其成功稽核的識別碼，用於確認服務重啟後仍是原有資料。
async fn registrations(pool: &PgPool) -> Vec<(String, String, String)> {
    sqlx::query_as(
        "SELECT s.source_code, s.source_id::text, a.id
         FROM service_source s
         JOIN analytics_account_audit a ON a.target_id = s.source_id::text AND a.actor_id = s.owner_id
         WHERE a.action = 'register_source' AND a.result = 'registered'
         ORDER BY s.source_code, a.id",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn sdm1001_e2e_001_register_from_dashboard_and_read_back_after_restart(pool: PgPool) {
    let restart_postgres = required("RING_ANALYTICS_POSTGRES_RESTART");
    let artifacts = PathBuf::from(required("RING_ARTIFACTS")).join("sdm1001_e2e_001");
    let database = pool.connect_options().to_url_lossy().to_string();
    let server = spawn(&database, &artifacts.join("server.log"));
    let browser = Browser::start("sdm1001_e2e_001", None);
    let login = |password: &str| {
        browser.fill(
            "form[action='/sso/sso1001/rat/create-session'] [name=username]",
            "admin",
        );
        browser.fill(
            "form[action='/sso/sso1001/rat/create-session'] [name=password]",
            password,
        );
        browser.click("form[action='/sso/sso1001/rat/create-session'] button[type=submit]");
    };
    browser.go(&format!("{ORIGIN}/sso/sso1001/index"));
    login("admin");
    browser.until(
        "首次改密與 Email",
        "return location.pathname==='/sso/sso1002/index';",
    );
    for (name, value) in [
        ("current_password", "admin"),
        ("new_password", PASSWORD),
        ("confirm_password", PASSWORD),
        ("email", "sdm1001@example.test"),
    ] {
        browser.fill(
            &format!("form[action='/sso/sso1002/rat/update-password'] [name={name}]"),
            value,
        );
    }
    browser.click("form[action='/sso/sso1002/rat/update-password'] button[type=submit]");
    browser.until(
        "首次改密後必須重登",
        "return location.pathname==='/sso/sso1001/index';",
    );
    login(PASSWORD);
    browser.until(
        "正式 Dashboard",
        "return location.pathname==='/rpt/rpt1001/index';",
    );
    assert_eq!(
        browser.read(
            "return !!document.querySelector('nav[aria-label=功能樹] a[href=\"/sdm/sdm1001/index\"]');",
            json!([])
        ),
        json!(true),
        "A16：正常 Dashboard 應提供認證管理下的來源配對可操作連結"
    );
    browser.click("nav a[href='/sdm/sdm1001/index']");
    browser.until(
        "A16 頁面由真正授權外殼進入",
        "return location.pathname==='/sdm/sdm1001/index' && !!document.querySelector('#register-source');",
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
        ["聊天站甲","ABC","admin","已登錄／未配對","登錄稽核"],
        ["寵物站乙","abc","admin","已登錄／未配對","登錄稽核"]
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
    let saved = registrations(&pool).await;
    assert_eq!(
        saved.iter().map(|row| row.0.as_str()).collect::<Vec<_>>(),
        ["ABC", "abc"]
    );
    let postgres_started_before: String =
        sqlx::query_scalar("SELECT pg_postmaster_start_time()::text")
            .fetch_one(&pool)
            .await
            .unwrap();

    drop(server);
    pool.close().await;
    let status = Command::new(restart_postgres)
        .status()
        .expect("執行 PostgreSQL 測試服務的重啟指令");
    assert!(status.success(), "PostgreSQL 測試服務重啟失敗：{status}");
    let reopened = PgPool::connect(&database).await.unwrap();
    let postgres_started_after: String =
        sqlx::query_scalar("SELECT pg_postmaster_start_time()::text")
            .fetch_one(&reopened)
            .await
            .unwrap();
    assert_ne!(
        postgres_started_before, postgres_started_after,
        "PostgreSQL 須啟動新的主程序"
    );
    assert_eq!(registrations(&reopened).await, saved);
    reopened.close().await;
    println!(
        "SDM1001-E2E-001：PostgreSQL 啟動時間 {postgres_started_before} → {postgres_started_after}，兩筆來源及原成功稽核均可讀回"
    );

    let _server = spawn(&database, &artifacts.join("server-restarted.log"));
    browser.go(&format!("{ORIGIN}/sdm/sdm1001/index"));
    browser.until(
        "PostgreSQL 與 Analytics 重新啟動後仍讀到兩筆",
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
