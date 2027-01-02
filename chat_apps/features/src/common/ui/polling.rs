//! 頁面資料的定期更新；由各功能提供讀取與套用方式。

use leptos::prelude::*;
use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const INTERVAL: Duration = Duration::from_secs(5);

/// 立即讀取一次，之後每 5 秒更新；`trigger` 內讀取的訊號改變時也立即更新。
///
/// 讀取中收到 `trigger` 時，於該次讀取完成後補讀，避免保留改變前的結果。
pub(crate) fn poll<T, Fut>(
    loading: RwSignal<bool>,
    trigger: impl Fn() + 'static,
    read: impl Fn() -> Fut + 'static,
    apply: impl Fn(T) + 'static,
) where
    T: 'static,
    Fut: Future<Output = T> + 'static,
{
    let alive = Arc::new(AtomicBool::new(true));
    let again = Rc::new(Cell::new(false));
    let (read, apply) = (Rc::new(read), Rc::new(apply));
    let request = {
        let (alive, again) = (alive.clone(), again.clone());
        Rc::new(move || {
            if !alive.load(Ordering::Relaxed) || loading.get_untracked() {
                return;
            }
            loading.set(true);
            let (alive, again) = (alive.clone(), again.clone());
            let (read, apply) = (read.clone(), apply.clone());
            wasm_bindgen_futures::spawn_local(async move {
                loop {
                    again.set(false);
                    let result = read().await;
                    // 元件移除後訊號已釋放，晚到的結果不得套用。
                    if !alive.load(Ordering::Relaxed) {
                        return;
                    }
                    apply(result);
                    if !again.get() {
                        break;
                    }
                }
                loading.set(false);
            });
        })
    };
    let repeat = request.clone();
    Effect::new(move |_| {
        trigger();
        again.set(true);
        request();
    });
    let timer =
        leptos::leptos_dom::helpers::set_interval_with_handle(move || repeat(), INTERVAL).ok();
    on_cleanup(move || {
        alive.store(false, Ordering::Relaxed);
        if let Some(timer) = timer {
            timer.clear();
        }
    });
}
