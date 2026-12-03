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
