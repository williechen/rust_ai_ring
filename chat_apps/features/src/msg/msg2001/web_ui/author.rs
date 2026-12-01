use crate::common::domain::MessageAuthor;

pub(crate) fn author_label(author: &MessageAuthor) -> String {
    match author {
        crate::common::domain::MessageAuthor::AnonymousUser => "訪客".to_string(),
        crate::common::domain::MessageAuthor::User { user_id } => format!("會員 {}", user_id),
        crate::common::domain::MessageAuthor::Ai { persona_id } => format!("AI {}", persona_id),
        crate::common::domain::MessageAuthor::System => "系統".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use crate::msg::msg2001::web_ui::author::*;
    #[test]
    fn original_author_labels_are_preserved() {
        assert_eq!(author_label(&MessageAuthor::AnonymousUser), "訪客");
        assert_eq!(
            author_label(&MessageAuthor::User {
                user_id: "u".into()
            }),
            "會員 u"
        );
        assert_eq!(
            author_label(&MessageAuthor::Ai {
                persona_id: "a".into()
            }),
            "AI a"
        );
        assert_eq!(author_label(&MessageAuthor::System), "系統");
    }
}
