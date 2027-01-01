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
async fn rdi2001_e2e_001_search_enter_respects_ime_modifiers_and_category(pool: sqlx::SqlitePool) {
    let root = PathBuf::from(required("RING_ARTIFACTS")).join("rdi2001_e2e_001");
    std::fs::create_dir_all(&root).unwrap();
    let options = pool.connect_options();
    let database = options
        .as_ref()
        .clone()
        .filename(std::path::absolute(options.get_filename()).unwrap())
        .to_url_lossy()
        .to_string();
    let _server = Process::spawn(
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
    wait("Chat啟動", || {
        TcpStream::connect(("127.0.0.1", 3000)).ok()
    });
    sqlx::query("INSERT INTO codemap(category,code,value) VALUES('room_category','rdi_keyboard','鍵盤分類')").execute(&pool).await.unwrap();
    for name in ["Rust甲", "Rust乙", "Other"] {
        sqlx::query("INSERT INTO rooms(id,category_room_id,name,desc,created_at,updated_at) VALUES(?,'rdi_keyboard',?,'',CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)").bind(uuid::Uuid::new_v4().to_string()).bind(name).execute(&pool).await.unwrap();
    }
    let b = Browser::start("rdi2001_e2e_001", None);
    b.go("http://127.0.0.1:3000/rdi/rdi2001/index");
    b.until("目錄水合就緒","return !!document.querySelector('[data-category=rdi_keyboard]')&&!document.querySelector('.directory-search button[type=submit]').disabled;");
    b.click("[data-category=rdi_keyboard]");
    b.until("分類資料就緒","return document.querySelectorAll('.room-card').length===3&&!document.querySelector('.directory-search button[type=submit]').disabled;");
    b.act_once("window.directoryRequests=[];window.originalFetch=window.fetch;window.fetch=function(input,init){const url=new URL(typeof input==='string'?input:input.url,location.origin);if(url.pathname==='/rdi/rdi2001/rat/list-room')window.directoryRequests.push(url.href);return window.originalFetch.call(this,input,init);};",json!([]));
    b.fill("#directory-query", "RuSt");
    let el = b
        .call(
            "POST",
            "/element",
            json!({"using":"css selector","value":"#directory-query"}),
        )
        .unwrap();
    let id = el["element-6066-11e4-a52e-4f735466cecf"].as_str().unwrap();
    b.call("POST", &format!("/element/{id}/click"), json!({}))
        .unwrap();
    b.call("POST","/actions",json!({"actions":[{"type":"key","id":"keyboard","actions":[{"type":"keyDown","value":"\u{e008}"},{"type":"keyDown","value":"\u{e007}"},{"type":"keyUp","value":"\u{e007}"},{"type":"keyUp","value":"\u{e008}"}]}]})).unwrap();
    b.act_once(
        "window.keyboardSettled=false;setTimeout(()=>window.keyboardSettled=true,150);",
        json!([]),
    );
    b.until("鍵盤事件完成", "return window.keyboardSettled;");
    assert_eq!(
        b.read("return window.directoryRequests.length;", json!([])),
        json!(0),
        "Shift+Enter不能發出名稱查詢"
    );
    for extra in [
        "isComposing:true",
        "keyCode:229",
        "ctrlKey:true",
        "altKey:true",
        "metaKey:true",
    ] {
        b.act_once(&format!("const e=new KeyboardEvent('keydown',{{key:'Enter',bubbles:true,cancelable:true,{extra}}});document.querySelector('#directory-query').dispatchEvent(e);window.imeBlocked=e.defaultPrevented;"),json!([]));
        assert_eq!(b.read("return window.imeBlocked;", json!([])), json!(true));
    }
    b.call(
        "POST",
        &format!("/element/{id}/value"),
        json!({"text":"\u{e007}","value":["\u{e007}"]}),
    )
    .unwrap();
    b.until("真HTTP模糊查詢","return document.querySelectorAll('.room-card').length===2&&!document.querySelector('.directory-search button[type=submit]').disabled;");
    assert_eq!(
        b.read("return window.directoryRequests.length;", json!([])),
        json!(1)
    );
    assert_eq!(b.read("return document.querySelector('[data-category=rdi_keyboard]').getAttribute('aria-pressed');",json!([])),json!("true"));
    assert_eq!(
        b.read(
            "return document.querySelector('#directory-query').value;",
            json!([])
        ),
        json!("RuSt")
    );
    assert!(b.read("return [...document.querySelectorAll('.room-card h3')].every(n=>n.textContent.includes('Rust'));",json!([])).as_bool().unwrap());
    b.act_once("window.fetch=function(input,init){const url=new URL(typeof input==='string'?input:input.url,location.origin);if(url.pathname==='/rdi/rdi2001/rat/list-room-category')return Promise.resolve(new Response('',{status:503}));return window.originalFetch.call(this,input,init);};",json!([]));
    b.fill("#directory-query", "Rust甲");
    b.click(".directory-search button[type=submit]");
    b.until("分類暫時失敗時仍更新房間結果", "return document.querySelectorAll('.room-card').length===1&&document.querySelector('.room-card h3')?.textContent.includes('Rust甲')&&!document.querySelector('.directory-search button[type=submit]').disabled;");
    b.until("保留已載入分類並提示更新失敗", "return document.querySelector('[data-category=rdi_keyboard]')?.getAttribute('aria-pressed')==='true'&&document.querySelector('.directory-category-warning')?.textContent.includes('分類暫時無法更新');");
    b.act_once("window.categoryRestarts=0;window.roomRestarts=0;window.fetch=function(input,init){const url=new URL(typeof input==='string'?input:input.url,location.origin);if(url.pathname==='/rdi/rdi2001/rat/list-room-category')window.categoryRestarts++;if(url.pathname==='/rdi/rdi2001/rat/list-room')window.roomRestarts++;return window.originalFetch.call(this,input,init);};",json!([]));
    b.until(
        "可單獨重試分類",
        "return !!document.querySelector('.directory-category-retry');",
    );
    b.click(".directory-category-retry");
    b.until("只重試分類並保留房間快照",
        "return window.categoryRestarts===1&&window.roomRestarts===0&&!document.querySelector('.directory-category-warning')&&document.querySelector('#directory-query').value==='Rust甲'&&document.querySelector('.room-card h3')?.textContent.includes('Rust甲')&&document.querySelector('[data-category=rdi_keyboard]')?.getAttribute('aria-pressed')==='true';");
    b.act_once("window.fetch=window.originalFetch;", json!([]));
    b.click(".directory-search button[type=submit]");
    b.until("分類恢復後移除舊警告", "return !document.querySelector('.directory-category-warning')&&!document.querySelector('.directory-search button[type=submit]').disabled;");
    b.act_once(
        "window.roomSearchPending=false;window.roomSearchAborted=false;window.fetch=function(input,init){const url=new URL(typeof input==='string'?input:input.url,location.origin);if(url.pathname==='/rdi/rdi2001/rat/list-room'){window.roomSearchPending=true;return new Promise((resolve,reject)=>init.signal.addEventListener('abort',()=>{window.roomSearchAborted=true;reject(new DOMException('已取消','AbortError'));},{once:true}));}return window.originalFetch.call(this,input,init);};",
        json!([]),
    );
    b.fill("#directory-query", "Rust乙");
    b.click(".directory-search button[type=submit]");
    b.until("房間請求確實等待中", "return window.roomSearchPending;");
    b.act_once("const e=new KeyboardEvent('keydown',{key:'Escape',isComposing:true,bubbles:true,cancelable:true});document.querySelector('#directory-query').dispatchEvent(e);",json!([]));
    assert_eq!(
        b.read("return window.roomSearchAborted;", json!([])),
        json!(false)
    );
    let field = b
        .call(
            "POST",
            "/element",
            json!({"using":"css selector","value":"#directory-query"}),
        )
        .unwrap();
    let id = field["element-6066-11e4-a52e-4f735466cecf"]
        .as_str()
        .unwrap();
    b.call(
        "POST",
        &format!("/element/{id}/value"),
        json!({"text":"\u{e00c}","value":["\u{e00c}"]}),
    )
    .unwrap();
    b.until("Escape 取消房間查詢且保留目前輸入與前次結果",
        "return window.roomSearchAborted && document.querySelector('.directory-cancelled') && document.querySelector('#directory-query').value==='Rust乙' && document.querySelector('.room-card h3')?.textContent.includes('Rust甲');");
    b.act_once("window.fetch=window.originalFetch;", json!([]));
    b.act_once(
        "window.slowCategoriesPending=false;window.fetch=function(input,init){const url=new URL(typeof input==='string'?input:input.url,location.origin);if(url.pathname==='/rdi/rdi2001/rat/list-room-category'){window.slowCategoriesPending=true;return new Promise((resolve,reject)=>init.signal.addEventListener('abort',()=>{window.slowCategoriesPending=false;reject(new DOMException('已取消','AbortError'));},{once:true}));}return window.originalFetch.call(this,input,init);};",
        json!([]),
    );
    b.fill("#directory-query", "Rust乙");
    b.click(".directory-search button[type=submit]");
    b.until("慢分類仍在等待時，真 HTTP 房間搜尋應先完成",
        "return window.slowCategoriesPending&&document.querySelectorAll('.room-card').length===1&&document.querySelector('.room-card h3')?.textContent.includes('Rust乙')&&!document.querySelector('.directory-search button[type=submit]').disabled;");
    b.act_once("window.fetch=window.originalFetch;", json!([]));
    b.act_once("window.failedRoomRequests=0;window.fetch=function(input,init){const url=new URL(typeof input==='string'?input:input.url,location.origin);if(url.pathname==='/rdi/rdi2001/rat/list-room'){window.failedRoomRequests++;return Promise.resolve(new Response('',{status:503}));}return window.originalFetch.call(this,input,init);};",json!([]));
    b.fill("#directory-query", "無法完成的查詢");
    b.click(".directory-search button[type=submit]");
    b.until(
        "房間查詢失敗顯示還原入口",
        "return !!document.querySelector('.directory-restore-query');",
    );
    b.until(
        "失敗期間顯示快照的成功查詢文字與分類",
        "return document.querySelector('.directory-snapshot-query')?.textContent.includes('Rust乙')&&document.querySelector('.directory-snapshot-query')?.textContent.includes('鍵盤分類')&&document.querySelector('#directory-query').value==='無法完成的查詢';",
    );
    b.click(".directory-restore-query");
    b.until("還原上次成功查詢且不送出新請求", "return window.failedRoomRequests===1&&!document.querySelector('.directory-error')&&document.querySelector('#directory-query').value==='Rust乙'&&document.querySelector('.room-card h3')?.textContent.includes('Rust乙')&&document.querySelector('[data-category=rdi_keyboard]')?.getAttribute('aria-pressed')==='true';");
    b.act_once("window.fetch=window.originalFetch;", json!([]));
    b.save("分類與鍵盤查詢");
}

#[sqlx::test(migrations = "./migrations")]
async fn rdi2001_e2e_002_missing_page_returns_to_directory_without_changing_api_ws_404(
    pool: sqlx::SqlitePool,
) {
    let root = PathBuf::from(required("RING_ARTIFACTS")).join("rdi2001_e2e_002");
    std::fs::create_dir_all(&root).unwrap();
    let options = pool.connect_options();
    let database = options
        .as_ref()
        .clone()
        .filename(std::path::absolute(options.get_filename()).unwrap())
        .to_url_lossy()
        .to_string();
    let _server = Process::spawn(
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
    wait("Chat啟動", || {
        TcpStream::connect(("127.0.0.1", 3000)).ok()
    });
    let b = Browser::start("rdi2001_e2e_002", None);
    b.go("http://127.0.0.1:3000/missing-page?secret=synthetic-not-for-page");
    b.until(
        "可明確返回清單",
        "return !!document.querySelector('a[href=\"/rdi/rdi2001/index\"]');",
    );
    assert!(b.read("return document.body.textContent.includes('找不到頁面')&&!document.body.textContent.includes('synthetic-not-for-page');",json!([])).as_bool().unwrap());
    b.save("遺失頁面");
    b.call("POST", "/timeouts", json!({"script":15000}))
        .unwrap();
    let responses=b.call("POST","/execute/async",json!({"script":"const done=arguments[arguments.length-1];Promise.all(['/missing-page','/api/missing-route','/msg/msg2001/rat/connect-room/missing/route'].map(u=>fetch(u).then(async r=>[r.status,r.headers.get('cache-control'),await r.text()]))).then(done);","args":[]})).unwrap();
    assert_eq!(responses[0][0], json!(404));
    assert_eq!(responses[0][1], json!("no-store"));
    for i in [1, 2] {
        assert_eq!(responses[i][0], json!(404));
        assert_eq!(responses[i][2], json!(""));
    }
    b.click("a[href='/rdi/rdi2001/index']");
    b.until("真目錄水合完成","return !!document.querySelector('#directory-query')&&!document.querySelector('.directory-search button[type=submit]').disabled;");
    b.save("返回聊天室清單");
}
