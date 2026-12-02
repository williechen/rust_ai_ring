/// 驗證並正規化新寵物名稱，避免無效名稱進入持久化交易。
///
/// # 輸入與回傳
/// 接收原始名稱；拒絕任何控制字元，再去除前後空白，回傳 1 至 32 個字元的名稱。
/// 不符合條件時回傳錯誤，不呼叫儲存介面。
pub fn normalize_new_pet_name(input: &str) -> Result<String, String> {
    // 必須在 trim 前檢查；避免尾端換行被當一般空白悄悄吃掉。
    if input.chars().any(char::is_control) {
        return Err("寵物名稱不得含控制字元".into());
    }
    let name = input.trim();
    if name.is_empty() || name.chars().count() > 32 {
        return Err("寵物名稱須為 1 到 32 字元".into());
    }
    Ok(name.to_owned())
}

#[cfg(test)]
mod name_tests {
    use crate::pcm::pcm2001::api_service::creation::normalize_new_pet_name;

    #[test]
    fn normalized_name_preserves_unicode_and_rejects_controls() {
        assert_eq!(normalize_new_pet_name("  小橘  "), Ok("小橘".into()));
        assert_eq!(
            normalize_new_pet_name(&"寵".repeat(32)),
            Ok("寵".repeat(32))
        );
        for invalid in ["", "  ", "小\0橘", "小\n橘", "小\t橘", "\u{7f}"] {
            assert!(normalize_new_pet_name(invalid).is_err(), "{invalid:?}");
        }
        assert!(normalize_new_pet_name(&"寵".repeat(33)).is_err());
    }
}
diff --git a/pet_apps/features/src/pcm/pcm2001/api_service/implementation.rs b/pet_apps/features/src/pcm/pcm2001/api_service/implementation.rs
new file mode 100644
index 0000000000000000000000000000000000000000..2497fd139059527d8a3fb65223cd1203db27c961
--- /dev/null
++ b/pet_apps/features/src/pcm/pcm2001/api_service/implementation.rs
@@ -0,0 +1,135 @@
use serde::Deserialize;
use std::future::Future;

pub trait PetDeletion {
    fn delete(
        &self,
        id: &str,
        expected_name: &str,
    ) -> impl Future<Output = Result<(), String>> + Send;
}

/// 確認的識別與名稱必須一併送入原子刪除。
pub async fn delete(store: &impl PetDeletion, id: &str, name: &str) -> Result<(), String> {
    if id.is_empty() || name.trim().is_empty() {
        return Err("請確認要刪除的寵物".into());
    }
    store.delete(id, name).await
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct CreatedPet {
    pub id: String,
    pub name: String,
    pub species: String,
}

/// 建立與讀回清單的邊界不提供出籠操作。
pub trait PetCreation {
    fn create(&self, name: String) -> impl Future<Output = Result<CreatedPet, String>>;
    fn list(&self) -> impl Future<Output = Result<Vec<CreatedPet>, String>>;
}

pub struct CreationResult {
    pub pet: CreatedPet,
    pub listing: Result<Vec<CreatedPet>, String>,
}

/// 建立預設回籠的寵物，並將建立結果與清單讀回結果分開保留。
///
/// # 輸入
/// 接收不提供出籠操作的建立介面，以及尚待驗證的名稱。
///
/// # 回傳與限制
/// 名稱驗證或建立失敗時回傳錯誤；建立成功後一定保留已提交身分。
/// 清單讀回失敗只記在 listing，不得回退為建立失敗或再次提交建立。
pub async fn create_caged(
    store: &impl PetCreation,
    name: String,
) -> Result<CreationResult, String> {
    let name = crate::pcm::pcm2001::api_service::creation::normalize_new_pet_name(&name)?;
    let pet = store.create(name).await?;
    let listing = store.list().await;
    Ok(CreationResult { pet, listing })
}

#[cfg(test)]
mod tests {
    use crate::pcm::pcm2001::api_service::implementation::*;
    use std::cell::RefCell;
    use std::task::Context;
    use std::task::Poll;
    use std::task::Waker;
    struct Store {
        calls: RefCell<Vec<String>>,
        fail_create: bool,
        fail_list: bool,
    }
    impl PetCreation for Store {
        async fn create(&self, name: String) -> Result<CreatedPet, String> {
            self.calls.borrow_mut().push(format!("create:{name}"));
            if self.fail_create {
                return Err("無法建立".into());
            }
            Ok(CreatedPet {
                id: "committed-id".into(),
                name,
                species: "tortoise".into(),
            })
        }
        async fn list(&self) -> Result<Vec<CreatedPet>, String> {
            self.calls.borrow_mut().push("list".into());
            if self.fail_list {
                Err("讀回失敗".into())
            } else {
                Ok(vec![])
            }
        }
    }
    fn store(fail_create: bool, fail_list: bool) -> Store {
        Store {
            calls: RefCell::new(vec![]),
            fail_create,
            fail_list,
        }
    }
    fn ready<T>(future: impl Future<Output = T>) -> T {
        let mut future = std::pin::pin!(future);
        match future
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
        {
            Poll::Ready(value) => value,
            Poll::Pending => panic!("測試儲存介面不應等待外部 I/O"),
        }
    }
    #[test]
    fn refresh_failure_keeps_committed_identity_without_recreating() {
        let s = store(false, true);
        let result = ready(create_caged(&s, " 小龜 ".into())).unwrap();
        assert_eq!(result.pet.id, "committed-id");
        assert_eq!(result.pet.name, "小龜");
        assert!(result.listing.is_err());
        assert_eq!(*s.calls.borrow(), ["create:小龜", "list"]);
    }
    #[test]
    fn rejected_input_or_failed_create_never_reads_or_changes_selection() {
        let s = store(false, false);
        assert!(ready(create_caged(&s, "龜\n".into())).is_err());
        assert!(s.calls.borrow().is_empty());
        let s = store(true, false);
        assert!(ready(create_caged(&s, "龜".into())).is_err());
        assert_eq!(*s.calls.borrow(), ["create:龜"]);
    }
    #[test]
    fn successful_creation_reads_once_and_preserves_wire_identity() {
        let s = store(false, false);
        let result = ready(create_caged(&s, "龜".into())).unwrap();
        assert_eq!(result.pet.species, "tortoise");
        assert!(result.listing.is_ok());
        assert_eq!(*s.calls.borrow(), ["create:龜", "list"]);
        let decoded: CreatedPet =
            serde_json::from_str(r#"{"id":"id","name":"龜","species":"tortoise"}"#).unwrap();
        assert_eq!(decoded.id, "id");
    }
}