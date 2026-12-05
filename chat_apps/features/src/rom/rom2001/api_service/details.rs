pub use crate::msg::msg2001::api_service::implementation::DetailsError;
pub use crate::msg::msg2001::api_service::implementation::read_room as read;

/// 瀏覽器進房查核結果，由傳輸入口轉成既有 HTTP 回應。
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum RoomEntryError {
    PasswordChangeRequired,
    Missing,
    Excluded,
    Store,
}

/// 先判斷首次改密限制，再查房間及排除名單。多種限制並存時，保留原入口優先序。
/// 呼叫端提供資料介面與排除查詢，查詢失敗時拒絕進房。
pub(crate) async fn authorize_room_entry<E, P>(
    rooms: &dyn crate::common::sql_mapper::room_message::RoomRepository,
    room_id: Option<&str>,
    initial_password: impl std::future::Future<Output = Result<bool, P>>,
    excluded: impl std::future::Future<Output = Result<bool, E>>,
) -> Result<(), RoomEntryError> {
    if initial_password.await.map_err(|_| RoomEntryError::Store)? {
        return Err(RoomEntryError::PasswordChangeRequired);
    }
    let room_id = room_id.ok_or(RoomEntryError::Missing)?;
    read(rooms, room_id).await.map_err(|error| match error {
        DetailsError::Store(_) => RoomEntryError::Store,
        DetailsError::Invalid | DetailsError::Missing | DetailsError::Mismatch => {
            RoomEntryError::Missing
        }
    })?;
    if excluded.await.map_err(|_| RoomEntryError::Store)? {
        return Err(RoomEntryError::Excluded);
    }
    Ok(())
}
