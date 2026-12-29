pub fn checked(value: &str) -> Option<&str> {
    if value.len() > 4096 || value.chars().any(char::is_control) || value.contains(['\\', '#']) {
        return None;
    }
    (value == "/rpt/rpt1001/index" || value.starts_with("/rpt/rpt1001/index?")).then_some(value)
}

pub fn login_location(value: &str) -> String {
    let Some(value) = checked(value) else {
        return "/sso/sso1001/index".into();
    };
    let mut encoded = String::new();
    for b in value.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            encoded.push(char::from(b));
        } else {
            encoded.push_str(&format!("%{b:02X}"));
        }
    }
    format!("/sso/sso1001/index?next={encoded}")
}

#[cfg(test)]
mod tests {
    #[test]
    fn sso1001_unit_001_only_internal_report_paths_are_accepted() {
        for path in [
            "https://evil.example",
            "//evil.example",
            "/rpt/rpt1001/index/../sso/sso1001/index",
            "/rpt/rpt1001/index#x",
            "/rpt/rpt1001/index\\evil",
            "/rpt/rpt1001/index?x=\n",
        ] {
            assert!(crate::common::application::return_target::checked(path).is_none());
        }
        assert_eq!(
            crate::common::application::return_target::checked(
                "/rpt/rpt1001/index?source=desktop_pet&start=&end=2026-11-01"
            ),
            Some("/rpt/rpt1001/index?source=desktop_pet&start=&end=2026-11-01")
        );
        assert!(
            crate::common::application::return_target::login_location(
                "/rpt/rpt1001/index?event_type=%25_&start="
            )
            .contains("%2525_")
        );
    }
}
