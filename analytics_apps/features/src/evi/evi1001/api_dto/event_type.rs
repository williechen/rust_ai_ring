use std::sync::Arc;

use sqlx::PgPool;

/// 事件代碼保留原始值，僅驗既有位元組長度及前後空白界線。
pub fn valid(value: &str) -> bool {
    !value.is_empty() && value.len() <= 128 && value.trim() == value
}

/// 此切片只接受UTC的明確日期時間；真正日期由PostgreSQL型別再次核對。
pub fn utc_timestamp(value: &str) -> bool {
    let b = value.as_bytes();
    if b.len() < 20 || b.len() > 27 || b.last() != Some(&b'Z') {
        return false;
    }
    for i in [4, 7, 10, 13, 16] {
        if b[i]
            != match i {
                4 | 7 => b'-',
                10 => b'T',
                _ => b':',
            }
        {
            return false;
        }
    }
    if !(0..19)
        .filter(|i| ![4, 7, 10, 13, 16].contains(i))
        .all(|i| b[i].is_ascii_digit())
    {
        return false;
    }
    if &value[11..13] > "23" || &value[14..16] > "59" || &value[17..19] > "59" {
        return false;
    }
    b.len() == 20
        || (b[19] == b'.' && b.len() >= 22 && b[20..b.len() - 1].iter().all(u8::is_ascii_digit))
}

#[derive(Clone)]
pub struct IngestState {
    pub pool: PgPool,
    pub tokens: Arc<IngestTokens>,
}

#[derive(Clone)]
pub struct IngestTokens {
    pub chat: String,
    pub pet: String,
}

impl IngestTokens {
    /// 建立兩個各自獨立的接收憑證，設定有誤時只回傳通用錯誤。
    pub fn new(chat: String, pet: String) -> Result<Self, &'static str> {
        if chat.is_empty() || pet.is_empty() || chat == pet || chat.len() > 512 || pet.len() > 512 {
            return Err("來源憑證設定不合法");
        }
        Ok(Self { chat, pet })
    }

    pub(crate) fn authorized(&self, source: &str, header: &str) -> bool {
        let token = match source {
            "web_chat" => &self.chat,
            "desktop_pet" => &self.pet,
            _ => return false,
        };
        // 不接受空憑證；固定長度逐位比較避免提早依內容退出。
        if token.is_empty() || token.len() > 512 {
            return false;
        }
        let expected = format!("Bearer {token}");
        let a = expected.as_bytes();
        let b = header.as_bytes();
        let mut diff = a.len() ^ b.len();
        for i in 0..a.len().max(b.len()) {
            diff |= usize::from(a.get(i).copied().unwrap_or(0) ^ b.get(i).copied().unwrap_or(0));
        }
        diff == 0
    }
}
