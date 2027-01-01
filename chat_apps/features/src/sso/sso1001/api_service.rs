use super::sql_mapper::{BootstrapDao, BootstrapOutcome};
use argon2::{Argon2, PasswordHasher};

/// 將首次啟動密碼加鹽雜湊後交給原子初始化；不記錄明碼或雜湊。
pub(crate) async fn initialize(dao: &impl BootstrapDao) -> Result<BootstrapOutcome, &'static str> {
    let hash = tokio::task::spawn_blocking(|| {
        Argon2::default()
            .hash_password(b"admin")
            .map(|hash| hash.to_string())
            .map_err(|_| "無法加鹽雜湊管理密碼")
    })
    .await
    .map_err(|_| "無法完成管理密碼工作")??;
    dao.initialize(&hash)
        .await
        .map_err(|_| "無法初始化管理身分")
}

use super::sql_mapper::{LoginAttempt, LoginDao};
use argon2::{PasswordHash, PasswordVerifier};
use shared::{auth::token_digest, login_wait};

/// 管理登入的業務結果；憑證不實作 Debug 或序列化。
pub(crate) enum LoginOutcome {
    Denied,
    Waiting(String),
    Accepted { token: String, restricted: bool },
}

/// 登入管理身分；其他登入先更新等待狀態時重新讀取並判斷。
pub(crate) async fn login(
    dao: &impl LoginDao,
    account: &str,
    password: &str,
    idle_seconds: i64,
) -> Result<LoginOutcome, ()> {
    if !(60..=86_400).contains(&idle_seconds) {
        return Err(());
    }
    let account = account.trim();
    if account.is_empty() || account.len() > 32 || password.is_empty() || password.len() > 128 {
        return Ok(LoginOutcome::Denied);
    }
    for _ in 0..login_wait::LOGIN_ROUNDS {
        if let Some(outcome) = try_login(dao, account, password, idle_seconds).await? {
            return Ok(outcome);
        }
    }
    Err(())
}

/// 讀取一次狀態並驗證密碼；狀態已被其他登入更新時回傳 `None`。
async fn try_login(
    dao: &impl LoginDao,
    account: &str,
    password: &str,
    idle_seconds: i64,
) -> Result<Option<LoginOutcome>, ()> {
    let Some(attempt) = dao.start(account).await? else {
        return Ok(Some(LoginOutcome::Denied));
    };
    let now = attempt.now().await?;
    let waiting = attempt.waiting().clone();
    if [&waiting.failures, &waiting.delay, &waiting.until]
        .into_iter()
        .any(|v| v.is_empty() || !v.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err(());
    }
    let remaining = login_wait::remaining(&waiting, now).map_err(|_| ())?;
    if remaining != "0" {
        return Ok(Some(LoginOutcome::Waiting(remaining)));
    }
    let (hash, password) = (attempt.password_hash().to_owned(), password.to_owned());
    let valid = tokio::task::spawn_blocking(move || {
        let hash = PasswordHash::new(&hash).map_err(|_| ())?;
        Ok(Argon2::default()
            .verify_password(password.as_bytes(), &hash)
            .is_ok())
    })
    .await
    .map_err(|_| ())??;
    if !valid {
        let current = attempt.now().await?;
        let next = login_wait::failed(&waiting, current).map_err(|_| ())?;
        let recorded = attempt.reject(next).await?;
        return Ok(recorded.then_some(LoginOutcome::Denied));
    }
    let token = format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    );
    let restricted = attempt.restricted();
    let accepted = attempt.accept(&token_digest(&token), idle_seconds).await?;
    Ok(accepted.then_some(LoginOutcome::Accepted { token, restricted }))
}

/// 登出只撤銷本次管理工作階段，不接觸前台或管理員的其他裝置。
pub(crate) async fn logout(dao: &impl super::sql_mapper::LogoutDao, raw: &str) -> Result<(), ()> {
    dao.revoke(&token_digest(raw)).await
}
