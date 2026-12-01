/// 判斷 Enter 是否仍屬編輯操作，避免輸入法組字或修飾鍵誤送表單。
///
/// # 輸入
/// 接收按鍵名稱、組字狀態、按鍵碼與四個修飾鍵狀態。
///
/// # 回傳
/// 只有 Enter 且仍在組字、按鍵碼為 229 或按下修飾鍵時回傳 true。
/// 一般 Enter 回傳 false，讓表單沿正常提交路徑處理。
pub(crate) fn reserved_enter(
    key: &str,
    composing: bool,
    code: u32,
    shift: bool,
    ctrl: bool,
    alt: bool,
    meta: bool,
) -> bool {
    key == "Enter" && (composing || code == 229 || shift || ctrl || alt || meta)
}
