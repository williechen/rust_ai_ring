use crate::pcm::pcm2001::api_service::profile::PetProfile;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub struct IdleSettings {
    pub profile: PetProfile,
    pub revision: u32,
    pub custom_idle: bool,
    pub available: bool,
}

#[derive(Serialize, Deserialize)]
pub struct ChangeIdle {
    pub id: String,
    pub expected: PetProfile,
    pub profile: PetProfile,
    pub revision: u32,
    pub operation_id: String,
    pub candidate: String,
}

#[derive(Serialize, Deserialize)]
pub struct IdleSaved {
    pub settings: IdleSettings,
    pub sync_warning: Option<String>,
}
