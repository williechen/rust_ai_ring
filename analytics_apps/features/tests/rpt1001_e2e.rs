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
async fn rpt1001_e2e_001_invalid_dates_can_be_corrected_without_losing_fuzzy_filters(
    pool: sqlx::PgPool,
) {
    let root = PathBuf::from(required("RING_ARTIFACTS")).join("rpt1001_e2e_001");
    std::fs::create_dir_all(&root).unwrap();
    let database = pool.connect_options().to_url_lossy().to_string();
    let _server = Process::spawn(
        &required("RING_ANALYTICS_BINARY"),
        &[],
        &[
            ("ANALYTICS_DATABASE_URL", database.clone()),
            ("ANALYTICS_CHAT_TOKEN", "fixture-chat".into()),
            ("ANALYTICS_PET_TOKEN", "fixture-pet".into()),
        ],
        &root.join("server.log"),
    );
    wait("Analytics啟動", || {
        TcpStream::connect(("127.0.0.1", 3100)).ok()
    });
    let b = Browser::start("rpt1001_e2e_001", None);
    let login = |pass: &str| {
        b.fill("[name=username]", "admin");
        b.fill("[name=password]", pass);
        b.click("form[action='/sso/sso1001/rat/create-session'] button[type=submit]");
    };
    b.go("http://127.0.0.1:3100/sso/sso1001/index");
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

    sqlx::query("INSERT INTO product_events(source_app,event_id,schema_version,event_type,occurred_at) VALUES('desktop_pet',$1,1,'pet.sleep.started','2026-11-25T00:00:00Z')").bind(uuid::Uuid::new_v4().to_string()).execute(&pool).await.unwrap();
    b.go("http://127.0.0.1:3100/rpt/rpt1001/index?source=desktop_pet&event_type=SLEEP&page_size=25&start=2026-11-20&end=2026-11-01");
    b.until(
        "錯誤頁可直接修正",
        "return !!document.querySelector('form[aria-label=\"修正日期查詢\"]');",
    );
    assert_eq!(b.read("return ['source','event_type','page_size','start','end'].map(k=>document.querySelector('[name='+k+']').value);",json!([])),json!(["desktop_pet","SLEEP","25","2026-11-20","2026-11-01"]));
    for (width, label) in [(1366, "修正日期桌面"), (390, "修正日期窄窗")] {
        b.call("POST", "/window/rect", json!({"width":width,"height":900}))
            .unwrap();
        b.until(
            "控制項已配置",
            "return document.querySelector('#report-start').getBoundingClientRect().height>0;",
        );
        assert!(b.read("const h=['event-type','report-start','report-end'].map(k=>document.getElementById(k).getBoundingClientRect().height);return Math.max(...h)-Math.min(...h)<1&&document.documentElement.scrollWidth<=innerWidth;",json!([])).as_bool().unwrap());
        b.save(label);
    }
    b.fill("#report-end", "");
    b.click("form[aria-label='修正日期查詢'] button");
    b.until(
        "單邊日期重查",
        "return document.title!=='日期範圍無效'&&!!document.querySelector('#report-start');",
    );
    assert_eq!(b.read("return [document.querySelector('#event-type').value,document.querySelector('#report-start').value,document.querySelector('#report-end').value,location.hash];",json!([])),json!(["SLEEP","2026-11-20","",""]));
    assert!(
        b.read(
            "return document.body.textContent.includes('1 筆已提交事件');",
            json!([])
        )
        .as_bool()
        .unwrap()
    );
    b.go("http://127.0.0.1:3100/rpt/rpt1001/index?source=desktop_pet&event_type=%E6%B8%AC%E8%A9%A6%20%25_%26&page_size=25&start=2026-11-20&end=2026-11-01");
    b.until(
        "保留字面查詢",
        "return !!document.querySelector('form[aria-label=\"修正日期查詢\"]');",
    );
    assert_eq!(
        b.read(
            "return document.querySelector('#event-type').value;",
            json!([])
        ),
        json!("測試 %_&")
    );
    b.click("a.report-export");
    b.until(
        "清除日期返回",
        "return document.title!=='日期範圍無效'&&!!document.querySelector('#report-start');",
    );
    assert_eq!(b.read("return [document.querySelector('#event-type').value,document.querySelector('#report-start').value,document.querySelector('#report-end').value,location.hash];",json!([])),json!(["測試 %_&","","",""]));
    b.save("完成");
}

