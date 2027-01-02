#![cfg(feature = "e2e-tests")]

use ring_test::Browser;
use ring_test::required;
use serde_json::json;
use sqlx::ConnectOptions;
use std::path::PathBuf;

#[sqlx::test(migrations = "./migrations")]
async fn pcm2001_e2e_001_creation_preserves_next_name_draft_and_commits_once(
    pool: sqlx::SqlitePool,
) {
    let root = PathBuf::from(required("RING_ARTIFACTS")).join("pcm2001_e2e_001");
    std::fs::create_dir_all(&root).unwrap();
    let options = pool.connect_options();
    let database = options
        .as_ref()
        .clone()
        .filename(std::path::absolute(options.get_filename()).unwrap())
        .to_url_lossy()
        .to_string();
    let b = Browser::start_with_env(
        "pcm2001_e2e_001",
        Some(&required("RING_PET_BINARY")),
        &[
            ("PET_DATABASE_URL", database),
            ("PET_AUTHORIZED_ROOT", root.to_string_lossy().into_owned()),
            (
                "XDG_DATA_HOME",
                root.join("app-data").to_string_lossy().into_owned(),
            ),
            ("RING_TEST_CLOCK", "1".into()),
            ("WEBKIT_DISABLE_DMABUF_RENDERER", "1".into()),
            ("WEBKIT_DISABLE_COMPOSITING_MODE", "1".into()),
        ],
    );
    b.until(
        "控制台就緒",
        "return !!document.querySelector('#pet-management-tab');",
    );
    b.until("初次使用可從互動區開啟建立表單",
        "return !document.querySelector('#pet-interaction').hidden && !!document.querySelector('#pet-empty-create');");
    let total: i64 = sqlx::query_scalar("SELECT count(*) FROM pet_profile")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(total, 0);
    b.click("#pet-empty-create");
    b.until("管理區已開啟且焦點在新增名稱",
        "return !document.querySelector('#pet-management').hidden && document.activeElement===document.querySelector('#new-pet-name');");
    b.until(
        "管理區就緒",
        "return !document.querySelector('#pet-management').hidden;",
    );
    b.act_once("window.originalCreate=window.createPet;window.pendingCreate=[];window.createCalls=0;window.createPet=name=>{window.createCalls++;return window.originalCreate(name).then(value=>new Promise(resolve=>window.pendingCreate.push({resolve,value})));};",json!([]));
    b.fill("#pet-management label input", "建立甲");
    b.click("#pet-management button.create-pet");
    b.until("真Native已建立", "return window.pendingCreate.length===1;");
    b.fill("#pet-management label input", "下一隻乙");
    b.act_once(
        "const p=window.pendingCreate.shift();p.resolve(p.value);",
        json!([]),
    );
    b.until("第一次建立完成","return !document.querySelector('#pet-management button.create-pet').disabled&&document.querySelector('#pet-management').textContent.includes('已建立：建立甲');");
    assert_eq!(
        b.read(
            "return document.querySelector('#pet-management label input').value;",
            json!([])
        ),
        json!("下一隻乙"),
        "建立完成不得清掉期間新名稱草稿"
    );
    let first: i64 = sqlx::query_scalar("SELECT count(*) FROM pet_profile WHERE name='建立甲'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(first, 1);
    assert_eq!(b.read("return window.createCalls;", json!([])), json!(1));
    b.act_once("window.createPet=window.originalCreate;", json!([]));
    b.click("#pet-management button.create-pet");
    b.until("第二次建立完成","return !document.querySelector('#pet-management button.create-pet').disabled&&document.querySelector('#pet-management').textContent.includes('已建立：下一隻乙');");
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT id,name FROM pet_profile WHERE name IN ('建立甲','下一隻乙') ORDER BY name",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(rows.len(), 2);
    assert_ne!(rows[0].0, rows[1].0);
    assert_eq!(
        b.read(
            "return document.querySelector('#pet-management label input').value;",
            json!([])
        ),
        json!("")
    );
    b.save("建立與新草稿保留");
}

#[sqlx::test(migrations = "./migrations")]
async fn pcm2001_e2e_002_enter_creates_once_with_ime_modifier_busy_and_draft_guards(
    pool: sqlx::SqlitePool,
) {
    let root = PathBuf::from(required("RING_ARTIFACTS")).join("pcm2001_e2e_002");
    std::fs::create_dir_all(&root).unwrap();
    let options = pool.connect_options();
    let database = options
        .as_ref()
        .clone()
        .filename(std::path::absolute(options.get_filename()).unwrap())
        .to_url_lossy()
        .to_string();
    let b = Browser::start_with_env(
        "pcm2001_e2e_002",
        Some(&required("RING_PET_BINARY")),
        &[
            ("PET_DATABASE_URL", database),
            ("PET_AUTHORIZED_ROOT", root.to_string_lossy().into_owned()),
            (
                "XDG_DATA_HOME",
                root.join("app-data").to_string_lossy().into_owned(),
            ),
            ("RING_TEST_CLOCK", "1".into()),
            ("WEBKIT_DISABLE_DMABUF_RENDERER", "1".into()),
            ("WEBKIT_DISABLE_COMPOSITING_MODE", "1".into()),
        ],
    );
    b.until(
        "控制台就緒",
        "return !!document.querySelector('#pet-management-tab');",
    );
    b.click("#pet-management-tab");
    b.until(
        "管理區就緒",
        "return !document.querySelector('#pet-management').hidden;",
    );
    b.act_once("window.originalCreate=window.createPet;window.pendingCreate=[];window.createCalls=0;window.createPet=name=>{window.createCalls++;return window.originalCreate(name).then(value=>new Promise(resolve=>window.pendingCreate.push({resolve,value})));};",json!([]));
    let enter = || {
        let el = b
            .call(
                "POST",
                "/element",
                json!({"using":"css selector","value":"#pet-management label input"}),
            )
            .unwrap();
        let id = el["element-6066-11e4-a52e-4f735466cecf"].as_str().unwrap();
        b.call(
            "POST",
            &format!("/element/{id}/value"),
            json!({"text":"\u{e007}","value":["\u{e007}"]}),
        )
        .unwrap();
    };
    b.fill("#pet-management label input", "   ");
    enter();
    b.fill("#pet-management label input", "鍵盤建立甲");
    for extra in [
        "isComposing:true",
        "keyCode:229",
        "shiftKey:true",
        "ctrlKey:true",
        "altKey:true",
        "metaKey:true",
    ] {
        b.act_once(&format!("const e=new KeyboardEvent('keydown',{{key:'Enter',bubbles:true,cancelable:true,{extra}}});document.querySelector('#pet-management label input').dispatchEvent(e);window.blocked=e.defaultPrevented;"),json!([]));
        assert_eq!(b.read("return window.blocked;", json!([])), json!(true));
    }
    assert_eq!(b.read("return window.createCalls;", json!([])), json!(0));
    enter();
    b.until(
        "Enter送出一次真Native",
        "return window.pendingCreate.length===1;",
    );
    enter();
    assert_eq!(b.read("return window.createCalls;", json!([])), json!(1));
    b.fill("#pet-management label input", "保留下一隻");
    b.act_once(
        "const p=window.pendingCreate.shift();p.resolve(p.value);",
        json!([]),
    );
    b.until("提交結果讀回","return !document.querySelector('button.create-pet').disabled&&document.querySelector('#pet-management').textContent.includes('已建立：鍵盤建立甲');");
    assert_eq!(
        b.read(
            "return document.querySelector('#pet-management label input').value;",
            json!([])
        ),
        json!("保留下一隻")
    );
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM pet_profile WHERE name='鍵盤建立甲'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 1);
    b.save("Enter建立與草稿保留");
}
