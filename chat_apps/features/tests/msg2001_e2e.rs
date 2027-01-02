#![cfg(all(feature = "ssr", feature = "e2e-tests"))]

use ring_test::Browser;
use ring_test::Process;
use ring_test::required;
use ring_test::wait;
use serde_json::json;
use sqlx::ConnectOptions;
use std::net::TcpStream;
use std::path::PathBuf;

#[sqlx::test(migrations = "./migrations")]
async fn msg2001_e2e_001_reconnect_keeps_draft_recovers_history_and_rechecks_session(
    pool: sqlx::SqlitePool,
) {
    let root = PathBuf::from(required("RING_ARTIFACTS")).join("msg2001_e2e_001");
    std::fs::create_dir_all(&root).unwrap();
    let options = pool.connect_options();
    let database = options
        .as_ref()
        .clone()
        .filename(std::path::absolute(options.get_filename()).unwrap())
        .to_url_lossy()
        .to_string();
    let env = [
        ("CHAT_DATABASE_URL", database.clone()),
        ("LEPTOS_SITE_ROOT", required("RING_CHAT_SITE")),
        ("LEPTOS_OUTPUT_NAME", "rust_ai_chat".into()),
        ("LEPTOS_SITE_PKG_DIR", "pkg".into()),
        ("LEPTOS_SITE_ADDR", "127.0.0.1:3000".into()),
    ];
    let start = || {
        Process::spawn(
            &required("RING_CHAT_BINARY"),
            &[],
            &env,
            &root.join("server.log"),
        )
    };
    let mut server = Some(start());
    wait("Chat啟動", || {
        TcpStream::connect(("127.0.0.1", 3000)).ok()
    });
    let room = uuid::Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO codemap(category,code,value) VALUES('room_category','msg2001_e2e','測試分類')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO rooms(id,category_room_id,name,desc,created_at,updated_at) VALUES(?,'msg2001_e2e','測試房間','',CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)").bind(&room).execute(&pool).await.unwrap();
    let b = Browser::start("msg2001_e2e_001", None);
    b.go("http://127.0.0.1:3000/mbr/mbr2001/index");
    for (name, value) in [
        ("username", "rust_msg2001"),
        ("password", "Synthetic-reconnect-msg2001"),
        ("display_name", "測試會員"),
        ("email", "rust_msg2001@example.test"),
    ] {
        b.fill(&format!("[name={name}]"), value);
    }
    b.click("form[action='/mbr/mbr2001/rat/create-member'] button");
    b.until(
        "註冊完成",
        "return location.pathname==='/mbr/mbr2001/complete';",
    );
    b.go(&format!(
        "http://127.0.0.1:3000/sso/sso2001/index?next=%2Fmsg%2Fmsg2001%2Froom%2F{room}"
    ));
    b.until(
        "登入表單水合",
        "return !!document.querySelector('form[action=\"/sso/sso2001/rat/create-session\"] button');",
    );
    b.fill("[name=username]", "rust_msg2001");
    b.fill("[name=password]", "Synthetic-reconnect-msg2001");
    b.click("form[action='/sso/sso2001/rat/create-session'] button");
    b.until("房間連線成功","return !!document.querySelector('.chat-composer textarea')&&document.querySelector('.conversation-heading').textContent.includes('已連線');");
    b.fill(".chat-composer textarea", "斷線前的送出狀態");
    b.click(".chat-composer button");
    b.until(
        "已顯示送出結果",
        "return document.querySelector('.composer-help[role=status]').textContent.includes('已提交傳送');",
    );
    b.until(
        "斷線前訊息已顯示",
        "return document.querySelector('.message-history').textContent.includes('斷線前的送出狀態');",
    );
    let original_id: String = sqlx::query_scalar(
        "SELECT id FROM messages WHERE room_id=? AND content='斷線前的送出狀態'",
    )
    .bind(&room)
    .fetch_one(&pool)
    .await
    .expect("正常 WebSocket 送出的訊息必須已提交至 SQLite");
    b.fill(".chat-composer textarea", "離線後仍保留的草稿");
    drop(server.take());
    b.until(
        "重新連線入口",
        "return !!document.querySelector('[data-action=reconnect]');",
    );
    assert!(
        b.read(
            "return document.querySelector('.composer-help[role=status]').textContent;",
            json!([])
        )
        .as_str()
        .unwrap()
        .contains("已提交傳送")
    );
    assert_eq!(
        b.read(
            "return document.querySelector('.chat-composer textarea').value;",
            json!([])
        ),
        json!("離線後仍保留的草稿")
    );
    sqlx::query("INSERT INTO messages(id,room_id,author_kind,content) VALUES(?,?,'anonymous_user','離線時已提交的歷史')").bind(uuid::Uuid::new_v4().to_string()).bind(&room).execute(&pool).await.unwrap();
    server = Some(start());
    wait("Chat重啟", || {
        TcpStream::connect(("127.0.0.1", 3000)).ok()
    });
    b.click("[data-action=reconnect]");
    b.until("重連及補讀歷史","return document.querySelector('.conversation-heading').textContent.includes('已連線')&&document.querySelector('.message-history').textContent.includes('離線時已提交的歷史');");
    assert_eq!(
        b.read(
            "return document.querySelector('.composer-help[role=status]').textContent;",
            json!([])
        ),
        json!("")
    );
    assert_eq!(
        b.read(
            "return document.querySelector('.chat-composer textarea').value;",
            json!([])
        ),
        json!("離線後仍保留的草稿")
    );
    b.click(".chat-composer button");
    b.until("真WS送出，連線狀態維持已連線",
        "return document.querySelector('.message-history').textContent.includes('離線後仍保留的草稿') && document.querySelector('.conversation-heading [role=status]').textContent==='已連線';");
    let n: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM messages WHERE room_id=? AND content='離線後仍保留的草稿'",
    )
    .bind(&room)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(n, 1);
    b.go(&format!("http://127.0.0.1:3000/msg/msg2001/room/{room}"));
    b.until(
        "重啟後重新載入可讀回兩則實際送出的訊息",
        "const history=document.querySelector('.message-history');return history?.textContent.includes('斷線前的送出狀態')&&history.textContent.includes('離線後仍保留的草稿')&&document.querySelector('.conversation-heading')?.textContent.includes('已連線');",
    );
    let persisted: Vec<String> = sqlx::query_scalar(
        "SELECT id FROM messages WHERE room_id=? AND content='斷線前的送出狀態'",
    )
    .bind(&room)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(persisted, [original_id], "重啟與重載保留同一筆訊息且無重複");
    b.save("重新載入後原訊息與新訊息");
    // 撤銷後重連不得繞過正式握手授權，草稿仍保留。
    b.fill(".chat-composer textarea", "撤銷後不得送出");
    sqlx::query("DELETE FROM mbr_session")
        .execute(&pool)
        .await
        .unwrap();
    drop(server.take());
    server = Some(start());
    wait("撤銷後Chat啟動", || {
        TcpStream::connect(("127.0.0.1", 3000)).ok()
    });
    b.until(
        "再次可重連",
        "return !!document.querySelector('[data-action=reconnect]');",
    );
    b.click("[data-action=reconnect]");
    b.until(
        "拒絕過期Session",
        "const n=document.querySelector('[data-action=reconnect]');return !!n&&!n.disabled;",
    );
    assert_eq!(
        b.read(
            "return document.querySelector('.chat-composer textarea').value;",
            json!([])
        ),
        json!("撤銷後不得送出")
    );
    b.save("reconnect");
    drop(server);
}

