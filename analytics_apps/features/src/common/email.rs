//! 帳號 Email 的共用規則；建立帳號與本人改密採同一判斷。

/// 回傳去除前後空白並轉小寫的 Email；格式不符時回傳 `None`。
pub(crate) fn normalized(value: &str) -> Option<String> {
    let email = value.trim().to_ascii_lowercase();
    let (local, domain) = email.split_once('@')?;
    let valid = email.len() <= 254
        && email.is_ascii()
        && !email
            .bytes()
            .any(|b| b.is_ascii_whitespace() || b.is_ascii_control())
        && !local.is_empty()
        && !domain.contains('@')
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.');
    valid.then_some(email)
}

#[cfg(test)]
mod tests {
    use super::normalized;

    #[test]
    fn email_is_trimmed_lowercased_and_keeps_existing_boundaries() {
        assert_eq!(
            normalized(" Viewer@Example.TEST ").as_deref(),
            Some("viewer@example.test")
        );
        for bad in [
            "",
            "viewer",
            "@example.test",
            "a@b@c.test",
            "a@test",
            "a@.test",
            "a@test.",
            "a b@example.test",
            "用戶@example.test",
        ] {
            assert_eq!(normalized(bad), None, "{bad}");
        }
        assert_eq!(
            normalized(&format!("{}@example.test", "a".repeat(250))),
            None
        );
    }
}
