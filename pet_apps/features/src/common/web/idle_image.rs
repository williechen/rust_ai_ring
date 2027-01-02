//! 生活窗待機圖片的跨功能呈現資料。
use leptos::prelude::*;

/// 由 PCM2002 載入，PWB2001 在待機時顯示。
#[derive(Clone, Copy)]
pub struct IdleImage {
    pub source: RwSignal<Option<String>>,
    pub error: RwSignal<Option<String>>,
    pub loaded: RwSignal<bool>,
}
