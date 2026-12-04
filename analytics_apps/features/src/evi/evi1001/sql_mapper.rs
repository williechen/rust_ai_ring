use crate::evi::evi1001::api_dto::EventInput;
use std::future::Future;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersistOutcome {
    Stored,
    AlreadyExists,
    IdentityConflict,
}

pub(crate) enum EventWriteError {
    Invalid,
    Unavailable,
}

pub(crate) trait EventWriter {
    fn write(
        &self,
        event: &EventInput,
    ) -> impl Future<Output = Result<PersistOutcome, EventWriteError>> + Send;
}
