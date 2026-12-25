use crate::common::member_access::PasswordStatus;
use crate::common::sql_mapper::room_message::MessageRepository;
use crate::common::sql_mapper::room_message::RoomRepository;
use crate::common::web::member_identity::MemberIdentity;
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

/// 組裝房主頁面與房間守衛共用的會員身分及首次改密介面。
#[derive(Clone)]
pub struct MemberAccessState {
    pub identity: Arc<dyn MemberIdentity>,
    pub password: Arc<dyn PasswordStatus>,
}

impl MemberAccessState {
    /// 使用同一 SQLite 連線池建立 SSO2001 與 MBR2002 的存取 Adapter。
    pub fn new(db: sqlx::SqlitePool) -> Self {
        Self {
            identity: Arc::new(
                crate::sso::sso2001::api_router::session::SqliteMemberIdentity(db.clone()),
            ),
            password: Arc::new(
                crate::mbr::mbr2002::sql_service::member_profile::SqlitePasswordStatus(db),
            ),
        }
    }
}

/// 房間導覽使用 MSG2001 房間資料及已注入的會員身分契約。
#[derive(Clone)]
pub struct RoomAdmissionState {
    pub db: sqlx::SqlitePool,
    pub rooms: Arc<dyn RoomRepository>,
    pub access: MemberAccessState,
}

impl RoomAdmissionState {
    /// 以既有 SQLite 連線讀取該會員、該房間的排除狀態。
    pub(crate) async fn excluded(&self, member: &str, room: &str) -> Result<bool, sqlx::Error> {
        crate::msg::msg2001::sql_service::room_access::is_excluded(&self.db, member, room).await
    }

    #[cfg(test)]
    pub(crate) fn for_test(db: sqlx::SqlitePool) -> Self {
        let rooms = Arc::new(
            crate::rom::rom2001::sql_service::rooms::SqliteRoomRepository::new(db.clone()),
        );
        Self {
            access: MemberAccessState::new(db.clone()),
            db,
            rooms,
        }
    }
}
