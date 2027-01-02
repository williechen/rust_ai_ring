//! 載入目前生活窗的待機圖片，並在寵物資料變更後重新讀取。
use crate::common::web::bridge::listen_pet_profile;
use crate::common::web::idle_image::IdleImage;
use crate::pcm::pcm2002::web_service::bridge::get_idle_appearance;
use leptos::prelude::*;
use leptos::task::spawn_local;

/// 先訂閱變更再讀取，較舊的讀取結果不覆蓋較新的要求。
pub(crate) fn watch() -> IdleImage {
    let image = IdleImage {
        source: RwSignal::new(None),
        error: RwSignal::new(None),
        loaded: RwSignal::new(false),
    };
    let ready = RwSignal::new(false);
    let refresh = RwSignal::new(0u64);
    spawn_local(async move {
        let _ = listen_pet_profile(move |_| refresh.update(|n| *n += 1)).await;
        ready.set(true);
    });
    Effect::new(move |_| {
        if !ready.get() {
            return;
        }
        let request = refresh.get();
        spawn_local(async move {
            let result = get_idle_appearance().await;
            if request != refresh.get_untracked() {
                return;
            }
            image.loaded.set(true);
            match result {
                Ok(uri) => {
                    image.source.set(uri);
                    image.error.set(None);
                }
                Err(message) => image.error.set(Some(message)),
            }
        });
    });
    image
}
