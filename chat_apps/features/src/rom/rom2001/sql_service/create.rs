use std::sync::Arc;

use sqlx::{SqliteConnection, SqlitePool};

use crate::rom::rom2001::api_dto::implementation::MemberRoomInput;
use crate::rom::rom2001::api_service::implementation::MemberRoomStore;
use crate::rom::rom2001::sql_mapper::{
    CreateRoomAction, CreateRoomFailure, CreateRoomPassword, CreateRoomSession,
};

const CREATE_ACTION: &str = "member-room-create";

#[derive(Clone)]
pub struct CreateRoomState {
    pub pool: SqlitePool,
    pub sessions: Arc<dyn CreateRoomSession>,
    pub passwords: Arc<dyn CreateRoomPassword>,
    pub actions: Arc<dyn CreateRoomAction>,
}

impl CreateRoomState {
    /// 由組裝入口注入三種會員查核能力，供兩個建房入口共用。
    pub fn new(
        pool: SqlitePool,
        sessions: Arc<dyn CreateRoomSession>,
        passwords: Arc<dyn CreateRoomPassword>,
        actions: Arc<dyn CreateRoomAction>,
    ) -> Self {
        Self {
            pool,
            sessions,
            passwords,
            actions,
        }
    }

    /// 用同一 ROM2001 用例建立房間，身分只取自已解析的 Session 摘要。
    pub async fn create(
        &self,
        digest: String,
        name: String,
        category: String,
    ) -> Result<
        String,
        crate::rom::rom2001::api_service::implementation::MemberRoomError<CreateRoomFailure>,
    > {
        crate::rom::rom2001::api_service::implementation::create(
            &CreateRoomAdapter {
                state: self,
                digest,
            },
            MemberRoomInput { name, category },
        )
        .await
    }
}

struct CreateRoomAdapter<'a> {
    state: &'a CreateRoomState,
    digest: String,
}

async fn member_for_create(
    state: &CreateRoomState,
    connection: &mut SqliteConnection,
    digest: &str,
) -> Result<String, CreateRoomFailure> {
    let member = state
        .sessions
        .active_member(connection, digest)
        .await
        .map_err(|_| CreateRoomFailure::Unavailable)?
        .ok_or(CreateRoomFailure::Unauthorized)?;
    if state
        .passwords
        .requires_change(connection, &member)
        .await
        .map_err(|_| CreateRoomFailure::Unavailable)?
        || !state
            .actions
            .allowed(connection, &member, CREATE_ACTION)
            .await
            .map_err(|_| CreateRoomFailure::Unavailable)?
    {
        return Err(CreateRoomFailure::Forbidden);
    }
    Ok(member)
}

fn db_error(error: sqlx::Error) -> CreateRoomFailure {
    match error {
        sqlx::Error::Database(database) if database.is_unique_violation() => {
            CreateRoomFailure::Conflict
        }
        _ => CreateRoomFailure::Unavailable,
    }
}

impl MemberRoomStore for CreateRoomAdapter<'_> {
    type Error = CreateRoomFailure;

    async fn authorize(&self) -> Result<(), Self::Error> {
        let mut connection = self.state.pool.acquire().await.map_err(db_error)?;
        member_for_create(self.state, &mut connection, &self.digest).await?;
        Ok(())
    }

    async fn create_checked(
        &self,
        input: MemberRoomInput,
        id: String,
    ) -> Result<String, Self::Error> {
        let mut transaction = self
            .state
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(db_error)?;
        let owner = member_for_create(self.state, &mut transaction, &self.digest).await?;
        let registered: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM codemap WHERE category='room_category' AND code=?1)",
        )
        .bind(&input.category)
        .fetch_one(&mut *transaction)
        .await
        .map_err(db_error)?;
        if !registered {
            return Err(CreateRoomFailure::UnknownCategory);
        }
        sqlx::query("INSERT INTO rooms(id,category_room_id,name,desc,created_at,updated_at) VALUES(?1,?2,?3,'',CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)")
            .bind(&id).bind(&input.category).bind(&input.name)
            .execute(&mut *transaction).await.map_err(db_error)?;
        crate::rom::rom2001::sql_service::ownership::record_owner(&mut transaction, &id, &owner)
            .await
            .map_err(db_error)?;
        let saved: (String, String, String, String) =
            sqlx::query_as("SELECT r.id,r.name,r.category_room_id,c.value FROM rooms r JOIN codemap c ON c.category='room_category' AND c.code=r.category_room_id WHERE r.id=?1")
                .bind(&id)
                .fetch_one(&mut *transaction)
                .await
                .map_err(db_error)?;
        if (saved.0, saved.1, saved.2) != (id.clone(), input.name, input.category) {
            return Err(CreateRoomFailure::Unavailable);
        }
        transaction.commit().await.map_err(db_error)?;
        Ok(id)
    }
}
