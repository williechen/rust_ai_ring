#![cfg(feature = "e2e-tests")]

use ring_test::Browser;
use ring_test::required;
use serde_json::json;
use sqlx::ConnectOptions;
use std::path::PathBuf;

#[sqlx::test(migrations = "./migrations")]
async fn pml2001_e2e_001_idle_eligibility_five_minutes_then_random_five_to_fifteen_and_response_reset(
    pool: sqlx::SqlitePool,
) {
    let root = PathBuf::from(required("RING_ARTIFACTS")).join("pml2001_e2e_001");
    std::fs::create_dir_all(&root).unwrap();
    let options = pool.connect_options();
    let database = options
        .as_ref()
        .clone()
        .filename(std::path::absolute(options.get_filename()).unwrap())
        .to_url_lossy()
        .to_string();
    let store = pet_features::config::stores::pet_store(pool.clone());
    let a = store.create("計時甲").await.unwrap();
    let other = store.create("計時乙").await.unwrap();
    sqlx::query("UPDATE pet_profile SET is_default_closure=(id=?)")
        .bind(&a.id)
        .execute(&pool)
        .await
        .unwrap();
    let launch = |case: &str| {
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
    let b = launch("pml2001_e2e_001");
    b.until(
        "控制台就緒",
        "return !!document.querySelector('.control-pet-picker select');",
    );
    b.until(
        "清單包含測試寵物",
        &format!(
            "return !!document.querySelector('.control-pet-picker option[value=\"{}\"]');",
            a.id
        ),
    );
    b.act_once("const n=document.querySelector('.control-pet-picker select');n.value=arguments[0];n.dispatchEvent(new Event('change',{bubbles:true}));",json!([a.id]));
    b.until(
        "活動已載入",
        "const n=document.querySelector('.pet-workspace .control-primary');return n&&!n.disabled;",
    );
    b.click(".pet-workspace .control-primary");
    b.until("出籠","return document.querySelector('.pet-workspace .pet-status-chip').textContent.includes('已出籠');");
    b.act_once(
        r#"const label=arguments[0];
        window.testLifeVisible=false;
        const observe=async ()=>{
            const windows=await window.__TAURI__.window.getAllWindows();
            const life=windows.find(candidate=>candidate.label===label);
            if (life && await life.isVisible()) window.testLifeVisible=true;
            else setTimeout(observe,50);
        };
        observe();"#,
        json!([format!("pet-{}", a.id.replace('-', ""))]),
    );
    b.until("生活窗原生可見", "return window.testLifeVisible===true;");
    b.act_once("const button=[...document.querySelectorAll('.pet-workspace button')].find(n=>n.textContent.trim()==='找回生活窗'); button.click();", json!([]));
    b.until(
        "找回生活窗的 IPC 回報後，控制台顯示操作確認",
        "return document.querySelector('.pet-find-feedback')?.textContent.includes('已請系統顯示生活窗');",
    );
    let invoke = |cmd, args| invoke_native(&b, cmd, args);
    let startup = invoke("pet_idle_status", json!({"id":other.id}));
    assert_eq!(startup["outside"], true, "啟動會恢復預設出籠的生活窗");
    invoke("cage_saved_pet", json!({"id":other.id}));
    let status = invoke("pet_idle_status", json!({"id":a.id}));
    assert_eq!(status["selection_revision"], 0);
    let flags: i64 =
        sqlx::query_scalar("SELECT count(*) FROM pet_activity WHERE pet_id=? AND is_activity=1")
            .bind(&a.id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(flags, 0, "出籠不可暗中開啟候選");
    let status = invoke("advance_pet_idle_clock", json!({"id":a.id,"seconds":299}));
    assert_eq!(status["selection_revision"], 0);
    invoke("open_saved_pet", json!({"id":a.id}));
    let status = invoke("advance_pet_idle_clock", json!({"id":a.id,"seconds":1}));
    assert_eq!(status["selection_revision"], 1);
    assert!([json!("idle"), json!("sleep")].contains(&status["action"]));
    let delay = status["next_in_seconds"].as_u64().unwrap();
    assert!((300..=900).contains(&delay));
    b.click("input[data-idle-choice=walk]");
    b.until(
        "候選資格儲存完成",
        "return !document.querySelector('.pet-workspace .control-primary').disabled;",
    );
    let chosen:i64=sqlx::query_scalar("SELECT count(*) FROM pet_activity WHERE pet_id=? AND activity_type='walk' AND is_activity=1").bind(&a.id).fetch_one(&pool).await.unwrap();
    assert_eq!(chosen, 1);
    let current = invoke("pet_idle_status", json!({"id":a.id}));
    assert_eq!(current["selection_revision"], 1, "候選開關不立刻挑選活動");
    let next = invoke("advance_pet_idle_clock", json!({"id":a.id,"seconds":delay}));
    assert!([json!("idle"), json!("sleep"), json!("walk")].contains(&next["action"]));
    assert!((300..=900).contains(&next["next_in_seconds"].as_u64().unwrap()));
    b.click("input[data-idle-choice=sit]");
    b.until(
        "候選資格儲存完成",
        "return !document.querySelector('.pet-workspace .control-primary').disabled;",
    );
    let chosen:i64=sqlx::query_scalar("SELECT count(*) FROM pet_activity WHERE pet_id=? AND activity_type='sit' AND is_activity=1").bind(&a.id).fetch_one(&pool).await.unwrap();
    assert_eq!(chosen, 1);
    let walking:i64=sqlx::query_scalar("SELECT count(*) FROM pet_activity WHERE pet_id=? AND activity_type='walk' AND is_activity=1").bind(&a.id).fetch_one(&pool).await.unwrap();
    assert_eq!(walking, 0);
    let still = invoke("pet_idle_status", json!({"id":a.id}));
    assert_eq!(still["selection_revision"], next["selection_revision"]);
    b.fill(".chat-bubble__input", "真實回應重置計時");
    b.click(".chat-bubble__send");
    b.until("Mock回應完成","return document.querySelector('.control-chat').textContent.includes('mock: 真實回應重置計時');");
    let reset = invoke("pet_idle_status", json!({"id":a.id}));
    assert_eq!(reset["next_in_seconds"], 300);
    assert_eq!(reset["selection_revision"], 0);
    let untouched = invoke("pet_idle_status", json!({"id":other.id}));
    assert_eq!(untouched["outside"], false);
    b.click("input[data-idle-choice=none]");
    b.until(
        "清除候選完成",
        "return !document.querySelector('.pet-workspace .control-primary').disabled;",
    );
    let choices: i64 =
        sqlx::query_scalar("SELECT count(*) FROM pet_activity WHERE pet_id=? AND is_activity=1")
            .bind(&a.id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(choices, 0);
    invoke("open_saved_pet", json!({"id":other.id}));
    assert_eq!(
        invoke("pet_idle_status", json!({"id":other.id}))["outside"],
        true
    );
    b.click(".pet-workspace .control-primary");
    b.until("回籠","return document.querySelector('.pet-workspace .pet-status-chip').textContent.includes('已回籠');");
    let closed = invoke("pet_idle_status", json!({"id":a.id}));
    assert_eq!(closed["outside"], false);
    assert!(closed["action"].is_null());
    assert_eq!(
        invoke("pet_idle_status", json!({"id":other.id}))["outside"],
        true
    );
    let caged_defaults: Vec<String> =
        sqlx::query_scalar("SELECT id FROM pet_profile WHERE is_default_closure=1")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(
        caged_defaults,
        [a.id.clone()],
        "手動開關生活窗維持各自的啟動預設"
    );
    invoke("cage_saved_pet", json!({"id":other.id}));
    assert_eq!(
        invoke("pet_idle_status", json!({"id":other.id}))["outside"],
        false
    );
    b.save("idle-schedule");
    drop(b);

    let restarted = launch("pml2001_e2e_001_restarted");
    restarted.until(
        "重啟後控制台可操作",
        "return !!document.querySelector('.control-pet-picker select');",
    );
    ring_test::wait("重新建立預設出籠生活窗", || {
        let handles = restarted.call("GET", "/window/handles", json!({})).ok()?;
        (handles.as_array()?.len() == 2).then_some(())
    });
    let caged = invoke_native(&restarted, "pet_idle_status", json!({"id":a.id}));
    let outside = invoke_native(&restarted, "pet_idle_status", json!({"id":other.id}));
    assert_eq!(caged["outside"], false, "未設定自動出籠的甲維持回籠");
    assert!(caged["action"].is_null());
    assert_eq!(outside["outside"], true, "乙依持久啟動偏好重新出籠");
    restarted.save("重啟後逐隻恢復");
}

/// 由控制台派送正式原生命令並等待實際回傳。
fn invoke_native(b: &Browser, cmd: &str, args: serde_json::Value) -> serde_json::Value {
    let key = format!("nativeResult_{}", uuid::Uuid::new_v4());
    b.act_once("const key=arguments[2];window[key]={pending:true};window.__TAURI__.core.invoke(arguments[0],arguments[1]).then(v=>window[key]={ok:v},e=>window[key]={error:String(e)});",json!([cmd,args,key]));
    b.until(
        "IPC完成",
        &format!("const r=window[{}];return !!r&&!r.pending;", json!(key)),
    );
    let result = b.read("return window[arguments[0]];", json!([key]));
    assert!(result.get("error").is_none(), "{result}");
    result["ok"].clone()
}
