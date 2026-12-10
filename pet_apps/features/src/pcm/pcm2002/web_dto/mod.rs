pub mod implementation;

#[derive(Clone, serde::Deserialize)]
pub struct IdleDraft {
    pub candidate: String,
    pub preview: String,
    pub operation_id: String,
}
