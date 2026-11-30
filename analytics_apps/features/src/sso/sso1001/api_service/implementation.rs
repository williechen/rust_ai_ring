use shared::login_wait::WaitState;
use shared::login_wait::failed;
use shared::login_wait::remaining;
use std::future::Future;

pub struct SessionCredential {
    pub user_id: String,
    pub password_hash: String,
    pub fingerprint: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum RenewalError {
    Unavailable,
    Unauthorized,
}

pub trait SessionRenewal {
    fn credential(
        &self,
        digest: &str,
    ) -> impl Future<Output = Result<Option<SessionCredential>, RenewalError>> + Send;
    fn refresh(
        &self,
        digest: &str,
        credential: &SessionCredential,
    ) -> impl Future<Output = Result<Option<i64>, RenewalError>> + Send;
}

/// 只在回應通過授權後續期；轉接器必須在原子寫入時重驗憑證與期限。
pub async fn renew(store: &impl SessionRenewal, digest: &str) -> Result<i64, RenewalError> {
    let credential = store
        .credential(digest)
        .await?
        .ok_or(RenewalError::Unauthorized)?;
    if shared::auth::token_digest(&credential.password_hash) != credential.fingerprint {
        return Err(RenewalError::Unauthorized);
    }
    store
        .refresh(digest, &credential)
        .await?
        .ok_or(RenewalError::Unauthorized)
}

/// 登入等待儲存介面；交易與時鐘由Adapter提供。
pub trait AttemptStore {
    fn read(&mut self) -> impl std::future::Future<Output = Result<WaitState, String>> + Send;
    fn write(
        &mut self,
        state: &WaitState,
    ) -> impl std::future::Future<Output = Result<(), String>> + Send;
}

pub async fn pending(repo: &mut impl AttemptStore, now: u64) -> Result<String, String> {
    remaining(&repo.read().await?, now)
}

pub async fn reject(repo: &mut impl AttemptStore, now: u64) -> Result<String, String> {
    let next = failed(&repo.read().await?, now)?;
    let wait = remaining(&next, now)?;
    repo.write(&next).await?;
    Ok(wait)
}

pub async fn accepted(repo: &mut impl AttemptStore) -> Result<(), String> {
    repo.write(&WaitState::default()).await
}

#[cfg(test)]
mod tests {
    use crate::sso::sso1001::api_service::implementation::*;
    use std::sync::Mutex;
    use std::task::Context;
    use std::task::Poll;
    use std::task::Waker;

    struct Store {
        valid: bool,
        revoked: bool,
        calls: Mutex<Vec<&'static str>>,
    }
    impl SessionRenewal for Store {
        async fn credential(&self, _: &str) -> Result<Option<SessionCredential>, RenewalError> {
            self.calls.lock().unwrap().push("read");
            Ok(Some(SessionCredential {
                user_id: "user".into(),
                password_hash: "hash".into(),
                fingerprint: if self.valid {
                    shared::auth::token_digest("hash")
                } else {
                    "old".into()
                },
            }))
        }
        async fn refresh(
            &self,
            _: &str,
            _: &SessionCredential,
        ) -> Result<Option<i64>, RenewalError> {
            self.calls.lock().unwrap().push("refresh");
            Ok(if self.revoked { None } else { Some(300) })
        }
    }
    fn run<T>(future: impl Future<Output = T>) -> T {
        let mut future = std::pin::pin!(future);
        match future
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
        {
            Poll::Ready(value) => value,
            Poll::Pending => panic!("測試介面不應等待 I/O"),
        }
    }
    #[test]
    fn changed_credential_is_rejected_without_refresh() {
        let s = Store {
            valid: false,
            revoked: false,
            calls: Mutex::new(vec![]),
        };
        assert_eq!(run(renew(&s, "digest")), Err(RenewalError::Unauthorized));
        assert_eq!(*s.calls.lock().unwrap(), ["read"]);
    }
    #[test]
    fn revocation_at_write_is_not_reported_as_success() {
        let s = Store {
            valid: true,
            revoked: true,
            calls: Mutex::new(vec![]),
        };
        assert_eq!(run(renew(&s, "digest")), Err(RenewalError::Unauthorized));
        assert_eq!(*s.calls.lock().unwrap(), ["read", "refresh"]);
    }
    #[test]
    fn database_ttl_is_returned_after_exactly_one_refresh() {
        let s = Store {
            valid: true,
            revoked: false,
            calls: Mutex::new(vec![]),
        };
        assert_eq!(run(renew(&s, "digest")), Ok(300));
        assert_eq!(*s.calls.lock().unwrap(), ["read", "refresh"]);
    }
}
