pub use crate::msg::msg2001::api_service::implementation::DetailsError;
pub use crate::msg::msg2001::api_service::implementation::read_room as read;

/// 瀏覽器進房查核結果，由傳輸入口轉成既有 HTTP 回應。
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum RoomEntryError {
    Missing,
    Excluded,
    Store,
}

/// 先查核指定房間，再執行已登入會員的房間排除查詢。
/// 呼叫端提供資料介面與排除查詢，查詢失敗時拒絕進房。
pub(crate) async fn authorize_room_entry<E>(
    rooms: &dyn crate::common::sql_mapper::room_message::RoomRepository,
    room_id: &str,
    excluded: impl std::future::Future<Output = Result<bool, E>>,
) -> Result<(), RoomEntryError> {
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
