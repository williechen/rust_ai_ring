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

/// 驗原生刪除取消、執行中拒絕與重啟後的逐 ID 持久結果。
#[sqlx::test(migrations = "./migrations")]
async fn pcm2001_e2e_003_delete_only_caged_target_and_keep_survivor_after_restart(
    pool: sqlx::SqlitePool,
) {
    let root = PathBuf::from(required("RING_ARTIFACTS")).join("pcm2001_e2e_003");
    let options = pool.connect_options();
    let database = options
        .as_ref()
        .clone()
        .filename(std::path::absolute(options.get_filename()).unwrap())
        .to_url_lossy()
        .to_string();
    let store = pet_features::config::stores::pet_store(pool.clone());
    let target = store.create("刪除目標甲").await.unwrap();
    let survivor = store.create("保留對象乙").await.unwrap();
    sqlx::query("UPDATE pet_profile SET is_default_closure=(id<>?)")
        .bind(&target.id)
        .execute(&pool)
        .await
        .unwrap();
    let start = |case| {
        Browser::start_with_env(
            case,
            Some(&required("RING_PET_BINARY")),
            &[
                ("PET_DATABASE_URL", database.clone()),
                ("PET_AUTHORIZED_ROOT", root.to_string_lossy().into_owned()),
                (
                    "XDG_DATA_HOME",
                    root.join("app-data").to_string_lossy().into_owned(),
                ),
                ("RING_TEST_CLOCK", "1".into()),
                ("WEBKIT_DISABLE_DMABUF_RENDERER", "1".into()),
                ("WEBKIT_DISABLE_COMPOSITING_MODE", "1".into()),
            ],
        )
    };
    let row = |id: &str| format!("#pet-management tr[data-pet-id='{id}']");
    let target_row = row(&target.id);
    let survivor_row = row(&survivor.id);
    let open_management = |b: &Browser| {
        b.until(
            "控制台已載入",
            "return !!document.querySelector('#pet-management-tab');",
        );
        b.click("#pet-management-tab");
        b.until(
            "管理清單已載入",
            &format!("return !!document.querySelector({});", json!(survivor_row)),
        );
    };
    let b = start("pcm2001_e2e_003");
    open_management(&b);
    ring_test::wait("預設出籠目標有生活窗", || {
        let x = b.call("GET", "/window/handles", json!({})).ok()?;
        (x.as_array()?.len() == 2).then_some(())
    });
    b.act_once("window.deleteCalls=0;const native=window.deletePet;window.deletePet=(...args)=>{window.deleteCalls++;return native(...args);};",json!([]));
    let delete = format!("{target_row} button");
    let dialog = "[aria-labelledby='delete-pet-title']";
    b.click(&delete);
    b.click(&format!("{dialog} button:first-of-type"));
    assert_eq!(
        b.read("return window.deleteCalls;", json!([])),
        json!(0),
        "取消不可呼叫原生刪除"
    );
    b.click(&delete);
    b.click(&format!("{dialog} button:last-of-type"));
    b.until(
        "未回籠時拒絕刪除",
        "return document.querySelector('#pet-management')?.textContent.includes('刪除失敗');",
    );
    assert_eq!(b.read("return window.deleteCalls;", json!([])), json!(1));
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM pet_profile")
            .fetch_one(&pool)
            .await
            .unwrap(),
        2
    );
    b.click(&format!("{dialog} button:first-of-type"));

    let cage=b.call("POST","/execute/async",json!({
        "script":"const done=arguments[arguments.length-1];window.__TAURI__.core.invoke('cage_saved_pet',{id:arguments[0]}).then(()=>done(true),e=>done(String(e)));",
        "args":[target.id]
    })).unwrap();
    assert_eq!(cage, json!(true));
    b.click(&delete);
    b.click(&format!("{dialog} button:last-of-type"));
    b.until(
        "已確認只刪除指定寵物",
        &format!(
            "return !document.querySelector({})&&!!document.querySelector({});",
            json!(target_row),
            json!(survivor_row)
        ),
    );
    assert_eq!(b.read("return window.deleteCalls;", json!([])), json!(2));
    b.save("已刪除甲且保留乙");
    drop(b);

    let restarted = start("pcm2001_e2e_003_restarted");
    open_management(&restarted);
    assert_eq!(
        restarted.read(
            "return !!document.querySelector(arguments[0]);",
            json!([target_row])
        ),
        json!(false)
    );
    let ids: Vec<String> = sqlx::query_scalar("SELECT id FROM pet_profile")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(ids, [survivor.id]);
    restarted.save("重啟後保留乙且甲未復活");
}
