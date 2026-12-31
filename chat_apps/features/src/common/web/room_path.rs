/// 只接受規範化的 UUID 房間路徑，拒絕查詢字串、片段及多餘路徑段。
pub(crate) fn canonical_room_id(path: &str) -> Option<String> {
    let raw = path.strip_prefix("/msg/msg2001/room/")?;
    let id = uuid::Uuid::parse_str(raw).ok()?;
    (id.to_string() == raw).then(|| id.to_string())
}

#[cfg(test)]
mod tests {
    use crate::common::web::room_path::*;
    #[test]
    fn canonical_room_path_is_fail_closed() {
        let id = "00000000-0000-0000-0000-000000000001";
        assert_eq!(
            canonical_room_id(&format!("/msg/msg2001/room/{id}")),
            Some(id.into())
        );
        for invalid in [
            "/room/",
            "/msg/msg2001/room/not-a-uuid",
            "/msg/msg2001/room/00000000000000000000000000000001",
            "/msg/msg2001/room/00000000-0000-0000-0000-000000000001/extra",
            "/msg/msg2001/room/00000000-0000-0000-0000-000000000001?x=1",
        ] {
            assert_eq!(canonical_room_id(invalid), None, "{invalid}");
        }
    }
}
