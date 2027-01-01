#![cfg(all(feature = "postgres-integration", feature = "e2e-tests"))]

use ring_test::Browser;
use ring_test::Process;
use ring_test::required;
use ring_test::wait;
use serde_json::json;
use sqlx::ConnectOptions;
use std::net::TcpStream;
use std::path::PathBuf;

#[sqlx::test(migrations = "./migrations")]
async fn sso1001_e2e_001_expired_report_login_restores_query_and_rejects_external_return(
    pool: sqlx::PgPool,
) {
    let root = PathBuf::from(required("RING_ARTIFACTS")).join("sso1001_e2e_001");
    std::fs::create_dir_all(&root).unwrap();
    let database = pool.connect_options().to_url_lossy().to_string();
    let site_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("target/site")
        .to_string_lossy()
        .into_owned();
    let _server = Process::spawn(
        &required("RING_ANALYTICS_BINARY"),
        &[],
        &[
            ("ANALYTICS_DATABASE_URL", database.clone()),
            ("ANALYTICS_CHAT_TOKEN", "fixture-chat".into()),
            ("ANALYTICS_PET_TOKEN", "fixture-pet".into()),
            ("LEPTOS_SITE_ROOT", site_root),
        ],
        &root.join("server.log"),
    );
    wait("Analytics啟動", || {
        TcpStream::connect(("127.0.0.1", 3100)).ok()
    });
    let b = Browser::start("sso1001_e2e_001", None);
    let login = |pass: &str| {
        b.fill("[name=username]", "admin");
        b.fill("[name=password]", pass);
        b.click("form[action='/sso/sso1001/rat/create-session'] button[type=submit]");
    };
    b.go("http://127.0.0.1:3100/sso/sso1001/index");
    b.until("登入頁載入", "return document.readyState==='complete';");
    // 水合前的點擊不會生效；只在密碼仍隱藏時點擊，避免重複切換。
    b.until(
        "水合後顯示密碼",
        "if(document.querySelector('#analytics-password')?.type==='password')document.querySelector('#analytics-password-visibility')?.click();return document.querySelector('#analytics-password')?.type==='text'&&document.querySelector('#analytics-password-visibility')?.textContent.includes('隱藏密碼');",
    );
    b.click("#analytics-password-visibility");
    b.until(
        "水合後隱藏密碼",
        "return document.querySelector('#analytics-password')?.type==='password'&&document.querySelector('#analytics-password-visibility')?.textContent.includes('顯示密碼');",
    );
    login("admin");
    b.until(
        "首次改密碼",
        "return location.pathname==='/sso/sso1002/index';",
    );
    for (name, value) in [
        ("current_password", "admin"),
        ("new_password", "Synthetic-return-sso1001"),
        ("confirm_password", "Synthetic-return-sso1001"),
        ("email", "sso1001@example.test"),
    ] {
        b.fill(
            &format!("form[action='/sso/sso1002/rat/update-password'] [name={name}]"),
            value,
        );
    }
    b.click("form[action='/sso/sso1002/rat/update-password'] button[type=submit]");
    b.until(
        "改密後登入",
        "return location.pathname==='/sso/sso1001/index';",
    );
    login("Synthetic-return-sso1001");
    b.until(
        "報表入口",
        "return location.pathname==='/rpt/rpt1001/index';",
    );
    sqlx::query("DELETE FROM uac_login_session")
        .execute(&pool)
        .await
        .unwrap();
    let target = "/rpt/rpt1001/index?source=desktop_pet&event_type=%E6%B8%AC%E8%A9%A6%20%25_%26&page_size=25&page=2&start=2026-11-01&end=";
    b.go(&format!("http://127.0.0.1:3100{target}"));
    b.until(
        "過期轉登入",
        "return location.pathname==='/sso/sso1001/index';",
    );
    assert_eq!(
        b.read(
            "return document.querySelector('input[name=next]')?.value;",
            json!([])
        ),
        json!(target)
    );
    login("incorrect-password");
    b.until(
        "錯誤保留查詢",
        "return !!document.querySelector('[role=alert]')?.textContent.trim();",
    );
    assert_eq!(
        b.read(
            "return document.querySelector('input[name=next]').value;",
            json!([])
        ),
        json!(target)
    );
    tokio::time::sleep(std::time::Duration::from_secs(16)).await;
    login("Synthetic-return-sso1001");
    b.until(
        "返回原報表",
        "return location.pathname==='/rpt/rpt1001/index';",
    );
    assert_eq!(b.read("const p=new URLSearchParams(location.search);return [p.get('source'),p.get('event_type'),p.get('page_size'),p.get('start'),p.get('end')];",json!([])),json!(["desktop_pet","測試 %_&","25","2026-11-01",""]));
    assert_eq!(b.read("return [document.querySelector('#report-start').value,document.querySelector('#report-end').value];",json!([])),json!(["2026-11-01",""]));
    b.go("http://127.0.0.1:3100/sso/sso1001/index?next=https%3A%2F%2Fevil.example");
    assert_eq!(
        b.read(
            "return document.querySelector('input[name=next]')?.value||'';",
            json!([])
        ),
        json!("")
    );
    b.save("restored-report");
}
