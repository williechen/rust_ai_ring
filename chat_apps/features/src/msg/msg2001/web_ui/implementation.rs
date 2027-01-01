use crate::common::domain::ChatMessage;
#[cfg(target_arch = "wasm32")]
use crate::msg::msg2001::web_service::history::merge_history;
use crate::msg::msg2001::web_ui::author::author_label;
#[cfg(target_arch = "wasm32")]
use crate::msg::msg2001::web_ui::heading::room_heading;
use leptos::prelude::*;
use std::rc::Rc;

#[component]
pub(crate) fn HistoryFeedback(
    status: ReadSignal<String>,
    failed: RwSignal<bool>,
    loading: RwSignal<bool>,
    reload: Callback<()>,
) -> impl IntoView {
    view! {
        <p class="history-disclosure" role="status">{move || status.get()}</p>
        <Show when=move || failed.get()>
            <button type="button"
                class="history-reload"
                disabled=move || loading.get()
                on:click=move |_| reload.run(())>
                "重試歷史訊息"
            </button>
        </Show>
    }
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn restore_composer(input: &web_sys::HtmlTextAreaElement) {
    let _ = web_sys::HtmlElement::style(input).set_property("height", "44px");
    let _ = input.focus();
}

#[component]
pub(crate) fn ReconnectControl(
    failed: RwSignal<bool>,
    busy: RwSignal<bool>,
    reconnect: Callback<()>,
) -> impl IntoView {
    view! {
        <Show when=move||failed.get()>
            <button type="button"
                class="history-reload"
                data-action="reconnect"
                disabled=move||busy.get()
                on:click=move |_|reconnect.run(())>
                {move||if busy.get(){"連線中…"}else{"重新連線"}}
            </button>
        </Show>
    }
}

#[component]
pub(crate) fn ChatPage(room_id: String) -> impl IntoView {
    let (draft, set_draft) = signal(String::new());
    let message_area = NodeRef::<leptos::html::Div>::new();
    let composer = NodeRef::<leptos::html::Textarea>::new();

    let (connection, set_connection) = signal(String::from("尚未連線"));
    let (send_feedback, set_send_feedback) = signal(String::new());
    let (messages, set_messages) = signal(Vec::<ChatMessage>::new());
    let (history_status, set_history_status) = signal(String::from("正在載入歷史訊息"));
    let history_loading = RwSignal::new(false);
    let history_failed = RwSignal::new(false);
    let history_ready = RwSignal::new(false);
    #[cfg(target_arch = "wasm32")]
    let history_room = StoredValue::new(room_id.clone());
    #[cfg(target_arch = "wasm32")]
    let history_alive = {
        let alive = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
        let cleanup = alive.clone();
        on_cleanup(move || cleanup.store(false, std::sync::atomic::Ordering::Relaxed));
        StoredValue::new(alive)
    };
    let reload_history = Callback::new(move |()| {
        #[cfg(target_arch = "wasm32")]
        {
            if history_loading.get_untracked() {
                return;
            }
            history_loading.set(true);
            history_ready.set(false);
            set_history_status.set("正在載入歷史訊息".into());
            let id = history_room.get_value();
            let alive = history_alive.get_value();
            wasm_bindgen_futures::spawn_local(async move {
                let result =
                    crate::msg::msg2001::web_service::read_history::room_history(&id).await;
                if !alive.load(std::sync::atomic::Ordering::Relaxed) {
                    return;
                }
                history_failed.set(result.is_err());
                history_loading.set(false);
                match result {
                    Ok(history) => {
                        set_messages.update(|rows| {
                            *rows = merge_history(std::mem::take(rows), history);
                        });
                        history_ready.set(true);
                        set_history_status.set("已載入最近一百則歷史訊息".into());
                    }
                    Err(error) => set_history_status.set(error),
                }
            });
        }
    });
    #[cfg(target_arch = "wasm32")]
    reload_history.run(());

    let (room_title, set_room_title) = signal(format!("房間 {room_id}"));
    let name_failed = RwSignal::new(false);
    let name_loading = RwSignal::new(false);
    let name_target = StoredValue::new(room_id.clone());
    let name_alive = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
    let name_flag = StoredValue::new(name_alive.clone());
    on_cleanup(move || name_alive.store(false, std::sync::atomic::Ordering::Relaxed));
    let load_name = Callback::new(move |()| {
        if name_loading.get_untracked() {
            return;
        }
        name_loading.set(true);
        #[cfg(target_arch = "wasm32")]
        {
            let requested = name_target.get_value();
            let alive = name_flag.get_value();
            wasm_bindgen_futures::spawn_local(async move {
                let result =
                    crate::msg::msg2001::web_service::room_http::room_name(&requested).await;
                if !alive.load(std::sync::atomic::Ordering::Relaxed) {
                    return;
                }
                name_failed.set(result.is_err());
                set_room_title.set(room_heading(&requested, result));
                name_loading.set(false);
            });
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = (name_target, name_flag, set_room_title);
    });

    #[cfg(target_arch = "wasm32")]
    Effect::new(move |_| load_name.run(()));

    #[cfg(not(target_arch = "wasm32"))]
    let _ = (
        set_connection,
        set_room_title,
        set_messages,
        set_history_status,
    );

    let reconnect_failed = RwSignal::new(false);
    let reconnect_busy = RwSignal::new(false);
    let connected = RwSignal::new(false);
    #[cfg(target_arch = "wasm32")]
    let (socket, reconnect) = {
        let socket =
            Rc::new(crate::msg::msg2001::web_service::implementation::RoomConnection::default());
        let current = socket.clone();
        let target = room_id.clone();
        let current = StoredValue::new_local(current);
        let reconnect = Callback::new(move |()| {
            let current = current.get_value();
            current.connect(
                &target,
                set_messages,
                set_connection,
                set_send_feedback,
                reconnect_failed,
                reconnect_busy,
                connected,
                reload_history,
            )
        });
        let cleanup = StoredValue::new_local(socket.clone());
        on_cleanup(move || cleanup.get_value().dispose());
        Effect::new(move |_| reconnect.run(()));
        (socket, reconnect)
    };

    #[cfg(not(target_arch = "wasm32"))]
    let (socket, reconnect) = (
        Rc::new(crate::msg::msg2001::web_service::socket::ChatSocket::server_stub()),
        Callback::new(|()| {}),
    );

    let send = {
        let socket = socket.clone();

        Rc::new(move || {
            let room_id = room_id.clone();

            let outcome = crate::msg::msg2001::web_service::socket::submit_draft(
                &room_id,
                &draft.get_untracked(),
                connected.get_untracked(),
                |event| socket.send(event),
            );
            let Some(result) = outcome else {
                return;
            };
            match result {
                Ok(()) => {
                    set_draft.set(String::new());
                    #[cfg(target_arch = "wasm32")]
                    if let Some(input) = composer.get_untracked() {
                        restore_composer(&input);
                    }
                    set_send_feedback.set("已提交傳送，可在對話或歷史確認結果。".into());
                }
                Err(_) => {
                    reconnect_failed.set(true);
                    set_send_feedback.set("發送失敗，請重新連線".into());
                }
            }
        })
    };

    let send_button = send.clone();
    let send_keyboard = send.clone();

    view! {
    <section class="conversation">
        <header class="conversation-heading">
            <div>
                <h2 title=move ||room_title.get()>{move || room_title.get()}</h2>
                <Show when=move || name_failed.get()>
                    <button class="history-reload"
                        type="button"
                        disabled=move ||name_loading.get()
                        on:click=move |_|load_name.run(())
                    >"重試房間名稱"</button>
                </Show>
                <p role="status">{move || connection.get()}</p>
            </div>
            <div class="conversation-actions">
                <crate::msg::msg2001::web_ui::implementation::ReconnectControl failed=reconnect_failed busy=reconnect_busy reconnect />
                <button class="call-action"
                    type="button"
                    aria-label="語音通話（尚未接通）"
                    title="語音通話尚未接通" disabled>
                        "語音"
                </button>
                <button class="call-action"
                    type="button"
                    aria-label="視訊通話（尚未接通）"
                    title="視訊通話尚未接通" disabled>
                        "視訊"
                </button>
                <button class="history-reload"
                    type="button"
                    aria-label="重新載入歷史"
                    disabled=move || history_loading.get()
                    on:click=move |_| reload_history.run(())>
                        "歷史"
                </button>
                <button type="button"
                    class="history-reload"
                    aria-label="跳至最新訊息"
                    on:click=move |_| {
                        #[cfg(target_arch="wasm32")]
                        if let Some(area)=message_area.get_untracked(){ area.set_scroll_top(area.scroll_height()); }
                    }
                >"最新訊息"</button>
                <details class="chat-more">
                    <summary>"更多"</summary>
                    <div class="chat-more-panel">
                        <p>"已定功能・尚未接通"</p>
                        <button type="button" disabled>"文字顏色"</button>
                    </div>
                </details>
            </div>
        </header>
        <crate::msg::msg2001::web_ui::implementation::HistoryFeedback
            status=history_status failed=history_failed loading=history_loading reload=reload_history
        />
        <div class="message-history"
            node_ref=message_area
            aria-live="polite">
            {move || {
                if messages.get().is_empty() {
                    view! {
                        <Show when=move || history_ready.get()>
                            <p class="messages-empty">"目前尚無訊息"</p>
                        </Show>
                    }.into_any()
                } else {
                    view! {
                        <ul class="messages">
                            {messages.get().into_iter().map(|message| view! {
                                <li>
                                    <strong>{author_label(&message.author)}": "</strong>
                                    {message.content}
                                </li>
                            }).collect_view()}
                        </ul>
                    }.into_any()
                }
            }}
        </div>
        <p class="composer-help" role="status">{move || send_feedback.get()}</p>
        <div class="chat-composer">
            <textarea node_ref=composer rows="1"
                aria-label="聊天訊息"
                placeholder="輸入訊息"
                prop:value=move || draft.get()
                on:input=move |event| {
                    set_draft.set(event_target_value(&event));
                    #[cfg(target_arch="wasm32")]
                    {
                        let input=event_target::<web_sys::HtmlTextAreaElement>(&event);
                        let _=web_sys::HtmlElement::style(&input).set_property("height","auto");
                        let _=web_sys::HtmlElement::style(&input).set_property("height",&format!("{}px",input.scroll_height().clamp(44,96)));
                    }
                }
                on:keydown=move |event: leptos::ev::KeyboardEvent| {
                    if crate::common::ui::keyboard::should_send_key(
                        &event.key(), event.shift_key(), event.ctrl_key(),
                        event.alt_key(), event.meta_key(), event.is_composing(),
                        event.key_code(),
                    ) {
                        event.prevent_default();
                        send_keyboard();
                    }
                }
            />
            <button
                type="button"
                disabled=move || !connected.get() || draft.get().trim().is_empty()
                on:click=move |_| send_button()>"傳送"</button>
        </div>
        <p class="composer-help">"Enter 傳送；Shift+Enter 換行"
            <span class="composer-ime">"；輸入法選字不傳送。"</span>
        </p>
    </section>
    }
}

#[component]
pub(crate) fn MemberList(room_id: String) -> impl IntoView {
    let failed = RwSignal::new(false);
    let retry = RwSignal::new(0u64);
    let rows = RwSignal::new(Vec::<String>::new());
    let loading = RwSignal::new(false);
    let status = RwSignal::new("正在讀取在線人員…".to_owned());

    #[cfg(target_arch = "wasm32")]
    {
        let alive = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
        let poll_alive = alive.clone();
        let request = Rc::new(move || {
            if !poll_alive.load(std::sync::atomic::Ordering::Relaxed) || loading.get_untracked() {
                return;
            }
            loading.set(true);
            let alive = poll_alive.clone();
            let room_id = room_id.clone();
            wasm_bindgen_futures::spawn_local(async move {
                let result =
                    crate::msg::msg2001::web_service::room_http::room_members(&room_id).await;
                if !alive.load(std::sync::atomic::Ordering::Relaxed) {
                    return;
                }
                match result {
                    Ok(next) => {
                        failed.set(false);
                        status.set(
                            if next.is_empty() {
                                "目前無在線人員"
                            } else {
                                "目前在線"
                            }
                            .into(),
                        );
                        if rows.get_untracked() != next {
                            rows.set(next);
                        }
                    }
                    Err(error) => {
                        failed.set(true);
                        rows.set(Vec::new());
                        status.set(error);
                    }
                }
                loading.set(false);
            });
        });
        let repeat = request.clone();
        Effect::new(move |_| {
            retry.get();
            request();
        });
        let timer = leptos::leptos_dom::helpers::set_interval_with_handle(
            move || repeat(),
            std::time::Duration::from_secs(5),
        )
        .ok();
        on_cleanup(move || {
            if let Some(timer) = timer {
                timer.clear();
            }
        });
        on_cleanup(move || alive.store(false, std::sync::atomic::Ordering::Relaxed));
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (loading, room_id);
    view! {
        <section class="room-members"
            aria-label="在線人員">
            <h2>"在線人員 "
                <span>
                    {move || rows.get().len()}
                </span>
            </h2>
            <p role="status">{move ||status.get()}</p>
            <Show when=move || failed.get()>
                <button type="button" disabled=move || loading.get()
                    on:click=move |_| retry.update(|value| *value=value.wrapping_add(1))
                >"重試在線人員"</button>
            </Show>
            <ul>{move ||rows.get().into_iter().map(|name|
                view! {
                <li>
                    <span class="presence-dot"
                        aria-hidden="true">
                    </span>
                    <button class="private-action"
                        type="button"
                        disabled
                        title="獨立私聊頁尚未接通">
                        <span class="member-name">
                            {name}
                        </span>
                    </button>
                </li>
            }).collect_view()}</ul>
        </section>
    }
}
