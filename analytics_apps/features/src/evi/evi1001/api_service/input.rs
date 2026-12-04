use crate::evi::evi1001::api_dto::EventInput;

pub fn valid_event_type(value: &str) -> bool {
    crate::evi::evi1001::api_dto::event_type::valid(value)
}

pub fn valid_event(event: &EventInput) -> bool {
    event.schema_version == 1
        && !event.event_id.is_nil()
        && matches!(event.source_app.as_str(), "web_chat" | "desktop_pet")
        && valid_event_type(&event.event_type)
        && event
            .occurred_at
            .as_deref()
            .is_none_or(crate::evi::evi1001::api_dto::event_type::utc_timestamp)
}
