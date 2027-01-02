use crate::common::domain::PetSnapshot;
#[cfg(test)]
use crate::common::domain::PetState;
use crate::common::web::idle_image::IdleImage;
use gloo_timers::callback::Interval;
use gloo_timers::callback::Timeout;
use leptos::prelude::*;

use wasm_bindgen_futures::spawn_local;

use crate::pwb::pwb2001::web_ui::component::frames::frame_uri;

use crate::pwb::pwb2001::web_ui::component::pose::PetPose;
use crate::pwb::pwb2001::web_ui::component::pose::project_pose;

// 拖曳桌面小寵物的控制把手組件
#[component]
pub fn DragHandle() -> impl IntoView {
    view! {
        <header
            class="drag-handle"
            data-tauri-drag-region
            aria-label="拖曳桌面小寵物"
        >
            <span
                class="drag-grip"
                data-tauri-drag-region
                aria-hidden="true"
            >
                "..."
            </span>
        </header>
    }
}

#[component]
pub fn AnimationClock(set_animation_phase: WriteSignal<bool>) -> impl IntoView {
    let interval = Interval::new(650, move || {
        set_animation_phase.update(|phase| *phase = !*phase);
    });
    let _interval = StoredValue::new_local(interval);

    ().into_any()
}

// 控制桌面小寵物眨眼的組件
#[component]
pub fn BlinkController(
    snapshot: ReadSignal<Option<PetSnapshot>>,
    set_blinking: WriteSignal<bool>,
) -> impl IntoView {
    let interval = Interval::new(4_000, move || {
        let is_idle = snapshot
            .get_untracked()
            .map(|snapshot| snapshot.state == crate::common::domain::PetState::Idle)
            .unwrap_or(false);

        if !is_idle {
            set_blinking.set(false);
            return;
        }

        set_blinking.set(true);

        Timeout::new(180, move || {
            set_blinking.set(false);
        })
        .forget();
    });

    // gloo_timers::Interval 是 !Send / !Sync。
    // 以 StoredValue::new_local() 保存在目前 Leptos 擁有者的本地儲存區，
    // 擁有者釋放時一起銷毀，計時器也隨之取消。
    let _interval = StoredValue::new_local(interval);

    ().into_any()
}

// 顯示桌面小寵物狀態的組件
#[component]
pub fn PetStatus(
    snapshot: ReadSignal<Option<PetSnapshot>>,
    blinking: ReadSignal<bool>,
    animation_phase: ReadSignal<bool>,
    #[prop(optional)] idle_image: Option<IdleImage>,
) -> impl IntoView {
    let pose = move || {
        snapshot
            .get()
            .map(|s| project_pose(s.state, blinking.get(), animation_phase.get()))
    };
    let label = move || match pose() {
        Some(PetPose::Idle) => "待機",
        Some(PetPose::Blink) => "眨眼",
        Some(PetPose::InteractA | PetPose::InteractB) => "互動",
        Some(PetPose::SleepA | PetPose::SleepB) => "睡覺",
        None => "載入中",
    };
    let revision = move || {
        snapshot
            .get()
            .map(|s| s.revision.to_string())
            .unwrap_or_else(|| "-".into())
    };
    let idle_source = move || {
        let pose = pose().unwrap_or(PetPose::Idle);
        if let Some(image) = idle_image.filter(|_| pose == PetPose::Idle) {
            if let Some(uri) = image.source.get() {
                return Some(uri);
            }
            if image.error.with(Option::is_some) || !image.loaded.get() {
                return None;
            }
        }
        Some(frame_uri(pose).to_owned())
    };
    let idle_error = move || idle_image.and_then(|image| image.error.get());
    view! {
        <section class="pet-status">
            <div class="pet-face"
                on:contextmenu=move |event| {
                    event.prevent_default();
                    let (x,y) = (event.client_x(),event.client_y());
                    spawn_local(async move {
                        if let Err(error) = crate::common::web::bridge::show_pet_context_menu(x,y).await {
                            web_sys::console::warn_1(&error.into());
                        }
                    });
                }>
                <img class=move || pose().map(PetPose::css_class)
                          .unwrap_or("pose-idle")
                    alt="寵物動畫"
                    src=idle_source
                />
            </div>
            <p class="pet-appearance-error" role="alert">{idle_error}</p>
            <strong>{label}</strong>
            <small>"revision "{revision}</small>
        </section>
    }
}

#[cfg(test)]
mod frame_render_tests {
    use crate::pwb::pwb2001::web_ui::component::activity::*;
    fn render(state: PetState) -> String {
        Owner::new().with(|| {
            let (snapshot, _) = signal(Some(PetSnapshot { state, revision: 7 }));
            let (blinking, _) = signal(false);
            let (animation_phase, _) = signal(false);
            view! { <PetStatus snapshot blinking animation_phase/> }.to_html()
        })
    }
    #[test]
    fn actual_pet_status_serializes_one_state_specific_image() {
        let idle = render(crate::common::domain::PetState::Idle);
        let sleeping = render(crate::common::domain::PetState::Sleeping);
        for html in [&idle, &sleeping] {
            assert_eq!(html.matches("<img ").count(), 1);
            assert!(html.contains("alt=\"寵物動畫\""));
            assert!(html.contains("data:image/svg+xml,"));
            assert!(!html.contains("🐢"));
        }
        let src = |html: &str| {
            html.split("src=\"")
                .nth(1)
                .unwrap()
                .split('"')
                .next()
                .unwrap()
                .to_owned()
        };
        assert_ne!(src(&idle), src(&sleeping));
    }
}
