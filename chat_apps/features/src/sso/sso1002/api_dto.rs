use serde::Deserialize;

#[derive(Deserialize)]
pub(super) struct ChangeInput {
    pub(super) current_password: String,
    pub(super) new_password: String,
    pub(super) confirm_password: String,
    pub(super) email: String,
    pub(super) csrf: String,
}
