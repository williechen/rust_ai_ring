/// 來源識別只允許既有兩種精確值，不以未知字串推測授權。
pub(crate) fn source_label(source: &str) -> Option<&'static str> {
    match source {
        "web_chat" => Some("Chat"),
        "desktop_pet" => Some("Pet"),
        _ => None,
    }
}

/// 每次報表查詢都必須具有有效的人員工作階段與對應來源的 Read 授權。
pub(crate) async fn require_source_session(
    state: &crate::config::state::AppState,
    headers: &axum::http::HeaderMap,
    source: &str,
) -> Result<(String, i64), axum::http::StatusCode> {
    use axum::http::StatusCode;
    let (restricted, raw, seconds) = crate::common::access::session(state, headers).await?;
    if restricted {
        return Err(StatusCode::FORBIDDEN);
    }
    let path = match source {
        "web_chat" => "/rpt/rpt1001/index?source=web_chat",
        "desktop_pet" => "/rpt/rpt1001/index?source=desktop_pet",
        _ => return Err(StatusCode::BAD_REQUEST),
    };
    let allowed = state
        .permissions
        .allowed(&raw, path, crate::common::access::Crud::Read)
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    if !allowed {
        return Err(StatusCode::FORBIDDEN);
    }
    Ok((raw, seconds))
}

#[cfg(test)]
mod tests {
    use crate::rpt::rpt1001::api_router::source::source_label;
    #[test]
    fn exact_source_labels_are_preserved() {
        assert_eq!(source_label("web_chat"), Some("Chat"));
        assert_eq!(source_label("desktop_pet"), Some("Pet"));
        assert_eq!(source_label("unknown"), None);
        assert_eq!(source_label("WEB_CHAT"), None);
    }
}
