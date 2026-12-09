use serde::Deserialize;

#[derive(Deserialize)]
pub(super) struct Search {
    pub(super) q: Option<String>,
}
