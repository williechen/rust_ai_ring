use super::api_dto::{Catalog, RegisterForm};
use super::web_dto::{Registration, Row, SourcePage};

pub(super) fn page(
    catalog: Catalog,
    csrf: String,
    form: RegisterForm,
    notice: Option<&'static str>,
) -> SourcePage {
    SourcePage {
        rows: catalog
            .sources
            .into_iter()
            .map(|source| Row {
                anchor: format!("source-{}", source.id),
                audit_href: format!("/sdm/sdm1001/list-source-registration-audit/{}", source.id),
                name: source.name,
                code: source.code,
                registrant: source.registrant,
            })
            .collect(),
        register: catalog.can_register.then_some(Registration {
            csrf,
            entered_name: form.display_name,
            entered_code: form.source_code,
        }),
        notice,
    }
}