#[sqlx::test(migrations = "./migrations")]
async fn rpt1001_e2e_002_forbidden_source_returns_to_authorized_report_without_leak(
    pool: sqlx::PgPool,
) {
    let root = PathBuf::from(required("RING_ARTIFACTS")).join("rpt1001_e2e_002");
    std::fs::create_dir_all(&root).unwrap();
    let database = pool.connect_options().to_url_lossy().to_string();
    let start = |log: &str| {
        let server = Process::spawn(
            &required("RING_ANALYTICS_BINARY"),
            &[],
            &[
                ("ANALYTICS_DATABASE_URL", database.clone()),
                ("ANALYTICS_CHAT_TOKEN", "fixture-chat".into()),
                ("ANALYTICS_PET_TOKEN", "fixture-pet".into()),
            ],
            &root.join(log),
        );
        wait("Analytics 啟動", || {
            TcpStream::connect(("127.0.0.1", 3100)).ok()
        });
        server
    };
    let server = start("server.log");
    let b = Browser::start("rpt1001_e2e_002", None);
    let login = |pass: &str| {
        b.fill("[name=username]", "admin");
        b.fill("[name=password]", pass);
        b.click("form[action='/sso/sso1001/rat/create-session'] button[type=submit]");
    };
    b.go("http://127.0.0.1:3100/sso/sso1001/index");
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

    sqlx::query("INSERT INTO uac_user_acl(user_id,acl_id,acl_filter,created_at) SELECT id,'analytics-chat-read','deny',now() FROM uac_user WHERE lower(user_acnt)='admin'").execute(&pool).await.unwrap();
    b.call("POST", "/timeouts", json!({"script":15000}))
        .unwrap();
    let event_ids = [uuid::Uuid::new_v4(), uuid::Uuid::new_v4()];
    let payload = |source, id, kind| {
        json!({
            "schema_version": 1, "source_app": source, "event_id": id,
            "event_type": kind, "occurred_at": "2026-11-26T00:00:00Z"
        })
    };
    let pet = payload("desktop_pet", event_ids[0], "pet.sleep.started");
    let chat = payload("web_chat", event_ids[1], "private.chat.event");
    let ingest = |token: Option<&str>, event: &serde_json::Value| {
        b.call("POST", "/execute/async", json!({
             "script": "const done=arguments[arguments.length-1];const [token,event]=arguments;const headers={'Content-Type':'application/json'};if(token)headers.Authorization='Bearer '+token;fetch('/evi/evi1001/rat/create-event',{method:'POST',headers,body:JSON.stringify(event)}).then(r=>done(r.status),e=>done(String(e)));",
             "args": [token,event]
        })).unwrap()
    };
    assert_eq!(
        ingest(None, &pet),
        json!(401),
        "人員 Cookie 不提供機器攝取權限"
    );
    assert_eq!(ingest(Some("fixture-pet"), &pet), json!(201));
    assert_eq!(ingest(Some("fixture-pet"), &pet), json!(200));
    let conflict = payload("desktop_pet", event_ids[0], "pet.wake.started");
    assert_eq!(ingest(Some("fixture-pet"), &conflict), json!(409));
    assert_eq!(ingest(Some("fixture-chat"), &chat), json!(201));
    let event_rows =
        "SELECT source_app,event_id::text,event_type FROM product_events ORDER BY source_app";
    let before = sqlx::query_as::<_, (String, String, String)>(event_rows)
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(
        before,
        [
            (
                "desktop_pet".into(),
                event_ids[0].to_string(),
                "pet.sleep.started".into()
            ),
            (
                "web_chat".into(),
                event_ids[1].to_string(),
                "private.chat.event".into()
            ),
        ],
    );
    b.go("http://127.0.0.1:3100/rpt/rpt1001/index?source=web_chat");
    b.until(
        "無權限頁可恢復",
        "return !!document.querySelector('a[href=\"/rpt/rpt1001/index\"]');",
    );
    assert_eq!(
        b.read("return document.title;", json!([])),
        json!("無法檢視此來源")
    );
    assert_eq!(
        b.read(
            "return document.body.textContent.includes('private.chat.event');",
            json!([])
        ),
        json!(false)
    );
    b.call("POST", "/timeouts", json!({"script":15000}))
        .unwrap();
    // 瀏覽器非同步腳本只傳送請求；授權判斷及資料讀寫仍經過真正的伺服器與 PostgreSQL。
    let denied=b.call("POST","/execute/async",json!({"script":"const done=arguments[arguments.length-1];Promise.all(['/rpt/rpt1001/index?source=web_chat','/rpt/rpt1001/rat/read-summary/web_chat','/rpt/rpt1001/rat/export-summary/web_chat'].map(url=>fetch(url).then(async r=>[r.status,(await r.text()).includes('private.chat.event')]))).then(done);","args":[]})).unwrap();
    assert_eq!(denied, json!([[403, false], [403, false], [403, false]]));
    b.save("無來源權限");
    b.click("a[href='/rpt/rpt1001/index']");
    b.until(
        "返回已授權來源",
        "return !!document.querySelector('select[name=source]');",
    );
    assert_eq!(
        b.read(
            "return document.querySelector('select[name=source]').value;",
            json!([])
        ),
        json!("desktop_pet")
    );
    assert_eq!(
        b.read(
            "return document.body.textContent.includes('private.chat.event');",
            json!([])
        ),
        json!(false)
    );
    assert!(
        b.read(
            "return document.body.textContent.includes('1 筆已提交事件');",
            json!([])
        )
        .as_bool()
        .unwrap()
    );
    let started_before: String = sqlx::query_scalar("SELECT pg_postmaster_start_time()::text")
        .fetch_one(&pool)
        .await
        .unwrap();
    drop(server);
    pool.close().await;
    let restart = std::process::Command::new(required("RING_ANALYTICS_POSTGRES_RESTART"))
        .status()
        .expect("執行隔離 PostgreSQL 服務重啟");
    assert!(restart.success());
    let pool = sqlx::PgPool::connect(&database).await.unwrap();
    let started_after: String = sqlx::query_scalar("SELECT pg_postmaster_start_time()::text")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_ne!(started_before, started_after, "須為 PostgreSQL 主程序重啟");
    assert_eq!(
        sqlx::query_as::<_, (String, String, String)>(event_rows)
            .fetch_all(&pool)
            .await
            .unwrap(),
        before,
        "重啟後只讀回原事件和原識別碼"
    );
    let _server = start("server-restarted.log");
    b.go("http://127.0.0.1:3100/rpt/rpt1001/index?source=desktop_pet");
    b.until("重啟後報表讀回授權事件", "return document.querySelector('select[name=source]')?.value==='desktop_pet'&&document.body.textContent.includes('1 筆已提交事件');");
    assert_eq!(
        b.read(
            "return document.body.textContent.includes('private.chat.event');",
            json!([])
        ),
        json!(false)
    );
    b.save("重啟後報表與來源範圍");

    // 移除最後一個來源授權後，不得形成返回迴圈或洩漏資料。
    sqlx::query("INSERT INTO uac_user_acl(user_id,acl_id,acl_filter,created_at) SELECT id,'analytics-pet-read','deny',now() FROM uac_user WHERE lower(user_acnt)='admin'").execute(&pool).await.unwrap();
    b.go("http://127.0.0.1:3100/rpt/rpt1001/index");
    b.until("所有來源未授權明示","return document.title==='無法檢視此來源'&&document.body.textContent.includes('請聯絡管理員');");
    b.save("全部未授權");
}

