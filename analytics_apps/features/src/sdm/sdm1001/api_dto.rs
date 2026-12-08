#[derive(Clone, Default, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RegisterForm {
    pub csrf: String,
    pub display_name: String,
    pub source_code: String,
}

pub(super) struct NewSource {
    pub name: String,
    pub code: String,
}

pub(super) struct Source {
    pub id: uuid::Uuid,
    pub name: String,
    pub code: String,
    pub registrant: String,
}

pub(super) struct Catalog {
    pub sources: Vec<Source>,
    pub can_register: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Error {
    Unauthorized,
    Denied,
    Invalid,
    Duplicate,
    Unavailable,
}
