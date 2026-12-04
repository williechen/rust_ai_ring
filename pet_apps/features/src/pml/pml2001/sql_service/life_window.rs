use crate::pcm::pcm2001::api_router::store::{PetStore, SavedPet};
use crate::pml::pml2001::sql_mapper::LifeWindowStore;

impl LifeWindowStore for PetStore {
    type Profile = SavedPet;

    async fn load_profile(&self, id: &str) -> Result<SavedPet, String> {
        self.profile(id).await
    }

    async fn check_activity(&self, id: &str) -> Result<(), String> {
        self.activity_status(id).await.map(|_| ())
    }
}

impl crate::pml::pml2001::sql_mapper::RoamEligibilityStore for PetStore {
    async fn walk_enabled(&self, id: &str) -> Result<bool, String> {
        self.activity_status(id)
            .await
            .map(|activity| activity.roaming)
    }
}

impl crate::pml::pml2001::sql_mapper::IdleChoiceStore for PetStore {
    async fn write_choice(&self, id: &str, choice: &str) -> Result<(), String> {
        crate::pml::pml2001::sql_service::idle::configure(&self.pool, id, choice).await
    }

    async fn read_choice(
        &self,
        id: &str,
        outside: bool,
    ) -> Result<crate::pml::pml2001::api_dto::implementation::ActivityStatus, String> {
        let mut state = self.activity_status(id).await?;
        state.outside = outside;
        Ok(state)
    }
}
