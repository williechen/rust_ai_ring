// 外觀操作只在 WASM 前端呼叫；原生建置保留型別檢查。
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(crate) mod bridge;
pub mod editor;
pub(crate) mod idle_image;
