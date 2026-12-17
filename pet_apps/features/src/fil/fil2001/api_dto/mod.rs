pub mod cleanup_event;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct RestorePlan {
    pub(crate) operation: String,
    pub(crate) receipt: String,
    pub(crate) path: Vec<String>,
    pub(crate) name: String,
    pub(crate) digest: String,
    pub(crate) root_identity: String,
    pub(crate) parent_identity: String,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RestoreResult {
    pub(crate) operation: String,
    pub(crate) receipt_saved: bool,
}
