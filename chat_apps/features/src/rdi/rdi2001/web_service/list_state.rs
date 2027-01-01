#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RoomListItem {
    pub id: String,
    pub name: String,
    pub category_label: Option<String>,
}

#[cfg(test)]
pub(crate) fn test_room(id: &str, name: &str) -> RoomListItem {
    RoomListItem {
        id: id.into(),
        name: name.into(),
        category_label: None,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PopularRoomItem {
    pub id: String,
    pub name: String,
    pub online_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CategoryItem {
    pub code: String,
    pub label: String,
}
