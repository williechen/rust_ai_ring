use super::sql_mapper::{Lookup, PasswordChange, PasswordDao, PasswordOutcome};
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier};
use shared::auth::token_digest;

/// 核對本人原密碼、新密碼及 Email；更改與稽核、工作階段撤銷由同一交易提交。
pub(crate) async fn change(
    dao: &impl PasswordDao,
    raw: &str,
    current: &str,
    password: &str,
    confirmation: &str,
    email: &str,
) -> Result<PasswordOutcome, ()> {
    if raw.len() != 64 || !raw.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Ok(PasswordOutcome::SignedOut);
    }
    let email = email.trim().to_ascii_lowercase();
    let Some((local, domain)) = email.split_once('@') else {
        return Ok(PasswordOutcome::Invalid);
    };
    if email.len() > 254
        || local.is_empty()
        || domain.contains('@')
        || !email.bytes().all(|b| b.is_ascii_graphic())
        || !domain.contains('.')
        || domain.starts_with('.')
        || domain.ends_with('.')
        || !(8..=128).contains(&password.len())
        || current.is_empty()
        || current.len() > 128
        || password != confirmation
        || current == password
    {
        return Ok(PasswordOutcome::Invalid);
    }
    let change = match dao.begin(&token_digest(raw)).await? {
        Lookup::Ready(change) => change,
        Lookup::SignedOut => return Ok(PasswordOutcome::SignedOut),
        Lookup::Forbidden => return Ok(PasswordOutcome::Forbidden),
    };
    let (snapshot, current, password) = (
        change.current_hash().to_owned(),
        current.to_owned(),
        password.to_owned(),
    );
    let hash = tokio::task::spawn_blocking(move || {
        let hash = PasswordHash::new(&snapshot).map_err(|_| ())?;
        let argon = Argon2::default();
        if argon.verify_password(current.as_bytes(), &hash).is_err() {
            return Ok(None);
        }
        argon
            .hash_password(password.as_bytes())
            .map(|hash| Some(hash.to_string()))
            .map_err(|_| ())
    })
    .await
    .map_err(|_| ())??;
    match hash {
        Some(next) => change.finish(&next, &email).await,
        None => Ok(PasswordOutcome::Invalid),
    }
}

/// 驗證頁面及本人變更權限，再續期；拒絕不更改資料。
pub(crate) async fn visit(
    dao: &impl super::sql_mapper::PasswordPageDao,
    raw: &str,
    idle: i64,
) -> Result<Lookup<i64>, ()> {
    dao.read_and_renew(&token_digest(raw), idle).await
}
