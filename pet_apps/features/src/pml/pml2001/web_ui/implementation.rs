use crate::pml::pml2001::api_dto::implementation::IdleAction;
use crate::pml::pml2001::api_dto::implementation::IdleStatus;
use leptos::prelude::*;

#[component]
pub(crate) fn NaturalActivity(id: String) -> impl IntoView {
    let current = RwSignal::new(None::<IdleStatus>);
    let error = RwSignal::new(false);
    let alive = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
    let guard = alive.clone();

    on_cleanup(move || guard.store(false, std::sync::atomic::Ordering::Relaxed));

    let load = {
        let id = id.clone();
        move || {
            let id = id.clone();
            let alive = alive.clone();
            wasm_bindgen_futures::spawn_local(async move {
                let result = crate::pml::pml2001::web_service::implementation::read(&id).await;
                if !alive.load(std::sync::atomic::Ordering::Relaxed) {
                    return;
                }
                error.set(result.is_err());
                if let Ok(status) = result {
                    current.set(Some(status));
                }
            });
        }
    };

    load();

    let interval = gloo_timers::callback::Interval::new(1000, load);

    let _interval = StoredValue::new_local(interval);

    view! {
    <p class="control-context-note"
        data-idle-activity=move||current.with(|s|s.as_ref().and_then(|s|s.action).map(|a|
            match a{
                IdleAction::Idle=>"idle",
                IdleAction::Sleep=>"sleep",
                IdleAction::Sit=>"sit",
                IdleAction::Walk=>"walk"
            }
        ).unwrap_or("caged"))
        role="status">
        {move||
            if error.get(){
                "自然活動讀取失敗，稍後重試".to_owned()
            }else{
                current.with(|s|match s.as_ref().and_then(|s|s.action){
                    Some(IdleAction::Idle)=>"目前自然活動：發呆".into(),
                    Some(IdleAction::Sleep)=>"目前自然活動：睡覺".into(),
                    Some(IdleAction::Sit)=>"目前自然活動：坐下".into(),
                    Some(IdleAction::Walk)=>"目前自然活動：散步".into(),
                    None=>"尚未出籠".into()
                })
            }
        }
    </p>}
}

#[component]
pub(crate) fn IdleChoices(
    status: ArcRwSignal<Option<crate::pml::pml2001::api_service::control::ActivityStatus>>,
    busy: ReadSignal<bool>,
    action: Callback<crate::pml::pml2001::api_service::control::ActivityAction>,
) -> impl IntoView {
    use crate::pml::pml2001::api_service::control::ActivityAction::*;
    let ready = {
        let status = status.clone();
        move || busy.get() || status.with(Option::is_none)
    };
    let active_walk = {
        let status = status.clone();
        move || status.with(|s| s.as_ref().is_some_and(|s| s.roaming))
    };
    let active_sit = {
        let status = status.clone();
        move || status.with(|s| s.as_ref().is_some_and(|s| s.sitting))
    };
    let walk_label = {
        let status = status.clone();
        move || {
            status
                .with(|s| s.as_ref().and_then(|s| s.walk_label.clone()))
                .unwrap_or_else(|| "散步".into())
        }
    };
    let sit_label = {
        let status = status.clone();
        move || {
            status
                .with(|s| s.as_ref().and_then(|s| s.sit_label.clone()))
                .unwrap_or_else(|| "坐下".into())
        }
    };
    view! {
        <section class="control-activity" aria-label="所選寵物活動">
            <h3>"目前活動"</h3>
            <p>"只設定閒置亂數候選，不立即觸發活動。首次五分鐘無回應，之後每隔亂數5–15分鐘重選。"</p>
            <div class="control-activity-actions"
                role="group"
                aria-label="活動模式">
                <label>
                    <input type="radio"
                        name="idle-choice"
                        data-idle-choice="none"
                        disabled=ready.clone()
                        prop:checked={let state=status.clone();move||state.with(|s|s.as_ref().is_some_and(|s|!s.roaming&&!s.sitting))}
                        on:change=move |_|action.run(Clear)/>"都關閉"
                </label>
                <label>
                    <input type="radio"
                        name="idle-choice"
                        data-idle-choice="sit"
                        disabled=ready.clone()
                        prop:checked=active_sit
                        on:change=move |_|action.run(Sit)/>{sit_label}
                </label>
                <label>
                    <input type="radio"
                        name="idle-choice"
                        data-idle-choice="walk"
                        disabled=ready.clone()
                        prop:checked=active_walk
                        on:change=move |_|action.run(Walk)/>{walk_label}
                </label>
            </div>
        </section>
    }
}

use crate::pml::pml2001::api_service::control::ActivityAction;
use crate::scm::scm2001::web_service::navigation::ControlPage;
use leptos::task::spawn_local;

