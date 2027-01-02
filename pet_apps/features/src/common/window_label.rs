//! 生活窗標籤與寵物 UUID 的對應規則。

/// 由寵物 UUID 產生生活窗標籤；格式不符時拒絕。
pub(crate) fn life_window_label(id: &str) -> Result<String, String> {
    let id = uuid::Uuid::parse_str(id).map_err(|_| "寵物ID格式錯誤")?;
    Ok(format!("pet-{}", id.simple()))
}

/// 由生活窗標籤還原寵物 UUID；控制台與其他視窗回傳 `None`。
pub(crate) fn pet_id_from_window_label(window_label: &str) -> Option<String> {
    window_label
        .strip_prefix("pet-")
        .and_then(|raw| uuid::Uuid::parse_str(raw).ok())
        .map(|id| id.to_string())
}

/// 查詢目前生活窗的開窗識別；由組裝入口接到 PWB2001 的視窗狀態。
#[derive(Clone, Copy)]
pub(crate) struct OpenWindowLookup(pub(crate) fn(&tauri::AppHandle, &str) -> Option<uuid::Uuid>);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_event_accepts_only_uuid_pet_windows() {
        let id = uuid::Uuid::new_v4();
        assert_eq!(
            pet_id_from_window_label(&format!("pet-{}", id.simple())),
            Some(id.to_string())
        );
        assert_eq!(pet_id_from_window_label("main"), None);
        assert_eq!(pet_id_from_window_label("pet-invalid"), None);
        assert_eq!(pet_id_from_window_label("pet-../../x"), None);
    }

    #[test]
    fn window_labels_are_derived_from_each_uuid_not_a_two_window_limit() {
        let labels: std::collections::HashSet<_> = (0..12)
            .map(|_| life_window_label(&uuid::Uuid::new_v4().to_string()).unwrap())
            .collect();
        assert_eq!(labels.len(), 12);
        assert!(life_window_label("../invalid").is_err());
    }
}
