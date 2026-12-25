pub use crate::rom::rom2001::api_dto::implementation::MemberRoomInput;
use std::future::Future;

pub trait MemberRoomStore {
    type Error;
    fn authorize(&self) -> impl Future<Output = Result<(), Self::Error>> + Send;
    /// 在同一寫入交易重驗工作階段、權限與分類，再提交房間資料。
    fn create_checked(
        &self,
        input: MemberRoomInput,
        id: String,
    ) -> impl Future<Output = Result<String, Self::Error>> + Send;
}

#[derive(Debug)]
pub enum MemberRoomError<E> {
    InvalidName,
    Store(E),
}

pub async fn create<S: MemberRoomStore>(
    store: &S,
    input: MemberRoomInput,
) -> Result<String, MemberRoomError<S::Error>> {
    store.authorize().await.map_err(MemberRoomError::Store)?;
    crate::rom::rom2001::api_service::create::validate_room_name(&input.name)
        .map_err(|_| MemberRoomError::InvalidName)?;
    store
        .create_checked(input, uuid::Uuid::new_v4().to_string())
        .await
        .map_err(MemberRoomError::Store)
}
