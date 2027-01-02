#![cfg(all(feature = "e2e-tests", target_os = "linux"))]

use ring_test::{Browser, required};
use serde_json::json;
use sqlx::ConnectOptions;
use std::path::{Path, PathBuf};

/// 從正式控制台建立兩隻寵物，再進入選定寵物的待機外觀設定。
#[sqlx::test(migrations = "./migrations")]
async fn pcm2002_e2e_001_selected_pet_idle_appearance_survives_restart(pool: sqlx::SqlitePool) {
    let root = PathBuf::from(required("RING_ARTIFACTS")).join("pcm2002_e2e_001");
    std::fs::create_dir_all(&root).unwrap();
    let options = pool.connect_options();
    let database = options
        .as_ref()
        .clone()
        .filename(std::path::absolute(options.get_filename()).unwrap())
        .to_url_lossy()
        .to_string();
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
    let b = launch("pcm2002_e2e_001");
    b.until(
        "正式控制台已啟動",
        "return !!document.querySelector('#pet-management-tab');",
    );
    b.click("#pet-management-tab");
    for (name, ready) in [
        (
            "外觀測試乙",
            "return document.querySelector('#pet-management').textContent.includes('已建立：外觀測試乙');",
        ),
        (
            "外觀測試甲",
            "return document.querySelector('#pet-management').textContent.includes('已建立：外觀測試甲');",
        ),
    ] {
        b.fill("#new-pet-name", name);
        b.click("#pet-management .create-pet");
        b.until("真實 SQLite 建立寵物並選取", ready);
    }
    b.click("#pet-settings-tab");
    b.until("甲的設定已從 Native 讀回", "return !document.querySelector('#pet-settings').hidden && document.querySelector('#pet-settings-title').textContent.includes('外觀測試甲') && !document.querySelector('.pet-settings-form fieldset').disabled;");
    b.click("#pet-settings-profile details summary");
    let names: Vec<String> = sqlx::query_scalar("SELECT name FROM pet_profile ORDER BY name")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(names.len(), 2);
    b.save("選定甲的資料與外觀");
    let visible = b.read(
        "const section=document.querySelector('#pet-settings-profile details[open]'); if (!section) return false; return !![...section.querySelectorAll('button, input[type=file]')].find(e=>!e.disabled && (e.type==='file' || /圖片|待機外觀/.test(e.textContent)));",
        json!([]),
    );
    assert_eq!(
        visible,
        json!(true),
        "待機外觀必須提供可操作的受控選圖入口，不能只有 placeholder"
    );

    let a: String = sqlx::query_scalar("SELECT id FROM pet_profile WHERE name='外觀測試甲'")
        .fetch_one(&pool)
        .await
        .unwrap();
    let other: String = sqlx::query_scalar("SELECT id FROM pet_profile WHERE name='外觀測試乙'")
        .fetch_one(&pool)
        .await
        .unwrap();
    let before: Vec<(String, bool)> =
        sqlx::query_as("SELECT id,is_default_closure FROM pet_profile ORDER BY id")
            .fetch_all(&pool)
            .await
            .unwrap();
    let activity_before: Vec<(String, String, bool)> =
        sqlx::query_as("SELECT pet_id,activity_type,is_activity FROM pet_activity ORDER BY id")
            .fetch_all(&pool)
            .await
            .unwrap();
    let image = root.join("original-idle.png");
    image::RgbaImage::from_pixel(88, 100, image::Rgba([29, 118, 213, 255]))
        .save(&image)
        .unwrap();
    let bad = root.join("not-image.png");
    std::fs::write(&bad, "not an image").unwrap();
    choose(&b, &bad);
    b.until("假圖不被接受", "return document.querySelector('#pet-settings-profile [role=status]').textContent.includes('圖片未變更');");
    choose(&b, &image);
    b.until("Native 正規 PNG 預覽", "const i=document.querySelector('#pet-idle-preview');return !!i&&i.complete&&i.naturalWidth===88;");
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM pet_appearance_override")
            .fetch_one(&pool)
            .await
            .unwrap(),
        0
    );
    b.save("待機外觀草稿預覽");
    b.click(".pet-settings-form button[type=submit]");
    b.until("外觀已提交，不只是預覽", "return document.querySelector('#pet-settings-profile [role=status]').textContent.startsWith('已儲存設定');");
    let committed:(String,String,i64)=sqlx::query_as("SELECT o.pet_id,o.pose_code,(SELECT count(*) FROM pet_appearance_operation) FROM pet_appearance_override o").fetch_one(&pool).await.unwrap();
    assert_eq!(committed, (a.clone(), "idle".into(), 1));
    assert_eq!(
        sqlx::query_as::<_, (String, bool)>(
            "SELECT id,is_default_closure FROM pet_profile ORDER BY id"
        )
        .fetch_all(&pool)
        .await
        .unwrap(),
        before
    );
    assert_eq!(
        sqlx::query_as::<_, (String, String, bool)>(
            "SELECT pet_id,activity_type,is_activity FROM pet_activity ORDER BY id"
        )
        .fetch_all(&pool)
        .await
        .unwrap(),
        activity_before
    );
    let main = b.call("GET", "/window", json!({})).unwrap();
    invoke(
        &b,
        "get_idle_appearance",
        json!({"instance":uuid::Uuid::new_v4().to_string()}),
        false,
    );
    invoke(
        &b,
        "set_pet_default_caged",
        json!({"id":a,"caged":false}),
        true,
    );
    invoke(
        &b,
        "set_pet_default_caged",
        json!({"id":other,"caged":false}),
        true,
    );
    invoke(&b, "open_saved_pet", json!({"id":a}), true);
    invoke(&b, "open_saved_pet", json!({"id":other}), true);
    assert_life(&b, &a, Some([29, 118, 213, 255]));
    b.save("甲的生活窗原生渲染");
    b.until("甲的眨眼仍使用內建圖", "const i=document.querySelector('.pet-face img');return i?.className==='pose-blink'&&i.src.startsWith('data:image/svg+xml,');");
    assert_life(&b, &other, None);
    b.save("乙仍使用內建");
    b.call("POST", "/window", json!({"handle":main})).unwrap();
    let next = root.join("second-idle.png");
    image::RgbaImage::from_pixel(88, 100, image::Rgba([173, 27, 19, 255]))
        .save(&next)
        .unwrap();
    choose(&b, &next);
    b.until("第二張圖片已預覽", "const i=document.querySelector('#pet-idle-preview');return !!i&&i.complete&&i.naturalWidth===88;");
    b.click(".pet-settings-form button[type=submit]");
    b.until("第二次提交", "return document.querySelector('#pet-settings-profile [role=status]').textContent.startsWith('已儲存設定');");
    assert_life(&b, &a, Some([173, 27, 19, 255]));
    b.save("不重開生活窗即顯示新圖");
    drop(b);
    std::fs::rename(&image, root.join("moved-original.png")).unwrap();
    std::fs::rename(&next, root.join("moved-second.png")).unwrap();
    let b = launch("pcm2002_e2e_001_restart");
    assert_life(&b, &a, Some([173, 27, 19, 255]));
    b.save("重啟後甲顯示受管 PNG");
    assert_life(&b, &other, None);
    println!(
        "PCM2002-E2E-001 native picker preview, real SQLite commit, root file moved, restarted both native life windows, decoded pixels/pose verified"
    );
}

