use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;

/// 透過既有公開房間詳情端點讀取資料，不另建伺服器或資料庫入口。
pub async fn room_name(id: &str) -> Result<String, String> {
    if id.is_empty()
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err("無效房間 ID".into());
    }
    let window = web_sys::window().ok_or("無法取得瀏覽器")?;
    let value = JsFuture::from(window.fetch_with_str(&format!("/msg/msg2001/rat/read-room/{id}")))
        .await
        .map_err(|_| "房間資料讀取失敗")?;
    let response: web_sys::Response = value.dyn_into().map_err(|_| "無效房間回應")?;
    if !response.ok() {
        return Err(format!("房間資料 HTTP {}", response.status()));
    }
    let text = JsFuture::from(response.text().map_err(|_| "無法讀取房間資料")?)
        .await
        .map_err(|_| "無法讀取房間資料")?
        .as_string()
        .ok_or("房間資料不是文字")?;
    let row: serde_json::Value = serde_json::from_str(&text).map_err(|_| "房間資料格式錯誤")?;
    if row["id"].as_str() != Some(id) {
        return Err("房間資料 ID 不一致".into());
    }
    row["name"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| "房間名稱缺失".into())
}

pub async fn room_members(id: &str) -> Result<Vec<String>, String> {
    if id.is_empty()
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err("房間識別碼無效".into());
    }
    let options = web_sys::RequestInit::new();
    options.set_cache(web_sys::RequestCache::NoStore);
    let value = JsFuture::from(
        web_sys::window()
            .ok_or("無法取得瀏覽器")?
            .fetch_with_str_and_init(&format!("/msg/msg2001/rat/list-member/{id}"), &options),
    )
    .await
    .map_err(|_| "人員名單暫時無法更新")?;
    let response: web_sys::Response = value.dyn_into().map_err(|_| "人員回應無效")?;
    if !response.ok() {
        return Err(format!("人員名單讀取失敗：HTTP {}", response.status()));
    }
    let text = JsFuture::from(response.text().map_err(|_| "人員內容無效")?)
        .await
        .map_err(|_| "人員內容無效")?
        .as_string()
        .ok_or("人員內容無效")?;
    serde_json::from_str(&text).map_err(|_| "人員格式無效".into())
}