#[component]
pub(crate) fn ActivityWorkspace(
    id: String,
    busy: ReadSignal<bool>,
    set_busy: WriteSignal<bool>,
    page: RwSignal<ControlPage>,
) -> impl IntoView {
    use crate::pml::pml2001::api_service::control::ActivityAction::*;

    let natural_id = id.clone();
    let status = ArcRwSignal::new(None::<crate::common::web::bridge::ActivityStatus>);
    let error = ArcRwSignal::new(None::<String>);

    let find_confirmed = RwSignal::new(false);

    let action = Callback::new({
        let (status, error) = (status.clone(), error.clone());
        move |choice: ActivityAction| {
            if busy.get_untracked() {
                return;
            }
            set_busy.set(true);
            error.set(None);
            if choice != Refresh {
                find_confirmed.set(false);
            }
            let id = id.clone();
            let (status, error) = (status.clone(), error.clone());
            spawn_local(async move {
                let result = crate::pml::pml2001::web_service::control::activity(&id, choice).await;
                match result {
                    Ok(outcome) => {
                        if choice == Find && outcome.command_confirmed {
                            find_confirmed.set(true);
                        }
                        match outcome.status {
                            Ok(next) => {
                                status.set(Some(next));
                            }
                            Err(message) => {
                                status.set(None);
                                let prefix = if outcome.command_confirmed {
                                    "操作已回報成功，狀態讀取失敗"
                                } else {
                                    "狀態讀取失敗"
                                };
                                error.set(Some(format!(
                                    "{prefix}：{message}；請按更新活動確認，勿重送。"
                                )));
                            }
                        }
                    }
                    Err(message) => {
                        status.set(None);
                        error.set(Some(format!(
                            "操作結果未確認：{message}；請先更新活動，勿直接重送。"
                        )));
                    }
                }
                set_busy.set(false);
            });
        }
    });

    Effect::new(move |_| action.run(Refresh));
    #[cfg(target_arch = "wasm32")]
    {
        use leptos::leptos_dom::helpers::window_event_listener_untyped;

        let listener =
            window_event_listener_untyped("pet-life-recovered", move |_| action.run(Refresh));
        on_cleanup(move || listener.remove());
    }

    let ready = {
        let status = status.clone();
        move || busy.get() || status.with(Option::is_none)
    };

    let is_outside = {
        let status = status.clone();
        move || status.with(|state| state.as_ref().is_some_and(|state| state.outside))
    };

    let caption = {
        let status = status.clone();
        move || {
            status.with(|value| match value {
                Some(state) if state.outside => "已出籠",
                Some(_) => "已回籠",
                None if busy.get() => "正在讀取狀態…",
                None => "目前狀態未確認",
            })
        }
    };

    let outside_action = is_outside.clone();

    view! {
        <div class="pet-workspace">
            <div class="pet-workspace-bar"
                role="group"
                aria-label="生活窗操作">
                <span class="pet-status-chip" role="status">{caption}</span>
                <button class="control-primary"
                    type="button"
                    disabled=ready.clone()
                    on:click=move |_| action.run(if outside_action() { Cage } else { Open })>
                    {move || if is_outside() { "回籠" } else { "出籠" }}
                </button>
                <button type="button"
                    data-action="refresh"
                    disabled=move || busy.get()
                    on:click=move |_| action.run(Refresh)
                >"更新活動"</button>
                <button type="button"
                    disabled=ready.clone()
                    on:click=move |_| action.run(Find)
                >"找回生活窗"</button>
            </div>
            <div class="pet-find-feedback" role="status">
                {move || if find_confirmed.get() { "已請系統顯示生活窗" } else { "" }}
            </div>
            <crate::pml::pml2001::web_ui::implementation::NaturalActivity id=natural_id/>
            {move || error.get().map(|message| view! { <p class="control-error" role="alert">{message}</p> })}
            <div class="pet-workspace-columns">
                <div class="pet-workspace-side">
                    <crate::pml::pml2001::web_ui::implementation::IdleChoices status=status.clone() busy action />
                    <section class="pet-settings-prompt">
                        <h3>"調整寵物資料"</h3>
                        <p>"名字、喜好和啟動預設集中在設定。"</p>
                        <button type="button"
                            on:click=move |_| {
                                page.set(ControlPage::Settings);
                                ControlPage::Settings.focus_tab();
                            }
                        >"前往設定"</button>
                    </section>
                </div>
            </div>
        </div>
    }
}

#[component]
pub(crate) fn StartupPreferences(selected: ReadSignal<Option<String>>) -> impl IntoView {
    let (current, set_current) = signal(None::<(String, bool)>);
    let (error, set_error) = signal(None::<String>);
    let (busy, set_busy) = signal(false);
    let generation = RwSignal::new(0_u64);

    let request = move |choice| {
        let Some(id) = selected.get_untracked() else {
            return;
        };
        set_error.set(None);
        set_busy.set(true);
        let request_id = generation.get_untracked().wrapping_add(1);
        generation.set(request_id);
        spawn_local(async move {
            let result =
                crate::pml::pml2001::web_service::control::startup_preference(&id, choice).await;
            if generation.get_untracked() != request_id
                || selected.get_untracked().as_deref() != Some(&id)
            {
                return;
            }
            match result {
                Ok(status) => set_current.set(Some((id, status.default_caged))),
                Err(message) => set_error.set(Some(message)),
            }
            set_busy.set(false);
        });
    };

    Effect::new(move |_| {
        let id = selected.get();
        generation.update(|current| *current = current.wrapping_add(1));
        set_current.set(None);
        set_busy.set(false);
        set_error.set(None);
        if id.is_some() {
            request(0);
        }
    });

    view! {
        <p role="status">
            {move || {
            if busy.get() {
                "正在讀取或更新啟動預設…".to_owned()
            } else if let Some(message) = error.get() {
                message
            } else if let Some((_, caged)) = current.get() {
                if caged { "啟動時留籠" } else { "啟動時出籠" }.to_owned()
            } else {
                "請先選擇寵物。".to_owned()
            }
        }}</p>
        <div class="control-activity-actions">
            <button type="button"
                disabled=move || busy.get() || selected.with(Option::is_none)
                on:click=move |_| request(3)>"啟動時出籠"</button>
            <button type="button"
                disabled=move || busy.get() || selected.with(Option::is_none)
                on:click=move |_| request(4)>"啟動時留籠"</button>
        </div>
    }
}
