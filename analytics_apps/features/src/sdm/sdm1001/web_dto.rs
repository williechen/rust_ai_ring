pub(super) struct Row {
    pub anchor: String,
    pub audit_href: String,
    pub name: String,
    pub code: String,
    pub registrant: String,
}

pub(super) struct SourcePage {
    pub rows: Vec<Row>,
    pub register: Option<Registration>,
    pub notice: Option<&'static str>,
}

pub(super) struct Registration {
    pub csrf: String,
    pub entered_name: String,
    pub entered_code: String,
}
