use crate::pcm::pcm2003::web_ui::implementation::ChatBubble;
use crate::pwb::pwb2001::web_ui::component::*;

use crate::common::domain::PetSnapshot;
use leptos::mount::mount_to_body;
use leptos::prelude::*;
use leptos::task::spawn_local;
use std::collections::HashMap;

use crate::common::pet::SavedPet;
use crate::pml::pml2001::api_service::implementation::StartupRestoreFailure;
use crate::scm::scm2001::web_service::navigation::ControlNavigation;
use crate::scm::scm2001::web_service::navigation::ControlPage;

#[derive(Clone)]
enum SettingsDestination {
    Page(ControlPage),
    Pet(Option<String>),
}

pub fn mount() {
    mount_to_body(|| {
        view! {
            <App />
        }
    });
}

#[component]
/// 呈現寵物控制台導覽與各功能頁面，集中維護頁面選取及表單草稿。
///
/// # 狀態與限制
/// 管理頁建立期間以忙碌狀態阻擋重複提交，並以編輯世代判斷是否可清除名稱草稿。
/// 建立完成不代表出籠；生活窗與活動狀態由各自功能入口管理。
fn App() -> impl IntoView {
    let (snapshot, set_snapshot) = signal::<Option<PetSnapshot>>(None);

    let (error, set_error) = signal::<Option<String>>(None);

    let (blinking, set_blinking) = signal(false);

    let (animation_phase, set_animation_phase) = signal(false);

    let (chat_open, set_chat_open) = signal(true);
    let (chat_input, set_chat_input) = signal(String::new());
    let (chat_loading, set_chat_loading) = signal(false);
    let (chat_response, set_chat_response) = signal::<Option<String>>(None);
    let (chat_error, set_chat_error) = signal::<Option<String>>(None);

    let (new_pet_name, set_new_pet_name) = signal(String::new());
    let new_pet_edit = RwSignal::new(0u64);
    let (new_pet_feedback, set_new_pet_feedback) = signal(String::new());
    let (saved_pets, set_saved_pets) = signal(Vec::<SavedPet>::new());
    let (pets_busy, set_pets_busy) = signal(false);
    let deleting = RwSignal::new(None::<SavedPet>);
    let delete_cancel = NodeRef::<leptos::html::Button>::new();
    let delete_origin = StoredValue::new(None::<NodeRef<leptos::html::Button>>);
    Effect::new(move |_| {
        if let Some(button) = delete_cancel.get() {
            let _ = button.focus();
        }
    });
    let cancel_delete = Callback::new(move |()| {
        if !pets_busy.get_untracked() {
            deleting.set(None);
            if let Some(button) = delete_origin
                .get_value()
                .and_then(|node| node.get_untracked())
            {
                let _ = button.focus();
            }
        }
    });
    let table_query = RwSignal::new(String::new());
    let table_search = NodeRef::<leptos::html::Input>::new();
    let table_size = RwSignal::new(10usize);
    let table_page = RwSignal::new(1usize);
    let table_sort = RwSignal::new(crate::pcm::pcm2001::web_ui::datatable::Sort::default());

    let table_view = Memo::new(move |_| {
        crate::pcm::pcm2001::web_ui::datatable::project(
            &saved_pets.get(),
            &table_query.get(),
            table_sort.get(),
            table_page.get(),
            table_size.get(),
        )
    });

    let sort_pets = move |field| {
        table_sort.update(|sort| sort.toggle(field));
        table_page.set(1);
    };

    let (active_pet, set_active_pet) = signal::<Option<SavedPet>>(None);

    let (file_directory, set_file_directory) = signal(None::<Vec<String>>);
    let (management_pet_id, set_management_pet_id) = signal(None::<String>);

    let startup_failures = RwSignal::new(HashMap::<String, StartupRestoreFailure>::new());
    let profile_events = RwSignal::new(0_u64);

    spawn_local(async move {
        if let Err(message) = crate::common::web::bridge::listen_pet_profile(move |pet| {
            profile_events.update(|n| *n += 1);

            let generation = profile_events.get_untracked();
            let id = pet.id.clone();

            set_snapshot.set(None);
            set_active_pet.set(Some(pet));
            set_error.set(None);

            spawn_local(async move {
                let result = crate::common::web::bridge::get_pet_state(Some(id.clone())).await;

                if profile_events.get_untracked() != generation
                    || !active_pet
                        .with_untracked(|pet| pet.as_ref().is_some_and(|pet| pet.id == id))
                {
                    return;
                }
                match result {
                    Ok(incoming) => apply_snapshot(incoming, snapshot, set_snapshot),
                    Err(message) => set_error.set(Some(message)),
                }
            });
        })
        .await
        {
            set_error.set(Some(message));
        }
        let generation = profile_events.get_untracked();
        match crate::pcm::pcm2001::web_service::bridge::active_pet().await {
            Ok(pet) if profile_events.get_untracked() == generation => set_active_pet.set(pet),
            Ok(_) => (), // 載入期間已收到較新的選取事件，不覆寫。
            Err(message) => set_error.set(Some(message)),
        }
    });

    if !crate::common::web::bridge::is_pet_window() {
        // 先訂閱再讀取快照，以免事件早於管理頁初始化而遺失。
        spawn_local(async move {
            if let Err(message) =
                crate::pml::pml2001::web_service::bridge::listen_startup_restore_failures(
                    move |failure| {
                        startup_failures.update(|rows| {
                            rows.insert(failure.id.clone(), failure);
                        });
                    },
                )
                .await
            {
                set_new_pet_feedback.set(format!("無法監聽啟動恢復失敗：{message}"));
            }
            match crate::pml::pml2001::web_service::bridge::startup_restore_failures().await {
                Ok(rows) => startup_failures.update(|current| {
                    for failure in rows {
                        current.entry(failure.id.clone()).or_insert(failure);
                    }
                }),
                Err(message) => {
                    set_new_pet_feedback.set(format!("無法讀取啟動恢復失敗：{message}"))
                }
            }
        });
        set_pets_busy.set(true);
        spawn_local(async move {
            match crate::pcm::pcm2001::web_service::bridge::list_pets().await {
                Ok(rows) => {
                    set_saved_pets.set(rows);
                    set_new_pet_feedback.set("已載入儲存清單".into());
                }
                Err(error) => set_new_pet_feedback.set(error),
            }
            set_pets_busy.set(false);
        });
    }

    {
        let snapshot_reader = snapshot;
        let snapshot_writer = set_snapshot;
        let error_writer = set_error;

        spawn_local(async move {
            let result = crate::common::web::bridge::listen_pet_state(move |incoming| {
                apply_snapshot(incoming, snapshot_reader, snapshot_writer);
            })
            .await;

            if let Err(message) = result {
                error_writer.set(Some(message));
            }
        });

        let generation = profile_events.get_untracked();
        spawn_local(async move {
            let result = crate::common::web::bridge::get_pet_state(None).await;
            if profile_events.get_untracked() != generation {
                return;
            }
            match result {
                Ok(incoming) => {
                    apply_snapshot(incoming, snapshot_reader, snapshot_writer);
                }

                Err(message) => {
                    error_writer.set(Some(message));
                }
            }
        });
    }

    if crate::common::web::bridge::is_pet_window() {
        return view! {
            <main class="pet-life">
                <DragHandle />
                <BlinkController
                    snapshot
                    set_blinking
                />
                <AnimationClock set_animation_phase />

                <p title=move || active_pet.get().map(|p|p.id).unwrap_or_default()>
                    {move || active_pet.get().map(|p|p.name).unwrap_or_else(|| "請在控制台選擇生活窗寵物".into())}
                </p>
                <Show when=move || active_pet.get().is_some() fallback=|| ()>
                    <PetStatus snapshot blinking animation_phase
                        idle_image=crate::pcm::pcm2002::web_service::idle_image::watch() />
                    <crate::pml::pml2001::web_ui::implementation::NaturalActivity id=active_pet.get_untracked().map(|p|p.id).unwrap_or_default()/>
                </Show>
                <button type="button"
                    on:click=move |_| spawn_local(async move {
                        if let Err(e)=crate::pml::pml2001::web_service::bridge::cage_saved_pet().await {
                            set_error.set(Some(e));
                        }
                    })
                >"回籠子"</button>
                <p role="alert">{move || error.get().unwrap_or_default()}</p>
                <button
                    type="button"
                    on:click=move |_| spawn_local(async move{
                        if crate::common::web::bridge::open_controls().await.is_err(){
                            set_error.set(Some("無法開啟控制台".into()));
                        }
                    })
                >"控制台"</button>
            </main>
        }
        .into_any();
    }

    let page =
        RwSignal::new(crate::scm::scm2001::web_service::navigation::ControlPage::Interaction);
    let settings_dirty = RwSignal::new(false);
    let settings_busy = RwSignal::new(false);
    let settings_save = RwSignal::new(0u64);
    let settings_discard = RwSignal::new(0u64);
    let pending = RwSignal::new(None::<SettingsDestination>);

    let apply_navigation = Callback::new(move |target: SettingsDestination| match target {
        SettingsDestination::Page(next) => {
            page.set(next);
            next.focus_tab();
        }
        SettingsDestination::Pet(id) => set_management_pet_id.set(id),
    });

    let request_navigation = Callback::new(move |target: SettingsDestination| {
        if settings_busy.get_untracked() || pending.get_untracked().is_some() {
            return;
        }

        let same = match &target {
            SettingsDestination::Page(next) => *next == page.get_untracked(),
            SettingsDestination::Pet(id) => *id == management_pet_id.get_untracked(),
        };

        if same {
            return;
        }

        if settings_dirty.get_untracked() {
            pending.set(Some(target));
        } else {
            apply_navigation.run(target);
        }
    });

    let new_pet_input = NodeRef::<leptos::html::Input>::new();
    let (startup_view, set_startup_view) = signal(false);

    view! {
        <main class="control-shell">
            <style>{include_str!("../../assets/ui/css/control.css")}</style>
           <header class="control-heading">
                <span class="control-mark"
                    aria-hidden="true">"P"</span>
                <h1>"Pet｜桌面陪伴"</h1>
            </header>
            <ControlNavigation page
                on_navigate=Callback::new(move |next|request_navigation.run(SettingsDestination::Page(next))) />
            <div class="control-context"
                hidden=move || !matches!(page.get(), ControlPage::Interaction | ControlPage::Settings | ControlPage::Memory)>
                <label class="control-pet-picker">
                    <span>"目前寵物"</span>
                    <select disabled=move || pets_busy.get() || settings_busy.get() || pending.get().is_some() || saved_pets.with(Vec::is_empty)
                        prop:value=move || management_pet_id.get().unwrap_or_default()
                        on:change=move |event| {
                            let id = event_target_value(&event);
                            let target=if id.is_empty(){None}else{Some(id)};
                            // 受控選單先還原已提交的對象，確認成功後才更新。
                            event_target::<web_sys::HtmlSelectElement>(&event).set_value(&management_pet_id.get_untracked().unwrap_or_default());
                            if target.as_ref().is_none_or(|id| saved_pets.get_untracked().iter().any(|pet| &pet.id==id)) {
                                request_navigation.run(SettingsDestination::Pet(target));
                            }
                        }>
                        <option value="">"選擇寵物"</option>
                        <For each=move || saved_pets.get()
                            key=|pet| (pet.id.clone(), pet.name.clone())
                            children=move |pet| {
                                let id = pet.id.clone();
                                view! {
                                    <option value=pet.id
                                        prop:selected=move || management_pet_id.with(|selected| selected.as_ref() == Some(&id))
                                    >{pet.name}</option>
                                }
                            } />
                    </select>
                </label>
                <p class="control-context-note">"選擇對象只會切換管理畫面。"</p>
                <Show when=move || pending.get().is_some()>
                    <section class="settings-navigation-confirmation"
                        role="alertdialog"
                        aria-modal="false"
                        aria-labelledby="settings-navigation-title">
                        <h2 id="settings-navigation-title">"設定尚未儲存"</h2>
                        <p>"切換前請儲存設定、捨棄草稿，或留在目前畫面。儲存失敗會保留草稿與原對象。"</p>
                        <button type="button"
                            disabled=move || settings_busy.get()
                            on:click=move |_| pending.set(None)
                        >"留在此頁"</button>
                        <button type="button"
                            disabled=move || settings_busy.get()
                            on:click=move |_| {
                                settings_discard.update(|n|*n+=1);
                                settings_dirty.set(false);
                                if let Some(target)=pending.get_untracked(){
                                    pending.set(None);
                                    apply_navigation.run(target);
                                }
                            }
                        >"捨棄並切換"</button>
                        <button type="button"
                            disabled=move || settings_busy.get()
                            on:click=move |_| settings_save.update(|n|*n+=1)
                        >"儲存後切換"</button>
                    </section>
                </Show>
            </div>

            <section id="pet-interaction"
                role="tabpanel"
                aria-labelledby="pet-interaction-tab"
                tabindex="0"
                hidden=move || page.get() != ControlPage::Interaction>
                <div class="control-section-heading">
                    <div>
                        <h2 id="pet-interaction-title">"陪伴與互動"</h2>
                        <p>"切換活動只會影響所選寵物。"</p>
                    </div>
                </div>

                <For each=move || {crate::pml::pml2001::web_service::target::activity_target(&saved_pets.get(),management_pet_id.get().as_deref()).into_iter().collect::<Vec<_>>()}
                    key=String::clone
                    children=move |id| view! {{
                        view! { <crate::pml::pml2001::web_ui::implementation::ActivityWorkspace id busy=pets_busy set_busy=set_pets_busy
                            on_open_settings=Callback::new(move |()| {
                                page.set(ControlPage::Settings);
                                ControlPage::Settings.focus_tab();
                            }) /> }
                    }} />
                <Show when=move || management_pet_id.with(Option::is_none)>
                    <Show when=move || saved_pets.with(Vec::is_empty)
                        fallback=|| view! { <p class="control-empty">"請先選擇一隻寵物，查看目前活動。"</p> }>
                        <div class="control-empty">
                            <p>"建立第一隻寵物後，即可選取並出籠。"</p>
                            <button id="pet-empty-create" type="button" disabled=pets_busy
                                on:click=move |_| {
                                    request_navigation.run(SettingsDestination::Page(ControlPage::Management));
                                    leptos::leptos_dom::helpers::request_animation_frame(move || {
                                        if page.get_untracked() == ControlPage::Management {
                                            if let Some(input) = new_pet_input.get_untracked() {
                                                let _ = input.focus();
                                            }
                                        }
                                    });
                                }>"前往新增寵物"</button>
                        </div>
                    </Show>
                </Show>

                <Show when=move || !startup_failures.get().is_empty() fallback=|| ()>
                    <section role="alert" aria-label="啟動恢復失敗">
                        <h3>"部分寵物啟動時未能恢復"</h3>
                        <ul>
                            <For each=move || {
                                let mut rows = startup_failures.get().into_values().collect::<Vec<_>>();
                                rows.sort_by(|a, b| a.id.cmp(&b.id));
                                rows
                            }
                            key=|failure| failure.id.clone()
                            children=move |failure| view! {
                                <li>{format!("{}（{}）：{}", failure.name, failure.id, failure.reason)}</li>
                            }/>
                        </ul>
                    </section>
                </Show>

                <section class="control-chat" aria-label="聊天">
                    <h3>"聊天"</h3>
                    <ErrorMessage error />
                    <p>{move || saved_pets.with(|rows|rows.iter().find(|pet|Some(&pet.id)==management_pet_id.get().as_ref()).map(|p|format!("聊天對象：{}",p.name)).unwrap_or_else(||"請先選擇寵物".into()))}</p>
                    <Show when=move ||!chat_open.get()>
                        <button
                            class="chat-trigger"
                            type="button"
                            on:click=move |_| {set_chat_open.set(true);}
                        >"開啟聊天"</button>
                    </Show>

                    <ChatBubble
                        selected=management_pet_id
                        chat_open
                        set_chat_open
                        chat_input
                        set_chat_input
                        chat_loading
                        set_chat_loading
                        chat_response
                        set_chat_response
                        chat_error
                        set_chat_error
                    />
                </section>
            </section>

            <section id="pet-settings"
                role="tabpanel"
                aria-labelledby="pet-settings-tab"
                tabindex="0"
                hidden=move || page.get() != ControlPage::Settings>

                <h2 id="pet-settings-title">
                    {move || saved_pets.with(|rows| {
                        let id = management_pet_id.get();
                        rows.iter().find(|pet| Some(&pet.id) == id.as_ref()).map(|pet| format!("{}的設定", pet.name)).unwrap_or_else(|| "寵物設定".into())
                    })}
                </h2>

                <p class="control-context-note">"編輯這隻寵物的資料，儲存前不會寫入。"</p>

                <div class="settings-jump"
                    role="group"
                    aria-label="設定分類">
                    <button type="button"
                        aria-pressed=move || (!startup_view.get()).to_string()
                        aria-controls="pet-settings-profile"
                        on:click=move |_| set_startup_view.set(false)
                    >"資料與外觀"</button>
                    <button type="button"
                        aria-pressed=move || startup_view.get().to_string()
                        aria-controls="pet-startup"
                        on:click=move |_| set_startup_view.set(true)
                    >"啟動預設"</button>
                </div>

                <div id="pet-settings-profile"
                    hidden=move || startup_view.get()>
                    <crate::pcm::pcm2002::web_service::editor::PetSettingsEditor
                        selected_id=management_pet_id
                        dirty=settings_dirty
                        busy=settings_busy
                        save_request=settings_save
                        discard_request=settings_discard
                        navigation_pending=Signal::derive(move || pending.get().is_some())
                        on_saved=Callback::new(move |(id,p):(String,crate::pcm::common::profile::PetProfile)|{
                            set_saved_pets.update(|rows|{
                                if let Some(row)=rows.iter_mut().find(|r|r.id==id){
                                    row.name=p.name.clone();row.species=p.species.clone();
                                }
                            });
                            if active_pet.get_untracked().as_ref().is_some_and(|pet|pet.id==id){
                                set_active_pet.set(Some(SavedPet{id,name:p.name,species:p.species}));
                            }
                            settings_dirty.set(false);
                            if let Some(target)=pending.get_untracked(){
                                pending.set(None);apply_navigation.run(target);
                            }
                        })
                    />
                </div>
                <section id="pet-startup"
                    hidden=move || !startup_view.get()>
                    <h3>"啟動預設"</h3>
                    <p class="control-context-note">"啟動預設與目前出籠狀態分開。"</p>
                    <crate::pml::pml2001::web_ui::implementation::StartupPreferences selected=management_pet_id />
                </section>
            </section>

            <section id="pet-memory"
                role="tabpanel"
                aria-labelledby="pet-memory-tab"
                tabindex="0"
                hidden=move || page.get() != ControlPage::Memory>
                <h2 id="pet-memory-title">"記憶"</h2>
                <p>"記憶查詢與管理尚未接通。"</p>
            </section>

            <section id="pet-files"
                role="tabpanel"
                aria-labelledby="pet-files-tab"
                tabindex="0"
                hidden=move || page.get() != ControlPage::Files>
                <h2 id="pet-files-title">"檔案管理"</h2>
                <p class="control-context-note">"瀏覽本機已授權的目錄。"</p>
                <crate::fil::fil2001::web_service::browser::FileBrowser
                    active=Signal::derive(move || page.get() == ControlPage::Files)
                    on_directory=Callback::new(move |directory| set_file_directory.set(directory)) />
                <fieldset class="file-operation-layout"
                    disabled
                    aria-describedby="file-operations-status">
                    <legend>"檔案操作"</legend>
                    <p id="file-operations-status">"按鈕位置已就緒，待接線。"</p>
                    <button type="button">"開啟"</button>
                    <button type="button">"複製"</button>
                    <button type="button">"移動"</button>
                    <button type="button">"移至垃圾桶"</button>
                </fieldset>
                <crate::scm::scm2001::web_ui::ScanPreview
                    active=Signal::derive(move || page.get() == ControlPage::Files) />
                <crate::fil::fil2001::web_ui::comparison::FileComparison directory=file_directory />
            </section>

            <section id="pet-management"
                role="tabpanel"
                aria-labelledby="pet-management-tab"
                tabindex="0"
                hidden=move || page.get() != ControlPage::Management>
                <h2 id="pet-management-title">"管理"</h2>
                <h3>"新增寵物"</h3>
                <form aria-label="新增寵物" on:submit=move |event| {
                    event.prevent_default();
                    if pets_busy.get_untracked() || new_pet_name.get_untracked().trim().is_empty() { return; }
                        set_pets_busy.set(true);
                        let proposed = new_pet_name.get_untracked();
                        let edit = new_pet_edit.get_untracked();
                        spawn_local(async move {
                                match crate::pcm::pcm2001::api_service::implementation::create_caged(&crate::pcm::pcm2001::web_service::bridge::CreationBridge, proposed).await {
                                Ok(result) => {
                                    let created = result.pet;
                                    let (rows, refreshed) = match result.listing {
                                        Ok(rows) => (rows, true),
                                        Err(_) => {
                                            let mut rows = saved_pets.get_untracked();
                                            // 讀回失敗仍保留已提交身分，不重送建立。
                                            if !rows.iter().any(|row| row.id == created.id) {
                                                rows.push(created.clone());
                                            }
                                            (rows, false)
                                        }
                                    };
                                    crate::pcm::pcm2001::web_service::selection::reconcile_management_pet(
                                        &rows, management_pet_id, set_management_pet_id,
                                    );
                                    let present = rows.iter().any(|row| row.id == created.id);
                                    set_saved_pets.set(rows);
                                    if present {
                                        let _ = crate::pcm::pcm2001::web_service::selection::choose_management_pet(
                                            &created.id, &saved_pets.get_untracked(), set_management_pet_id,
                                        );
                                    }
                                    if new_pet_edit.get_untracked() == edit {
                                        set_new_pet_name.set(String::new());
                                    }
                                    set_new_pet_feedback.set(format!(
                                        "已建立：{}（{}）；目前維持回籠。{}",
                                        created.name, created.id,
                                        if !refreshed { "清單讀回失敗，請重新載入，勿重送建立。" } else if !present { "清單已無此寵物，請重新選擇。" } else { "可從互動區出籠。" }
                                    ));
                                }
                                Err(error) => set_new_pet_feedback.set(format!("建立寵物失敗：{error}")),
                            }
                            set_pets_busy.set(false);
                        });
                }>
                <label>"寵物名稱"
                    <input id="new-pet-name" node_ref=new_pet_input prop:value=move || new_pet_name.get()
                        on:keydown=move |event: leptos::ev::KeyboardEvent| {
                            if crate::common::web::keyboard::reserved_enter(&event.key(),event.is_composing(),event.key_code(),event.shift_key(),event.ctrl_key(),event.alt_key(),event.meta_key()) { event.prevent_default(); }
                        }
                        on:input=move |ev| {
                            new_pet_edit.update(|n| *n = n.wrapping_add(1));
                            set_new_pet_name.set(event_target_value(&ev));
                        } />
                </label>
                <button class="create-pet" type="submit" disabled=move || pets_busy.get()>"建立寵物"</button>
                </form>
                <p role="status">{move || new_pet_feedback.get()}</p>
                <Show when=move || pets_busy.get() fallback=|| ()><p>"處理中…"</p></Show>
                <div class="management-datatable" aria-busy=move ||pets_busy.get().to_string()>
                    <div class="management-table-toolbar">
                        <div class="management-query-row">
                            <label for="management-table-search">"搜尋寵物"
                                <input id="management-table-search"
                                    node_ref=table_search
                                    type="search"
                                    placeholder="名稱、種類或識別碼"
                                    prop:value=move ||table_query.get()
                                    on:input=move |event|{
                                        table_query.set(event_target_value(&event));
                                        table_page.set(1);
                                    }/>
                            </label>
                            <button type="button" disabled=move || pets_busy.get()
                                on:click=move |_| {
                                    if pets_busy.get_untracked() { return; }
                                    set_pets_busy.set(true);
                                    set_new_pet_feedback.set("正在重新載入清單…".into());
                                    spawn_local(async move {
                                         match crate::pcm::pcm2001::web_service::bridge::list_pets().await {
                                            Ok(rows) => {
                                                // 只在已提交的新清單中確認管理對象是否仍存在。
                                                let removed = crate::pcm::pcm2001::web_service::selection::reconcile_management_pet(&rows, management_pet_id, set_management_pet_id);
                                                set_saved_pets.set(rows);
                                                set_new_pet_feedback.set(if removed {
                                                    "原管理對象已不在清單，請重新選擇".into()
                                                } else {
                                                    "已重新載入清單".into()
                                                });
                                            }
                                            Err(error) => set_new_pet_feedback.set(format!("讀取清單失敗：{error}")),
                                        }
                                        set_pets_busy.set(false);
                                    });
                                }
                            >"重新載入清單"</button>
                        </div>
                        <Show when=move ||!table_query.get().is_empty()>
                            <button type="button"
                                on:click=move |_|{
                                    crate::pcm::pcm2001::web_ui::implementation::clear_search(table_query, table_page, table_search);
                                }
                            >"清除搜尋"</button>
                        </Show>
                        <label for="management-table-size">"每頁筆數"
                            <select id="management-table-size"
                                prop:value=move ||table_size.get().to_string()
                                on:change=move |event|{
                                    let n=event_target_value(&event).parse::<usize>().unwrap_or(10);
                                    table_size.set(if [10,25,50].contains(&n){n}else{10});
                                    table_page.set(1);
                                }
                            >
                                <option value="10">"10"</option>
                                <option value="25">"25"</option>
                                <option value="50">"50"</option>
                            </select>
                        </label>
                    </div>
                    <p class="management-table-info" role="status">
                        {move ||{
                            let v=table_view.get();
                            format!("顯示 {}–{} 筆，共 {} 筆符合；全部 {} 隻",v.start,v.end,v.filtered,saved_pets.with(Vec::len))
                        }}
                    </p>
                    <p class="control-context-note">"刪除前請先回籠；確認後會刪除該寵物的設定、活動與生活紀錄，無法復原。"</p>
                    <Show when=move ||deleting.with(Option::is_some)>
                        <div role="dialog" 
                            aria-modal="false" 
                            aria-labelledby="delete-pet-title" class="settings-navigation-confirmation"
                            on:keydown=move |event| {
                                crate::pcm::pcm2001::web_ui::implementation::cancel_on_escape(event, pets_busy.get_untracked(), cancel_delete);
                            }>
                            <h3 id="delete-pet-title">"確認刪除寵物"</h3>
                            <p>{move ||deleting.with(|pet|pet.as_ref().map(|p|format!("{}（{}）",p.name,p.id)).unwrap_or_default())}</p>
                            <p>"相關設定、活動與生活紀錄也會刪除，無法復原。"</p>
                            <button type="button" 
                                disabled=move ||pets_busy.get()
                                node_ref=delete_cancel
                                on:click=move |_|cancel_delete.run(())
                            >"取消刪除"</button>
                            <button type="button"
                                disabled=move ||pets_busy.get()
                                on:click=move |_|{
                                    if pets_busy.get_untracked(){return;}
                                    let Some(pet)=deleting.get_untracked() else{return;};
                                    set_pets_busy.set(true);
                                    spawn_local(async move {
                                         match crate::pcm::pcm2001::web_service::bridge::delete_pet(&pet.id,&pet.name).await {
                                            Ok(())=>{
                                                set_saved_pets.update(|rows|rows.retain(|row|row.id!=pet.id));
                                                let rows=saved_pets.get_untracked();
                                                crate::pcm::pcm2001::web_service::selection::reconcile_management_pet(&rows,management_pet_id,set_management_pet_id);
                                                deleting.set(None);
                                                set_new_pet_feedback.set(format!("已刪除寵物：{}",pet.name));
                                            }
                                            Err(error)=>set_new_pet_feedback.set(format!("刪除失敗：{error}")),
                                        }
                                        set_pets_busy.set(false);
                                    });
                                }
                            >"確認刪除"</button>
                        </div>
                    </Show>
                    <div class="management-table-scroll"
                        role="region"
                        aria-label="寵物管理資料表"
                        tabindex="0">
                        <table class="management-data-table">
                            <caption>"已儲存寵物管理清單"</caption>
                            <thead>
                                <tr>
                                    <th scope="col"
                                        aria-sort=move ||table_sort.get().aria(crate::pcm::pcm2001::web_ui::datatable::Column::Name)>
                                        <button type="button"
                                            on:click=move |_|sort_pets(crate::pcm::pcm2001::web_ui::datatable::Column::Name)
                                        >"名稱"</button>
                                    </th>
                                    <th scope="col"
                                        aria-sort=move ||table_sort.get().aria(crate::pcm::pcm2001::web_ui::datatable::Column::Species)>
                                        <button type="button"
                                            on:click=move |_|sort_pets(crate::pcm::pcm2001::web_ui::datatable::Column::Species)
                                        >"種類"</button>
                                    </th>
                                    <th scope="col"
                                        aria-sort=move ||table_sort.get().aria(crate::pcm::pcm2001::web_ui::datatable::Column::Id)>
                                        <button type="button"
                                            on:click=move |_|sort_pets(crate::pcm::pcm2001::web_ui::datatable::Column::Id)
                                        >"識別碼"</button>
                                    </th>
                                    <th scope="col">"操作"</th>
                                </tr>
                            </thead>
                            <tbody>
                                <For each=move || table_view.get().rows
                                    key=|pet| pet.id.clone()
                                    children=move |pet| {

                                        let id=pet.id.clone();
                                        let name_id=pet.id.clone();
                                        let species_id=pet.id.clone();
                                        let row_id=pet.id.clone();
                                        let delete_button=NodeRef::<leptos::html::Button>::new();

                                        view! {
                                            <tr data-pet-id=row_id.clone() class:management-selected=move ||management_pet_id.get().as_deref()==Some(row_id.as_str())>
                                                <td class="management-pet-name">
                                                    {move ||saved_pets.with(|rows|rows.iter().find(|row|row.id==name_id).map(|row|row.name.clone()).unwrap_or_default())}
                                                </td>
                                                <td>
                                                    {move ||saved_pets.with(|rows|rows.iter().find(|row|row.id==species_id).map(|row|row.species.clone()).unwrap_or_default())}
                                                </td>
                                                <td>
                                                    <code>{pet.id.clone()}</code>
                                                </td>
                                                <td>
                                                    <button type="button" node_ref=delete_button
                                                        disabled=move ||pets_busy.get()
                                                        on:click=move |_|{
                                                            if let Some(pet)=saved_pets.with(|rows|rows.iter().find(|pet|pet.id==id).cloned()) {
                                                                set_new_pet_feedback.set(String::new());
                                                                delete_origin.set_value(Some(delete_button));
                                                                deleting.set(Some(pet));
                                                            }
                                                        }
                                                    >"刪除"</button>
                                                </td>
                                            </tr>
                                        }
                                    } />
                                    <Show when=move ||table_view.with(|v|v.rows.is_empty())>
                                        <tr>
                                            <td colspan="4">
                                                {move ||if table_query.get().trim().is_empty(){"目前沒有可顯示的寵物；可重新載入清單。"}else{"沒有符合的寵物，請調整或清除搜尋。"}}
                                            </td>
                                        </tr>
                                    </Show>
                            </tbody>
                        </table>
                    </div>
                    <nav class="management-table-pagination" aria-label="寵物表格分頁">
                        <button type="button"
                            disabled=move ||table_view.with(|v|v.page<=1)
                            on:click=move |_|table_page.set(table_view.get_untracked().page.saturating_sub(1).max(1))
                        >"上一頁"</button>
                        <span>{move ||{let v=table_view.get();format!("第 {} / {} 頁",v.page,v.pages)}}</span>
                        <button type="button"
                            disabled=move ||table_view.with(|v|v.page>=v.pages)
                            on:click=move |_|{let v=table_view.get_untracked();table_page.set((v.page+1).min(v.pages));}
                        >"下一頁"</button>
                    </nav>
                </div>
            </section>

            <section id="pet-updates"
                role="tabpanel"
                aria-labelledby="pet-updates-tab"
                tabindex="0"
                hidden=move || page.get() != ControlPage::Updates>
                <h2 id="pet-updates-title">"更新"</h2>
                <p>"版本檢查與簽章更新尚未接通。"</p>
            </section>

            <footer class="control-footer">
                <span>"關閉控制台，陪伴繼續"</span>
                <button type="button"
                    on:click=move |_| spawn_local(async move {
                        let _ = crate::common::web::bridge::quit_pet().await;
                    })
                >"結束寵物程式"</button>
            </footer>
        </main>
    }.into_any()
}

#[component]
fn ErrorMessage(error: ReadSignal<Option<String>>) -> impl IntoView {
    view! {
        <Show
            when=move || error.get().is_some()
            fallback=|| ()
        >
            <p class="error">
                {move || {
                    error
                        .get()
                        .unwrap_or_default()
                }}
            </p>
        </Show>
    }
}

#[cfg(test)]
mod activity_target_tests {
    use crate::config::web_shell::*;

    #[test]
    fn only_selected_existing_pet_can_use_interaction_controls() {
        let rows = vec![
            SavedPet {
                id: "a".into(),
                name: "第一隻".into(),
                species: "cat".into(),
            },
            SavedPet {
                id: "b".into(),
                name: "第二隻".into(),
                species: "dog".into(),
            },
        ];
        assert_eq!(
            crate::pml::pml2001::web_service::target::activity_target(&rows, Some("b")),
            Some("b".into())
        );
        assert_eq!(
            crate::pml::pml2001::web_service::target::activity_target(&rows, Some("missing")),
            None
        );
        assert_eq!(
            crate::pml::pml2001::web_service::target::activity_target(&rows, None),
            None
        );
        assert_eq!(rows.len(), 2); // 選擇管理對象不能修改寵物資料。
    }
}

//40887
