use super::web_dto::SourcePage;
use super::web_ui;
use crate::sam::sam1001::web_ui::navigation::NavigationPage;

pub(super) fn catalog(data: SourcePage, pages: Vec<NavigationPage>, logout_csrf: String) -> String {
    web_ui::render_catalog(data, pages, logout_csrf)
}

pub(super) fn notice(title: &'static str, message: &'static str, action: &'static str) -> String {
    web_ui::render_notice(title, message, action)
}

pub(super) fn registration_audit(
    audit: super::api_dto::RegistrationAudit,
    pages: Vec<NavigationPage>,
    logout_csrf: String,
) -> String {
    web_ui::render_registration_audit(audit, pages, logout_csrf)
}