#[sqlx::test(migrations = "./migrations")]
async fn rpt1001_e2e_003_invalid_pagination_is_correctable_with_fuzzy_date_context(
    pool: sqlx::PgPool,
) {
    let root = PathBuf::from(required("RING_ARTIFACTS")).join("rpt1001_e2e_003");
    std::fs::create_dir_all(&root).unwrap();
    let database = pool.connect_options().to_url_lossy().to_string();
    let _server = Process::spawn(
        &required("RING_ANALYTICS_BINARY"),
        &[],
        &[
            ("ANALYTICS_DATABASE_URL", database.clone()),
            ("ANALYTICS_CHAT_TOKEN", "fixture-chat".into()),
            ("ANALYTICS_PET_TOKEN", "fixture-pet".into()),
        ],
        &root.join("server.log"),
    );
    wait("Analytics啟動", || {
        TcpStream::connect(("127.0.0.1", 3100)).ok()
    });
    let b = Browser::start("rpt1001_e2e_003", None);
    let login = |pass: &str| {
        b.fill("[name=username]", "admin");
        b.fill("[name=password]", pass);
        b.click("form[action='/sso/sso1001/rat/create-session'] button[type=submit]");
    };
    b.go("http://127.0.0.1:3100/sso/sso1001/index");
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

    sqlx::query("INSERT INTO product_events(source_app,event_id,schema_version,event_type,occurred_at) VALUES('desktop_pet',$1,1,'pet.sleep.started','2026-11-27T00:00:00Z')").bind(uuid::Uuid::new_v4().to_string()).execute(&pool).await.unwrap();
    b.go("http://127.0.0.1:3100/rpt/rpt1001/index?source=desktop_pet&event_type=SLEEP&page=0&page_size=25&start=2026-11-20&end=");
    b.until(
        "分頁錯誤可修正",
        "return !!document.querySelector('form[aria-label=\"修正分頁查詢\"]');",
    );
    assert_eq!(b.read("return ['source','event_type','page','page_size','start','end'].map(k=>document.querySelector('[name='+k+']').value);",json!([])),json!(["desktop_pet","SLEEP","1","25","2026-11-20",""]));
    for (width, label) in [(1366, "分頁修正桌面"), (390, "分頁修正窄窗")] {
        b.call("POST", "/window/rect", json!({"width":width,"height":900}))
            .unwrap();
        assert!(b.read("const h=['event-type','report-start','report-end','report-page','report-page-size'].map(k=>document.getElementById(k).getBoundingClientRect().height);return Math.max(...h)-Math.min(...h)<1&&document.documentElement.scrollWidth<=innerWidth;",json!([])).as_bool().unwrap());
        b.save(label);
    }
    b.click("form[aria-label='修正分頁查詢'] button");
    b.until("修正分頁成功","return document.title!=='分頁條件無效'&&document.body.textContent.includes('1 筆已提交事件');");
    assert_eq!(b.read("return [document.querySelector('#event-type').value,document.querySelector('#report-start').value,location.hash];",json!([])),json!(["SLEEP","2026-11-20",""]));
    b.go("http://127.0.0.1:3100/rpt/rpt1001/index?source=desktop_pet&event_type=SLEEP&page=1&page_size=9");
    b.until(
        "無效筆數可修正",
        "return !!document.querySelector('form[aria-label=\"修正分頁查詢\"]');",
    );
    assert_eq!(
        b.read(
            "return document.querySelector('[name=page_size]').value;",
            json!([])
        ),
        json!("10")
    );
    b.click("form[aria-label='修正分頁查詢'] button");
    b.until("筆數修正成功","return document.title!=='分頁條件無效'&&document.body.textContent.includes('1 筆已提交事件');");
    b.save("完成");
}