#[sqlx::test(migrations = "./migrations")]
async fn msg2001_e2e_002_offline_send_is_disabled_and_explicit_resend_is_once(
    pool: sqlx::SqlitePool,
) {
    let root = PathBuf::from(required("RING_ARTIFACTS")).join("msg2001_e2e_002");
    std::fs::create_dir_all(&root).unwrap();
    let options = pool.connect_options();
    let database = options
        .as_ref()
        .clone()
        .filename(std::path::absolute(options.get_filename()).unwrap())
        .to_url_lossy()
        .to_string();
    let env = [
        ("CHAT_DATABASE_URL", database.clone()),
        ("LEPTOS_SITE_ROOT", required("RING_CHAT_SITE")),
        ("LEPTOS_OUTPUT_NAME", "rust_ai_chat".into()),
        ("LEPTOS_SITE_PKG_DIR", "pkg".into()),
        ("LEPTOS_SITE_ADDR", "127.0.0.1:3000".into()),
    ];
    let start = || {
        Process::spawn(
            &required("RING_CHAT_BINARY"),
            &[],
            &env,
            &root.join("server.log"),
        )
    };
    let mut server = Some(start());
    wait("Chat啟動", || {
        TcpStream::connect(("127.0.0.1", 3000)).ok()
    });
    let room = uuid::Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO codemap(category,code,value) VALUES('room_category','msg2001_e2e','測試分類')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO rooms(id,category_room_id,name,desc,created_at,updated_at) VALUES(?,'msg2001_e2e','測試房間','',CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)").bind(&room).execute(&pool).await.unwrap();
    let b = Browser::start("msg2001_e2e_002", None);
    b.go("http://127.0.0.1:3000/mbr/mbr2001/index");
    for (name, value) in [
        ("username", "rust_msg2001"),
        ("password", "Synthetic-reconnect-msg2001"),
        ("display_name", "測試會員"),
        ("email", "rust_msg2001@example.test"),
    ] {
        b.fill(&format!("[name={name}]"), value);
    }
    b.click("form[action='/mbr/mbr2001/rat/create-member'] button");
    b.until(
        "註冊完成",
        "return location.pathname==='/mbr/mbr2001/complete';",
    );
    b.go(&format!(
        "http://127.0.0.1:3000/sso/sso2001/index?next=%2Fmsg%2Fmsg2001%2Froom%2F{room}"
    ));
    b.until(
        "登入表單水合",
         "return !!document.querySelector('form[action=\"/sso/sso2001/rat/create-session\"] button');",
    );
    b.fill("[name=username]", "rust_msg2001");
    b.fill("[name=password]", "Synthetic-reconnect-msg2001");
    b.click("form[action='/sso/sso2001/rat/create-session'] button");
    b.until("房間連線成功","return !!document.querySelector('.chat-composer textarea')&&document.querySelector('.conversation-heading').textContent.includes('已連線');");
    b.fill(".chat-composer textarea", "離線後仍保留的草稿");
    drop(server.take());
    b.until(
        "重新連線入口",
        "return !!document.querySelector('[data-action=reconnect]');",
    );
    assert_eq!(
        b.read(
            "return document.querySelector('.chat-composer textarea').value;",
            json!([])
        ),
        json!("離線後仍保留的草稿")
    );
    assert_eq!(
        b.read(
            "return document.querySelector('.chat-composer button').disabled;",
            json!([])
        ),
        json!(true),
        "離線傳送入口必須停用"
    );
    b.act_once("document.querySelector('.chat-composer textarea').dispatchEvent(new KeyboardEvent('keydown',{key:'Enter',keyCode:13,bubbles:true,cancelable:true}));",json!([]));
    assert_eq!(
        b.read(
            "return document.querySelector('.chat-composer textarea').value;",
            json!([])
        ),
        json!("離線後仍保留的草稿")
    );
    let offline: i64 = sqlx::query_scalar("SELECT count(*) FROM messages WHERE room_id=?")
        .bind(&room)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(offline, 0);
    b.save("離線停用");
    sqlx::query("INSERT INTO messages(id,room_id,author_kind,content) VALUES(?,?,'anonymous_user','離線時已提交的歷史')").bind(uuid::Uuid::new_v4().to_string()).bind(&room).execute(&pool).await.unwrap();
    server = Some(start());
    wait("Chat重啟", || {
        TcpStream::connect(("127.0.0.1", 3000)).ok()
    });
    b.click("[data-action=reconnect]");
    b.until("重連及補讀歷史","return document.querySelector('.conversation-heading').textContent.includes('已連線')&&document.querySelector('.message-history').textContent.includes('離線時已提交的歷史');");
    assert_eq!(
        b.read(
            "return document.querySelector('.chat-composer textarea').value;",
            json!([])
        ),
        json!("離線後仍保留的草稿")
    );
    b.click(".chat-composer button");
    b.until("真WS送出，連線狀態維持已連線",
        "return document.querySelector('.message-history').textContent.includes('離線後仍保留的草稿') && document.querySelector('.conversation-heading [role=status]').textContent==='已連線';");
    let n: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM messages WHERE room_id=? AND content='離線後仍保留的草稿'",
    )
    .bind(&room)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(n, 1);
    b.save("明確重送一次");
    drop(server);
}

