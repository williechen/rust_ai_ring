use crate::common::sql_mapper::room_message::MessageRepository;
use crate::common::sql_mapper::room_message::RoomRepository;
use crate::msg::msg2001::api_router::hub::RoomHub;
use crate::msg::msg2001::api_service::catalog::ChatService;
use std::sync::Arc;

#[derive(Clone)]
pub struct AppState {
    pub chat_service: Arc<ChatService>,
    pub leptos_options: leptos_config::LeptosOptions,
    pub room_hub: RoomHub,
    pub room_repository: Arc<dyn RoomRepository>,
    pub message_repository: Arc<dyn MessageRepository>,
    pub service_name: &'static str,
}

impl AppState {
    pub fn new(
        leptos_options: leptos_config::LeptosOptions,
        room_repository: Arc<dyn RoomRepository>,
        message_repository: Arc<dyn MessageRepository>,
    ) -> Self {
        Self {
            service_name: "rust_ai_chat",
            chat_service: Arc::new(crate::msg::msg2001::api_service::catalog::ChatService::new()),
            room_hub: crate::msg::msg2001::api_router::hub::RoomHub::new(128),
            leptos_options,
            room_repository,
            message_repository,
        }
    }
}

/// 瀏覽器進房守衛使用的 Session 連線及房間查詢介面。
#[derive(Clone)]
pub struct RoomAdmissionState {
    pub db: sqlx::SqlitePool,
    pub rooms: Arc<dyn RoomRepository>,
}

impl RoomAdmissionState {
    /// 供進房服務查詢已登入會員的首次改密限制。
    pub(crate) async fn requires_password_change(&self, member: &str) -> Result<bool, sqlx::Error> {
        crate::mbr::mbr2002::sql_service::member_profile::requires_password_change(&self.db, member)
            .await
    }

    /// 以既有 SQLite 連線讀取該會員、該房間的排除狀態。
    pub(crate) async fn excluded(&self, member: &str, room: &str) -> Result<bool, sqlx::Error> {
        crate::rom::rom2001::sql_service::room_access::is_excluded(&self.db, member, room).await
    }

    #[cfg(test)]
    pub(crate) fn for_test(db: sqlx::SqlitePool) -> Self {
        let rooms = Arc::new(
            crate::rom::rom2001::sql_service::rooms::SqliteRoomRepository::new(db.clone()),
        );
        Self { db, rooms }
    }
}
