use super::api_dto::{Catalog, Error, NewSource};
use super::sql_mapper::SourceStore;

pub(super) async fn list_sources(
    store: &impl SourceStore,
    session_hash: &str,
) -> Result<Catalog, Error> {
    store.list_sources(session_hash).await
}

pub(super) async fn create_source(
    store: &impl SourceStore,
    session_hash: &str,
    name: &str,
    code: &str,
) -> Result<(uuid::Uuid, bool), Error> {
    let input = validate(name, code)?;
    let id = uuid::Uuid::new_v4();
    let can_read = store.create_source(session_hash, id, input).await?;
    Ok((id, can_read))
}

fn validate(name: &str, code: &str) -> Result<NewSource, Error> {
    let name = name.trim();
    if !(1..=100).contains(&name.chars().count())
        || name.chars().any(char::is_control)
        || !(1..=64).contains(&code.len())
        || !code.as_bytes()[0].is_ascii_alphanumeric()
        || !code
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
    {
        return Err(Error::Invalid);
    }
    Ok(NewSource {
        name: name.to_owned(),
        code: code.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn src1001_unit_001_validates_without_rewriting_source_code() {
        for code in ["ABC", "abc", "Chat-a_1"] {
            let input = validate(" 聊天來源 ", code).unwrap();
            assert_eq!(input.name, "聊天來源");
            assert_eq!(input.code, code);
        }
        for code in [
            "", " abc", "abc ", "_abc", "漢字", "abc/def", "abc\t", "abc\n",
        ] {
            assert!(matches!(validate("合法", code), Err(Error::Invalid)));
        }
        assert!(matches!(validate("不\n合法", "ABC"), Err(Error::Invalid)));
        assert!(matches!(validate(" ", "ABC"), Err(Error::Invalid)));
        assert!(matches!(
            validate(&"字".repeat(101), "ABC"),
            Err(Error::Invalid)
        ));
        assert!(matches!(
            validate("合法", &"a".repeat(65)),
            Err(Error::Invalid)
        ));
    }
}

pub(super) async fn read_registration_audit(
    store: &impl SourceStore,
    session_hash: &str,
    id: uuid::Uuid,
) -> Result<super::api_dto::RegistrationAudit, Error> {
    store.read_registration_audit(session_hash, id).await
}