#[sqlx::test(migrations = "./migrations")]
async fn rpt1001_e2e_004_invalid_text_is_correctable_without_scope_loss_or_cookie_renewal(
    pool: sqlx::PgPool,
) {
    let root = PathBuf::from(required("RING_ARTIFACTS")).join("rpt1001_e2e_004");
    std::fs::create_dir_all(&root).unwrap();
    let database = pool.connect_options().to_url_lossy().to_string();
    let _server = Process::spawn(
        &required("RING_ANALYTICS_BINARY"),
        &[],
        &[
            ("ANALYTICS_DATABASE_URL", database.clone()),
            ("ANALYTICS_CHAT_TOKEN", "fixture-chat".into()),
            ("ANALYTICS_PET_TOKEN", "fixture-pet".into()),
        ],
        &root.join("server.log"),
    );
    wait("Analytics啟動", || {
        TcpStream::connect(("127.0.0.1", 3100)).ok()
    });
    let b = Browser::start("rpt1001_e2e_004", None);
    let login = |pass: &str| {
        b.fill("[name=username]", "admin");
        b.fill("[name=password]", pass);
        b.click("form[action='/sso/sso1001/rat/create-session'] button[type=submit]");
    };
    b.go("http://127.0.0.1:3100/sso/sso1001/index");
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

    sqlx::query("INSERT INTO product_events(source_app,event_id,schema_version,event_type,occurred_at) VALUES('desktop_pet',$1,1,'pet.sleep.started','2026-11-27T00:00:00Z')").bind(uuid::Uuid::new_v4().to_string()).execute(&pool).await.unwrap();
    b.call("POST", "/timeouts", json!({"script":15000}))
        .unwrap();
    let path = format!(
        "/rpt/rpt1001/index?source=desktop_pet&event_type={}&page_size=25&start=2026-11-20&end=",
        "a".repeat(129)
    );
    let cookies = b.call("GET", "/cookie", json!({})).unwrap();
    let cookie = cookies
        .as_array()
        .unwrap()
        .iter()
        .map(|v| {
            format!(
                "{}={}",
                v["name"].as_str().unwrap(),
                v["value"].as_str().unwrap()
            )
        })
        .collect::<Vec<_>>()
        .join("; ");
    let headers = std::process::Command::new("curl")
        .args([
            "--silent",
            "--show-error",
            "--max-time",
            "10",
            "--dump-header",
            "-",
            "--output",
            "/dev/null",
            "--header",
            &format!("Cookie: {cookie}"),
            &format!("http://127.0.0.1:3100{path}"),
        ])
        .output()
        .unwrap();
    assert!(headers.status.success());
    let headers = String::from_utf8(headers.stdout).unwrap().to_lowercase();
    assert!(headers.starts_with("http/1.1 400"));
    assert!(
        !headers.contains("set-cookie:"),
        "拒絕文字查詢不得送出續期Cookie"
    );
    let rejected=b.call("POST","/execute/async",json!({"script":"const done=arguments[arguments.length-1];fetch(arguments[0]).then(async r=>done([r.status,r.headers.get('set-cookie'),await r.text()]));","args":[path]})).unwrap();
    assert_eq!(rejected[0], json!(400));
    assert!(rejected[2].as_str().unwrap().contains("修正文字查詢"));
    // 瀏覽器不會揭露 Set-Cookie，因此另以原始 HTTP 標頭及資料庫到期值核對續期。
    let before: Vec<String> =
        sqlx::query_scalar("SELECT expires_at::text FROM uac_login_session ORDER BY token_hash")
            .fetch_all(&pool)
            .await
            .unwrap();
    b.go(&format!("http://127.0.0.1:3100{path}"));
    b.until(
        "文字錯誤可修正",
        "return !!document.querySelector('form[aria-label=\"修正文字查詢\"]');",
    );
    assert_eq!(b.read("return ['source','event_type','page_size','start','end'].map(k=>document.querySelector('[name='+k+']').value);",json!([])),json!(["desktop_pet","a".repeat(129),"25","2026-11-20",""]));
    let after: Vec<String> =
        sqlx::query_scalar("SELECT expires_at::text FROM uac_login_session ORDER BY token_hash")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(before, after, "無效文字不能延長session");
    for width in [1366, 390] {
        b.call("POST", "/window/rect", json!({"width":width,"height":900}))
            .unwrap();
        assert!(b.read("const h=['event-type','report-start','report-end'].map(k=>document.getElementById(k).getBoundingClientRect().height);return Math.max(...h)-Math.min(...h)<1&&document.documentElement.scrollWidth<=innerWidth;",json!([])).as_bool().unwrap());
        b.save(&format!("文字修正{width}"));
    }
    b.fill("#event-type", "SLEEP");
    b.click("form[aria-label='修正文字查詢'] button");
    b.until("重新模糊查詢成功","return document.body.textContent.includes('1 筆已提交事件')&&!!document.querySelector('#event-type');");
    assert_eq!(b.read("return [document.querySelector('#event-type').value,document.querySelector('#report-start').value,location.hash];",json!([])),json!(["SLEEP","2026-11-20",""]));
    b.click(".daily-report details summary");
    b.until(
        "單日匯出入口載入",
        "return !!document.querySelector('[aria-label=\"匯出 2026-11-27 CSV\"]');",
    );
    let exported=b.call("POST","/execute/async",json!({
        "script":"const done=arguments[arguments.length-1];const link=document.querySelector('[aria-label=\"匯出 2026-11-27 CSV\"]');fetch(link.href).then(async r=>done([r.status,r.headers.get('content-disposition'),await r.text(),new URL(link.href).searchParams.get('event_type')]));",
        "args":[]
    })).unwrap();
    assert_eq!(exported[0], json!(200));
    assert_eq!(
        exported[1],
        json!("attachment; filename=\"analytics-desktop_pet-daily.csv\"")
    );
    assert_eq!(exported[3], json!("SLEEP"));
    assert_eq!(exported[2].as_str().unwrap().lines().count(), 2);
    assert!(
        exported[2]
            .as_str()
            .unwrap()
            .contains(",\"2026-11-27\",1,\r\n")
    );
    let zero_toggle = "#report-hide-zero-days";
    b.until(
        "每日明細提供只顯示有事件的日期",
        "return !!document.querySelector('#report-hide-zero-days');",
    );
    let url = b.read("return location.href;", json!([]));
    b.click(zero_toggle);
    b.until(
        "切換後只顯示有事件的日期",
        "const rows=[...document.querySelectorAll('.daily-report details tbody tr')]; const shown=rows.filter(row=>getComputedStyle(row).display!=='none'); return rows.length>1&&shown.length===1&&!!shown[0].querySelector('[data-report-day=\"2026-11-27\"]');",
    );
    b.until(
        "切換後說明實際隱藏的零事件日期筆數",
        "const rows=document.querySelectorAll('.daily-report details .daily-empty-date'); const note=document.querySelector('.daily-hidden-date-count'); return rows.length>0&&note?.checkVisibility()&&note.textContent.includes(String(rows.length));",
    );
    assert_eq!(b.read("return location.href;", json!([])), url);
    b.click(zero_toggle);
    b.until(
        "關閉切換後恢復零事件日期",
        "return [...document.querySelectorAll('.daily-report details tbody tr')].filter(row=>getComputedStyle(row).display!=='none').length>1&&document.querySelector('.daily-hidden-date-count')?.checkVisibility()===false;",
    );
    let table_day = ".daily-report details tbody a[data-report-day='2026-11-27']";
    b.until(
        "每日明細日期可查看單日報表",
        &format!("return !!document.querySelector({});", json!(table_day)),
    );
    b.click(table_day);
    b.until(
        "單日報表保留來源與模糊文字",
        "const p=new URL(location.href).searchParams;return p.get('source')==='desktop_pet'&&p.get('event_type')==='SLEEP'&&p.get('start')==='2026-11-27'&&p.get('end')==='2026-11-28'&&p.get('page')==='1'&&p.get('page_size')==='25'&&document.body.textContent.includes('1 筆已提交事件');",
    );
    b.go("http://127.0.0.1:3100/rpt/rpt1001/index?source=desktop_pet&event_type=SLEEP&start=2026-11-24&end=2026-11-26");
    b.click(".daily-report details summary");
    b.click(zero_toggle);
    b.until(
        "啟用只顯示有事件的日期後說明本範圍零筆",
        "return document.querySelector('.daily-no-events')?.checkVisibility()===true;",
    );
    b.click(zero_toggle);
    b.until(
        "重新顯示零值列且隱藏提示",
        "return document.querySelector('.daily-no-events')?.checkVisibility()===false&&document.querySelector('.daily-report details tbody tr')?.checkVisibility()===true;",
    );
    b.go("http://127.0.0.1:3100/rpt/rpt1001/index?source=desktop_pet&event_type=SL%00EEP&page_size=25&start=2026-11-20");
    b.until(
        "NUL提供可修正草稿",
        "return !!document.querySelector('form[aria-label=\"修正文字查詢\"]');",
    );
    assert_eq!(
        b.read(
            "return document.querySelector('#event-type').value;",
            json!([])
        ),
        json!("SLEEP")
    );
    b.save("NUL修正草稿");

    let (older_start, older_end): (String, String) = sqlx::query_as(
        "UPDATE product_events
         SET occurred_at = CURRENT_TIMESTAMP - interval '10 days'
         WHERE source_app = 'desktop_pet' AND event_type = 'pet.sleep.started'
         RETURNING (occurred_at AT TIME ZONE 'UTC')::date::text,
                   ((occurred_at AT TIME ZONE 'UTC')::date + 1)::text",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO product_events(source_app,event_id,schema_version,event_type,occurred_at)
         VALUES('desktop_pet',$1,1,'pet.sleep.started',CURRENT_TIMESTAMP)",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .execute(&pool)
    .await
    .unwrap();
    let recent_week_path = "http://127.0.0.1:3100/rpt/rpt1001/index?source=desktop_pet&event_type=SL%00EEP&page_size=25&range=week";
    let correction = "form[aria-label='修正文字查詢']";
    b.go(recent_week_path);
    assert_eq!(
        b.read(
            "return document.querySelector('input[name=range]')?.checked ?? false;",
            json!([])
        ),
        json!(true),
        "修正文字時應保留原本的最近 7 天"
    );
    b.click(&format!("{correction} button"));
    b.until(
        "僅查得週內事件",
        "return new URLSearchParams(location.search).get('range') === 'week' && document.querySelector('.summary-count')?.textContent.includes('1 筆已提交事件');",
    );

    b.go(recent_week_path);
    b.click("input[name=range]");
    b.fill("#report-start", &older_start);
    b.fill("#report-end", &older_end);
    b.click(&format!("{correction} button"));
    b.until(
        "改用明確日期後僅查得舊事件",
        "return !new URLSearchParams(location.search).has('range') && document.querySelector('.summary-count')?.textContent.includes('1 筆已提交事件');",
    );
    assert_eq!(
        b.read(
            "return ['start','end'].map(k=>document.querySelector('input[name='+k+']').value);",
            json!([])
        ),
        json!([older_start, older_end])
    );
}
