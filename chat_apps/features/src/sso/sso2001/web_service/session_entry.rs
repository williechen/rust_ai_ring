#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum SessionEntry {
    Checking,
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    SignedOut,
    SignedIn,
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    Unavailable,
}

pub(crate) fn session_entry_display(
    state: SessionEntry,
) -> (&'static str, &'static str, &'static str) {
    match state {
        crate::sso::sso2001::web_service::session_entry::SessionEntry::Checking => {
            ("/sso/sso2001/index", "登入", "確認登入狀態中")
        }
        crate::sso::sso2001::web_service::session_entry::SessionEntry::SignedOut => {
            ("/sso/sso2001/index", "登入", "")
        }
        crate::sso::sso2001::web_service::session_entry::SessionEntry::SignedIn => {
            ("/mbr/mbr2002/index", "管理", "")
        }
        crate::sso::sso2001::web_service::session_entry::SessionEntry::Unavailable => (
            "/sso/sso2001/index",
            "登入",
            "無法確認登入狀態；可使用登入入口",
        ),
    }
}

#[cfg(test)]
mod tests {
    use crate::sso::sso2001::web_service::session_entry::*;
    #[test]
    fn session_navigation_is_fail_closed_and_preserves_existing_contract() {
        assert_eq!(
            session_entry_display(SessionEntry::Checking).0,
            "/sso/sso2001/index"
        );
        assert_eq!(session_entry_display(SessionEntry::SignedOut).1, "登入");
        assert_eq!(
            session_entry_display(SessionEntry::Unavailable).0,
            "/sso/sso2001/index"
        );
        assert!(
            session_entry_display(SessionEntry::Unavailable)
                .2
                .contains("無法確認")
        );
        assert_eq!(
            session_entry_display(SessionEntry::SignedIn),
            ("/mbr/mbr2002/index", "管理", "")
        );
    }
}
