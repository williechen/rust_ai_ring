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