const CONNECTED: &str = "return !!document.querySelector('.chat-composer textarea')&&document.querySelector('.conversation-heading')?.textContent.includes('已連線');";

/// 以測試資料庫啟動正式入口，並等待可連線。
fn serve(pool: &sqlx::SqlitePool, root: &std::path::Path) -> Process {
    let options = pool.connect_options();
    let database = options
        .as_ref()
        .clone()
        .filename(std::path::absolute(options.get_filename()).unwrap())
        .to_url_lossy()
        .to_string();
    let server = Process::spawn(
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
    wait("Chat 正式入口可用", || {
        TcpStream::connect(("127.0.0.1", 3000)).ok()
    });
    server
}

/// 經註冊與登入頁進入房間，直到 WebSocket 已連線。
fn join_room(browser: &Browser, account: &str, email: &str, room: &str) {
    const PASSWORD: &str = "Synthetic-Only-Room-Pair";
    browser.go("http://127.0.0.1:3000/mbr/mbr2001/index");
    for (name, value) in [
        ("username", account),
        ("password", PASSWORD),
        ("display_name", account),
        ("email", email),
    ] {
        browser.fill(&format!("[name={name}]"), value);
    }
    browser.click("form[action='/mbr/mbr2001/rat/create-member'] button");
    browser.until(
        "會員註冊",
        "return location.pathname==='/mbr/mbr2001/complete';",
    );
    browser.go(&format!(
        "http://127.0.0.1:3000/sso/sso2001/index?next=%2Fmsg%2Fmsg2001%2Froom%2F{room}"
    ));
    browser.fill("[name=username]", account);
    browser.fill("[name=password]", PASSWORD);
    browser.click("form[action='/sso/sso2001/rat/create-session'] button");
    browser.until("登入回跳且 WebSocket 已連線", CONNECTED);
    assert_eq!(
        browser.read("return location.pathname;", json!([])),
        json!(format!("/msg/msg2001/room/{room}"))
    );
}

/// 以兩個獨立瀏覽器身分驗證雙向傳送、跨房隔離與在場連線撤銷。
#[sqlx::test(migrations = "./migrations")]
async fn msg2001_e2e_003_two_members_keep_rooms_and_logout_isolated(pool: sqlx::SqlitePool) {
    let root = PathBuf::from(required("RING_ARTIFACTS")).join("msg2001_e2e_003");
    let _server = serve(&pool, &root);
    sqlx::query("INSERT INTO codemap(category,code,value) VALUES('room_category','msg2001_pair','測試分類')")
        .execute(&pool).await.unwrap();
    let primary = uuid::Uuid::new_v4().to_string();
    let other = uuid::Uuid::new_v4().to_string();
    for (id, name) in [(&primary, "同房"), (&other, "另一房")] {
        sqlx::query("INSERT INTO rooms(id,category_room_id,name,desc,created_at,updated_at) VALUES(?,'msg2001_pair',?,'',CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)")
            .bind(id).bind(name).execute(&pool).await.unwrap();
    }

    let a = Browser::start("msg2001_e2e_003_sender", None);
    let b = a.start_chrome_peer("msg2001_e2e_003_peer");
    for (browser, account, email) in [
        (&a, "ws_alpha", "ws-alpha@example.test"),
        (&b, "ws_beta", "ws-beta@example.test"),
    ] {
        join_room(browser, account, email, &primary);
    }
    let send = |browser: &Browser, text: &str| {
        browser.fill(".chat-composer textarea", text);
        browser.click(".chat-composer button");
    };
    let seen = |browser: &Browser, text: &str| {
        browser.until(
            "藉由正常 WebSocket 讀回",
            &format!(
                "return document.querySelector('.message-history')?.textContent.includes({});",
                json!(text)
            ),
        );
    };
    send(&a, "同房甲送給乙");
    seen(&b, "同房甲送給乙");
    send(&b, "同房乙回覆甲");
    seen(&a, "同房乙回覆甲");
    for text in ["同房甲送給乙", "同房乙回覆甲"] {
        let count: i64 =
            sqlx::query_scalar("SELECT count(*) FROM messages WHERE room_id=? AND content=?")
                .bind(&primary)
                .bind(text)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(count, 1);
    }

    b.go(&format!("http://127.0.0.1:3000/msg/msg2001/room/{other}"));
    b.until("另一房 WebSocket 已連線", CONNECTED);
    send(&a, "限甲所在的房間");
    seen(&a, "限甲所在的房間");
    send(&b, "限乙所在的房間");
    seen(&b, "限乙所在的房間");
    assert_eq!(b.read("return document.querySelector('.message-history').textContent.includes('限甲所在的房間');",json!([])),json!(false));
    assert_eq!(a.read("return document.querySelector('.message-history').textContent.includes('限乙所在的房間');",json!([])),json!(false));

    for (room, text) in [(&primary, "限甲所在的房間"), (&other, "限乙所在的房間")] {
        let persisted: Vec<String> =
            sqlx::query_scalar("SELECT room_id FROM messages WHERE content=?")
                .bind(text)
                .fetch_all(&pool)
                .await
                .unwrap();
        assert_eq!(persisted, [room.clone()]);
    }

    b.until(
        "可使用真登出表單",
        "return !!document.querySelector('form[action=\"/sso/sso2001/rat/delete-session\"] input[name=csrf]')?.value;",
    );
    let status = b.call("POST","/execute/async",json!({
        "script": "const done=arguments[arguments.length-1];const form=document.querySelector('form[action=\"/sso/sso2001/rat/delete-session\"]');fetch(form.action,{method:'POST',body:new URLSearchParams(new FormData(form)),redirect:'manual'}).then(r=>done(r.type==='opaqueredirect'),e=>done(String(e)));",
        "args":[]
    })).unwrap();
    assert_eq!(status, json!(true), "正式登出端點必須接受該瀏覽器的表單");
    b.until(
        "登出令原房間 WebSocket 失效",
        "return !!document.querySelector('[data-action=reconnect]');",
    );
    assert_eq!(
        b.read("return location.pathname;", json!([])),
        json!(format!("/msg/msg2001/room/{other}"))
    );
    send(&a, "乙登出後甲仍可傳送");
    seen(&a, "乙登出後甲仍可傳送");
    a.save("雙會員傳送與隔離");
    b.save("原連線登出後終止");
}

/// 連線後立即顯示本人在線，不依賴定期輪詢；窄窗斷線時房名仍可讀。
#[sqlx::test(migrations = "./migrations")]
async fn msg2001_e2e_004_presence_is_immediate_and_heading_stays_readable(pool: sqlx::SqlitePool) {
    let root = PathBuf::from(required("RING_ARTIFACTS")).join("msg2001_e2e_004");
    let server = serve(&pool, &root);
    sqlx::query("INSERT INTO codemap(category,code,value) VALUES('room_category','msg2001_view','測試分類')")
        .execute(&pool).await.unwrap();
    let room = uuid::Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO rooms(id,category_room_id,name,desc,created_at,updated_at) VALUES(?,'msg2001_view','週末讀書會與活動討論','',CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)")
        .bind(&room).execute(&pool).await.unwrap();
    let b = Browser::start("msg2001_e2e_004", None);
    let devtools = |cmd: &str, params: serde_json::Value| {
        b.call(
            "POST",
            "/goog/cdp/execute",
            json!({"cmd":cmd,"params":params}),
        )
        .unwrap();
    };
    // 停用定期輪詢，只有連線後的立即更新能帶來正確名單。
    devtools(
        "Page.addScriptToEvaluateOnNewDocument",
        json!({"source":"window.setInterval=()=>0;"}),
    );
    join_room(&b, "ws_presence", "ws-presence@example.test", &room);
    b.until("右側名單立即包含本人","return document.querySelector('.room-members h2 span')?.textContent.trim()==='1'&&document.querySelector('.room-members li .member-name')?.textContent.trim()==='ws_presence'&&document.querySelector('.room-members [role=status]').textContent==='目前在線';");
    b.until("左側人數立即包含本人","return document.querySelector('.popular-rooms a[aria-current=page]')?.parentElement.querySelector('.room-online').textContent.trim()==='1 人在線';");

    let layout = |label: &str, width: u32| {
        devtools(
            "Emulation.setDeviceMetricsOverride",
            json!({"width":width,"height":700,"deviceScaleFactor":1,"mobile":false}),
        );
        b.until("視窗寬度已套用", &format!("return innerWidth==={width};"));
        let result = b.read("const box=s=>document.querySelector(s).getBoundingClientRect();const pane=box('.conversation'),title=box('.conversation-heading h2'),state=box('.conversation-heading p'),actions=box('.conversation-actions');const apart=(a,b)=>a.right<=b.left+1||b.right<=a.left+1||a.bottom<=b.top+1||b.bottom<=a.top+1;const h=document.querySelector('.conversation-heading h2');return {title:title.width>=100&&h.scrollHeight<=h.clientHeight+1,apart:apart(title,actions)&&apart(state,actions)&&apart(title,state),inside:[title,state,actions].every(r=>r.left>=pane.left&&r.right<=pane.right+1)};",json!([]));
        b.save(&format!("{label}-{width}"));
        assert_eq!(
            result,
            json!({"title":true,"apart":true,"inside":true}),
            "{label} {width}px 的房名、狀態與操作不得互相遮蓋"
        );
    };
    for width in [1280, 780, 390] {
        layout("已連線", width);
    }
    drop(server);
    b.until(
        "斷線後出現重新連線",
        "return !!document.querySelector('[data-action=reconnect]');",
    );
    for width in [1280, 780, 390] {
        layout("已斷線", width);
    }
}