fn choose(b: &Browser, file: &Path) {
    let node = b
        .call(
            "POST",
            "/element",
            json!({"using":"css selector","value":"#pet-idle-image"}),
        )
        .unwrap();
    let id = node["element-6066-11e4-a52e-4f735466cecf"]
        .as_str()
        .unwrap();
    let file = file.to_str().unwrap();
    b.call(
        "POST",
        &format!("/element/{id}/value"),
        json!({"text":file,"value":[file]}),
    )
    .unwrap();
}

fn invoke(b: &Browser, cmd: &str, args: serde_json::Value, expect_ok: bool) {
    let key = format!("nativeResult_{}", uuid::Uuid::new_v4().simple());
    b.act_once("const key=arguments[2];window[key]={pending:true};window.__TAURI__.core.invoke(arguments[0],arguments[1]).then(v=>window[key]={ok:true},e=>window[key]={ok:false,error:String(e)});",json!([cmd,args,key]));
    b.until(
        "IPC完成",
        &format!("const r=window[{key:?}];return !!r&&!r.pending;"),
    );
    let result = b.read("return window[arguments[0]];", json!([key]));
    assert_eq!(result["ok"], expect_ok, "{cmd}: {result}");
}
fn assert_life(b: &Browser, pet: &str, expected: Option<[u8; 4]>) {
    ring_test::wait("生活窗可由 WebDriver 控制", || {
        let handles = b.call("GET", "/window/handles", json!({})).ok()?;
        for handle in handles.as_array()? {
            if b.call("POST","/window",json!({"handle":handle})).is_ok()
                && b.call("POST","/execute/sync",json!({"script":"return new URLSearchParams(location.search).get('pet_id')===arguments[0];","args":[pet]})).ok()==Some(json!(true)) {
                return Some(());
            }
        }
        None
    });
    let check = if let Some([r, g, b, a]) = expected {
        format!(
            "const i=document.querySelector('.pet-face img.pose-idle');if (!i||!i.complete||i.naturalWidth!==88||i.naturalHeight!==100) return false;const c=document.createElement('canvas').getContext('2d');c.drawImage(i,0,0);return Array.from(c.getImageData(0,0,1,1).data).join(',')==='{r},{g},{b},{a}';"
        )
    } else {
        "const i=document.querySelector('.pet-face img.pose-idle');return i?.complete&&i.src.startsWith('data:image/svg+xml,')&&i.naturalWidth>0;".to_string()
    };
    b.until("正確的生活窗真實解碼影像", &check);
}
