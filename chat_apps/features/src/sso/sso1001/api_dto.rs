use serde::Deserialize;

#[derive(Deserialize)]
pub(super) struct LoginInput {
    pub(super) account: String,
    pub(super) password: String,
}

#[derive(Deserialize)]
pub(super) struct LogoutInput {
    pub(super) csrf: String,
}
