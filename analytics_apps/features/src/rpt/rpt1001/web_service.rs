pub(crate) fn encode_query_component(value: &str) -> String {
    let mut result = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            result.push(char::from(byte));
        } else {
            result.push_str(&format!("%{byte:02X}"));
        }
    }
    result
}

/// 報表導覽保留來源、模糊查詢文字和每頁筆數，不自動跳至結果區。
pub(crate) fn dashboard_url(
    source: &str,
    event_type: &str,
    page: usize,
    page_size: usize,
) -> String {
    format!(
        "/dashboard?source={}&event_type={}&page={page}&page_size={page_size}",
        encode_query_component(source),
        encode_query_component(event_type)
    )
}

/// 以相同查詢編碼規則建立受人員授權保護的 CSV 匯出連結。
pub(crate) fn export_csv_url(source: &str, event_type: &str) -> String {
    if event_type.is_empty() {
        format!("/api/v1/events/{source}/export.csv")
    } else {
        format!(
            "/api/v1/events/{source}/export.csv?event_type={}",
            encode_query_component(event_type)
        )
    }
}

#[cfg(test)]
mod tests {
    use crate::rpt::rpt1001::web_service::encode_query_component;

    #[test]
    fn existing_csv_url_contract_keeps_utf8_and_reserved_characters() {
        assert_eq!(
            encode_query_component("a &中文"),
            "a%20%26%E4%B8%AD%E6%96%87"
        );
        assert_eq!(encode_query_component("a-b_c.~"), "a-b_c.~");
        assert_eq!(encode_query_component("<script>"), "%3Cscript%3E");
    }
}

#[cfg(test)]
mod export_url_refactor_tests {
    use crate::rpt::rpt1001::web_service::*;

    #[test]
    fn csv_url_keeps_exact_kind_and_no_filter_contract() {
        assert_eq!(
            export_csv_url("web_chat", ""),
            "/api/v1/events/web_chat/export.csv"
        );
        assert_eq!(
            export_csv_url("desktop_pet", "pet.中文 &"),
            "/api/v1/events/desktop_pet/export.csv?event_type=pet.%E4%B8%AD%E6%96%87%20%26"
        );
    }
}
