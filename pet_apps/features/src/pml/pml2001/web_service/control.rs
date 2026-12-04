use crate::common::web::bridge::{self, ActivityBridge};
use crate::pml::pml2001::api_dto::implementation::ActivityStatus;
use crate::pml::pml2001::api_service::control::{ActivityAction, ActivityOutcome, execute};

pub(crate) async fn activity(id: &str, choice: ActivityAction) -> Result<ActivityOutcome, String> {
    execute(&ActivityBridge, id, choice).await
}

pub(crate) async fn startup_preference(id: &str, choice: i8) -> Result<ActivityStatus, String> {
    bridge::activity_action(id, choice).await
}
