use super::bridge;
use crate::fil::fil2001::web_service::bridge::DirectoryEntry;
use leptos::prelude::*;
use leptos::task::spawn_local;
use std::collections::BTreeMap;
use std::collections::BTreeSet;

type Path = Vec<String>;

#[derive(Clone)]
struct DirectoryView {
    history: Vec<Path>,
    index: usize,
    entries: Vec<DirectoryEntry>,
    tree: BTreeMap<Path, BTreeSet<String>>,
    skipped: usize,
    loaded: bool,
}

impl Default for DirectoryView {
    fn default() -> Self {
        Self {
            history: vec![Vec::new()],
            index: 0,
            entries: Vec::new(),
            tree: BTreeMap::new(),
            skipped: 0,
            loaded: false,
        }
    }
}

impl DirectoryView {
    fn path(&self) -> &Path {
        &self.history[self.index]
    }
}

#[derive(Clone, Copy)]
enum Navigation {
    Open,
    History(usize),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SortField {
    Name,
    Kind,
    Size,
    Modified,
}

impl SortField {
    fn title(self) -> &'static str {
        match self {
            Self::Name => "名稱",
            Self::Kind => "類型",
            Self::Size => "大小",
            Self::Modified => "修改時間",
        }
    }
}

fn extend(path: &[String], name: &str) -> Path {
    let mut next = path.to_vec();
    next.push(name.to_owned());
    next
}

#[component]
pub(crate) fn FileBrowser(
    active: Signal<bool>,
    on_directory: Callback<Option<Vec<String>>>,
) -> impl IntoView {
    let state = RwSignal::new(DirectoryView::default());
    let loading = RwSignal::new(false);
    let attempted = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let icons = RwSignal::new(false);
    let sort = RwSignal::new((SortField::Name, false));
    let name_filter = RwSignal::new(String::new());
    let selected = RwSignal::new(BTreeSet::<String>::new());
    let folder_form = RwSignal::new(false);
    let folder_name = RwSignal::new(String::new());
    let creating = RwSignal::new(false);
    let rename_from = RwSignal::new(None::<(Path, String)>);
    let rename_to = RwSignal::new(String::new());
    let copy_from = RwSignal::new(None::<(Path, String)>);
    let copy_to = RwSignal::new(String::new());
    let copy_destination = RwSignal::new(String::new());
    let move_from = RwSignal::new(None::<(Path, String)>);
    let move_destination = RwSignal::new(String::new());
    let trash_from = RwSignal::new(None::<(Path, String)>);
    let restore_receipt = RwSignal::new(String::new());
    let restore_plan = RwSignal::new(None::<crate::fil::fil2001::api_dto::RestorePlan>);

    let created = RwSignal::new(None::<String>);
    let text_preview = RwSignal::new(None::<(String, String)>);
    let failed_target = RwSignal::new(None::<(Path, Navigation)>);

    let navigate = Callback::new(move |(path, via): (Path, Navigation)| {
        if loading.get_untracked() || creating.get_untracked() {
            return;
        }

        rename_from.set(None);
        copy_from.set(None);
        move_from.set(None);
        trash_from.set(None);
        folder_form.set(false);
        loading.set(true);
        attempted.set(true);
        error.set(None);
        failed_target.set(None);
        text_preview.set(None);

        spawn_local(async move {
            match crate::fil::fil2001::web_service::bridge::browse_authorized_directory(&path).await
            {
                Ok(listing) => {
                    if state.with_untracked(|view| view.path() != &path) {
                        name_filter.set(String::new());
                    }
                    on_directory.run(Some(path.clone()));
                    state.update(|view| {
                        match via {
                            Navigation::History(index) => view.index = index,
                            Navigation::Open if view.path() != &path => {
                                view.history.truncate(view.index + 1);
                                view.history.push(path.clone());
                                view.index += 1;
                            }
                            Navigation::Open => {}
                        }
                        view.tree.insert(
                            path,
                            listing
                                .entries
                                .iter()
                                .filter(|entry| entry.is_directory)
                                .map(|entry| entry.name.clone())
                                .collect(),
                        );
                        view.entries = listing.entries;
                        view.skipped = listing.skipped;
                        view.loaded = true;
                    });
                }
                Err(message) => {
                    failed_target.set(Some((path.clone(), via)));
                    on_directory.run(None);
                    state.update(|view| {
                        view.tree.clear();
                        view.entries.clear();
                        view.skipped = 0;
                        view.loaded = false;
                    });
                    error.set(Some(message));
                }
            }
            selected.update(BTreeSet::clear);
            loading.set(false);
        });
    });

    Effect::new(move |_| {
        if active.get() && !attempted.get_untracked() {
            navigate.run((Vec::new(), Navigation::Open));
        }
    });

    let sorted = Memo::new(move |_| {
        let (field, reverse) = sort.get();
        let mut rows = state.with(|view| view.entries.clone());
        let needle = name_filter.get().trim().to_lowercase();
        rows.retain(|entry| entry.name.to_lowercase().contains(&needle));
        rows.sort_by(|left, right| {
            let value = match field {
                SortField::Name => left.name.cmp(&right.name),
                SortField::Kind => right.is_directory.cmp(&left.is_directory),
                SortField::Size => left.size_bytes.cmp(&right.size_bytes),
                SortField::Modified => left.modified_at.cmp(&right.modified_at),
            };
            let value = if reverse { value.reverse() } else { value };
            value.then_with(|| left.name.cmp(&right.name))
        });
        rows
    });

    let go_history = move |back| {
        let next = state.with_untracked(|view| {
            let index = if back {
                view.index.checked_sub(1)?
            } else {
                view.index + 1
            };
            view.history
                .get(index)
                .cloned()
                .map(|path| (path, Navigation::History(index)))
        });
        if let Some(next) = next {
            navigate.run(next);
        }
    };
    let open_folder = move |name: &str| {
        let path = state.with_untracked(|view| extend(view.path(), name));
        navigate.run((path, Navigation::Open));
    };

    view! {
        <div class="file-browser"
            aria-busy=move || loading.get().to_string()>
            <button type="button"
                disabled=move || loading.get() || creating.get() || !state.with(|view| view.loaded)
                on:click=move |_| {
                    rename_from.set(None); folder_form.set(true);
                    folder_name.set(String::new()); error.set(None);
                }
            >"新增資料夾"</button>
            <button type="button"
                disabled=move || loading.get() || creating.get() || selected.with(BTreeSet::len)!=1 || !state.with(|view| view.loaded)
                on:click=move |_| {
                    let name=selected.with_untracked(|names| names.iter().next().cloned());
                    if let Some(name)=name {
                        folder_form.set(false);error.set(None);
                        rename_to.set(name.clone());
                        rename_from.set(Some((state.with_untracked(|view|view.path().clone()),name)));
                    }
                }
            >"重新命名"</button>
            <button type="button"
                disabled=move || loading.get() || creating.get() || selected.with(BTreeSet::len)!=1
                    || !state.with(|view| view.loaded)
                on:click=move |_| {
                    let name = selected.with_untracked(|names| names.iter().next().cloned());
                    if let Some(name) = name {
                        if state.with_untracked(|view| view.entries.iter().any(|entry| entry.name == name && !entry.is_directory)) {
                            rename_from.set(None); folder_form.set(false); error.set(None);
                            copy_to.set(format!("{name} 副本"));
                            copy_destination.set(String::new());
                            copy_from.set(Some((state.with_untracked(|view| view.path().clone()), name)));
                        } else {
                            error.set(Some("只能複製一般檔案".into()));
                        }
                    }
                }
            >"複製檔案"</button>
            <button type="button"
                disabled=move || loading.get() || creating.get() || selected.with(BTreeSet::len)!=1
                    || !state.with(|view| view.loaded)
                on:click=move |_| {
                    let name=selected.with_untracked(|names|names.iter().next().cloned());
                    if let Some(name)=name {
                        if state.with_untracked(|view|view.entries.iter().any(|entry|entry.name==name && !entry.is_directory)) {
                            copy_from.set(None);rename_from.set(None);error.set(None);
                            move_destination.set(String::new());
                            move_from.set(Some((state.with_untracked(|view|view.path().clone()),name)));
                        } else { error.set(Some("只能移動一般檔案".into())); }
                    }
                }
            >"移動檔案"</button>
            <button type="button"
                disabled=move || loading.get() || creating.get() || selected.with(BTreeSet::len)!=1
                    || !state.with(|view| view.loaded)
                on:click=move |_| {
                    let name=selected.with_untracked(|names|names.iter().next().cloned());
                    if let Some(name)=name {
                        if state.with_untracked(|view|view.entries.iter().any(|entry|entry.name==name && !entry.is_directory)) {
                            copy_from.set(None);rename_from.set(None);move_from.set(None);error.set(None);
                            trash_from.set(Some((state.with_untracked(|view|view.path().clone()),name)));
                        } else {error.set(Some("只能將一般檔案移入垃圾桶".into()));}
                    }
                }
            >"移入垃圾桶"</button>

            <button type="button"
                disabled=move || loading.get() || creating.get() || selected.with(BTreeSet::len) != 1
                    || !state.with(|view| view.loaded)
                on:click=move |_| {
                    if loading.get_untracked() || creating.get_untracked() { return; }
                    let Some(name) = selected.with_untracked(|names| names.iter().next().cloned())
                        else { return; };
                    let Some(path) = state.with_untracked(|view| {
                        view.entries.iter().any(|entry| entry.name == name && !entry.is_directory)
                            .then(|| view.path().clone())
                    }) else {
                        error.set(Some("只能預覽一般檔案".into()));
                        return;
                    };
                    text_preview.set(None);
                    error.set(None);
                    creating.set(true);
                    spawn_local(async move {
                        let result = bridge::preview_authorized_text(&path, &name).await;
                        creating.set(false);
                        match result {
                            Ok(text) => text_preview.set(Some((name, text))),
                            Err(message) => error.set(Some(message)),
                        }
                    });
                }
            >"開啟文字預覽"</button>
            <Show when=move || text_preview.with(Option::is_some)>
                <section aria-label="唯讀文字預覽">
                    <h3>{move || text_preview.with(|item| item.as_ref().map(|(name, _)| name.clone()))}</h3>
                    <pre>{move || text_preview.with(|item| item.as_ref().map(|(_, text)| text.clone()))}</pre>
                    <button type="button" on:click=move |_| text_preview.set(None)>"關閉預覽"</button>
                </section>
            </Show>


            <fieldset class="file-new-directory" disabled=move || loading.get() || creating.get()>
                <legend>"依垃圾桶收據還原"</legend>
                <label>"垃圾桶收據代碼"
                    <input maxlength="36" prop:value=move ||restore_receipt.get()
                        on:input=move |ev| {restore_receipt.set(event_target_value(&ev));restore_plan.set(None);}/>
                </label>
                <button type="button" disabled=move ||restore_receipt.with(|s|s.trim().is_empty())
                    on:click=move |_| {
                        let receipt=restore_receipt.get_untracked().trim().to_owned();
                        if creating.get_untracked()||receipt.is_empty(){return;}
                        restore_plan.set(None);error.set(None);creating.set(true);
                        spawn_local(async move {
                            let result=bridge::preview_authorized_restore(&receipt).await;
                            creating.set(false);
                            match result{Ok(plan)=>restore_plan.set(Some(plan)),Err(message)=>error.set(Some(message))}
                        });
                    }>"預覽還原"</button>
                <Show when=move ||restore_plan.with(Option::is_some)>
                    <p>{move||restore_plan.with(|row|row.as_ref().map(|p|format!("原位置：授權根目錄/{}/{}",p.path.join("/"),p.name)))}</p>
                    <button type="button" on:click=move |_|{
                        if creating.get_untracked(){return;}
                        let Some(plan)=restore_plan.get_untracked() else{return;};
                        creating.set(true);created.set(None);error.set(None);
                        spawn_local(async move {
                            let result=bridge::confirm_authorized_restore(&plan).await;
                            creating.set(false);
                            match result {
                                Ok(outcome)=>{
                                    restore_plan.set(None);restore_receipt.set(String::new());
                                    let message=if outcome.receipt_saved {format!("已還原：{}（收據 {}）",plan.name,outcome.operation)}else{format!("已還原：{}，但還原收據未完整寫入，請核對原位置",plan.name)};
                                    created.set(Some(message));navigate.run((plan.path,Navigation::Open));
                                }
                                Err(message)=>{restore_plan.set(None);error.set(Some(message));}
                            }
                        });
                    }>"確認還原"</button>
                    <button type="button" on:click=move |_|restore_plan.set(None)>"取消還原"</button>
                </Show>
            </fieldset>
            <Show when=move || trash_from.with(Option::is_some)>
                <fieldset class="file-new-directory" disabled=move || creating.get()>
                    <legend>"移入垃圾桶確認"</legend>
                    <p>{move || trash_from.with(|item|item.as_ref().map(|(path,name)|format!("檔案：授權根目錄/{}/{name}",path.join("/"))))}</p>
                    <button type="button" on:click=move |_| {
                        if creating.get_untracked() {return;}
                        let Some((path,name))=trash_from.get_untracked() else {return;};
                        creating.set(true);created.set(None);error.set(None);
                        spawn_local(async move {
                            let result=bridge::trash_authorized_file(&path,&name).await;
                            creating.set(false);
                            match result {
                               Ok(receipt)=>{trash_from.set(None);restore_receipt.set(receipt.clone());restore_plan.set(None);created.set(Some(format!("已移入垃圾桶：{name}（收據 {receipt}）")));navigate.run((path,Navigation::Open));}
                                Err(message)=>error.set(Some(message)),
                            }
                        });
                    }>"確認移入"</button>
                    <button type="button" on:click=move |_|trash_from.set(None)>"取消"</button>
                </fieldset>
            </Show>
            <Show when=move || move_from.with(Option::is_some)>
                <fieldset class="file-new-directory" disabled=move || creating.get()>
                    <legend>"移動檔案確認"</legend>
                    <p>{move || move_from.with(|item|item.as_ref().map(|(path,name)|format!("來源：授權根目錄/{}/{name}",path.join("/"))))}</p>
                    <label>"目的資料夾（從授權根目錄起，以 / 分隔）"
                        <input name="move-destination" prop:value=move || move_destination.get()
                            on:input=move |event|move_destination.set(event_target_value(&event))/>
                    </label>
                    <button type="button" disabled=move || move_destination.with(|path|path.trim().is_empty())
                        on:click=move |_| {
                            if creating.get_untracked() { return; }
                            let Some((from_path,from))=move_from.get_untracked() else { return; };
                            let raw=move_destination.get_untracked();
                            let to_path: Vec<String>=raw.split('/').map(str::to_owned).collect();
                            if to_path.iter().any(|part|part.is_empty() || part=="." || part=="..") {
                                error.set(Some("目的資料夾路徑無效".into()));return;
                            }
                            creating.set(true);created.set(None);error.set(None);
                            spawn_local(async move {
                                let result=bridge::move_authorized_file(&from_path,&from,&to_path,&from).await;
                                creating.set(false);
                                match result {
                                    Ok(()) => {move_from.set(None);created.set(Some(format!("已移動檔案：{from}")));navigate.run((from_path,Navigation::Open));}
                                    Err(message) => error.set(Some(message)),
                                }
                            });
                        }
                    >"確認移動"</button>
                    <button type="button" on:click=move |_|move_from.set(None)>"取消移動"</button>
                </fieldset>
            </Show>
            <Show when=move || copy_from.with(Option::is_some)>
                <fieldset class="file-new-directory" disabled=move || creating.get()>
                    <legend>"複製檔案確認"</legend>
                    <p>{move || copy_from.with(|item| item.as_ref().map(|(path,name)|format!("來源：授權根目錄/{}/{name}",path.join("/"))))}</p>
                    <label>"副本名稱"
                        <input name="copy-file-name" prop:value=move || copy_to.get()
                            on:input=move |event| copy_to.set(event_target_value(&event))/>
                    </label>
                    <label>"目的資料夾（從授權根目錄起，以 / 分隔；留空為目前資料夾）"
                        <input name="copy-destination" prop:value=move || copy_destination.get()
                            on:input=move |event| copy_destination.set(event_target_value(&event))/>
                    </label>
                    <button type="button" disabled=move || copy_to.with(|name| name.trim().is_empty())
                        on:click=move |_| {
                            if creating.get_untracked() { return; }
                            let Some((path, from)) = copy_from.get_untracked() else { return; };
                            let to = copy_to.get_untracked();
                            let destination = copy_destination.get_untracked();
                            let to_path: Vec<String> = if destination.is_empty() { path.clone() } else {
                                destination.split('/').map(str::to_owned).collect()
                            };
                            if to_path.iter().any(|part| part.is_empty() || part == "." || part == "..") {
                                error.set(Some("目的資料夾路徑無效".into())); return;
                            }
                            creating.set(true); created.set(None); error.set(None);
                            spawn_local(async move {
                                let result = if to_path == path {
                                    bridge::copy_authorized_file(&path, &from, &to).await
                                } else {
                                    bridge::copy_authorized_file_to_folder(&path, &from, &to_path, &to).await
                                };
                                creating.set(false);
                                match result {
                                    Ok(()) => {
                                        copy_from.set(None);
                                        created.set(Some(format!("已複製檔案：{from} → 授權根目錄/{}/{to}", to_path.join("/"))));
                                        navigate.run((to_path, Navigation::Open));
                                    }
                                    Err(message) => error.set(Some(message)),
                                }
                            });
                        }
                    >"確認複製"</button>
                    <button type="button" on:click=move |_| copy_from.set(None)>"取消複製"</button>
                </fieldset>
            </Show>
            <Show when=move || rename_from.with(Option::is_some)>
                <fieldset class="file-new-directory"
                    disabled=move || creating.get()>
                    <legend>"重新命名確認"</legend>
                    <p>{move || rename_from.with(|item| item.as_ref().map(|(path,name)|format!("原項目：授權根目錄/{}/{name}",path.join("/"))))}</p>
                    <label>"新名稱"
                        <input name="rename-entry-name"
                            prop:value=move || rename_to.get()
                            on:input=move |event|rename_to.set(event_target_value(&event))/>
                    </label>
                    <button type="button"
                        disabled=move || rename_to.with(|name|name.trim().is_empty())
                        on:click=move |_| {
                            if creating.get_untracked() { return; }

                            let Some((path,from))=rename_from.get_untracked() else { return; };
                            let to=rename_to.get_untracked();

                            creating.set(true);
                            created.set(None);
                            error.set(None);

                            spawn_local(async move {
                                let result=crate::fil::fil2001::web_service::bridge::rename_authorized_entry(&path,&from,&to).await;

                                creating.set(false);

                                match result {
                                    Ok(())=>{
                                        rename_from.set(None);
                                        created.set(Some(format!("已重新命名：{from} → {to}")));
                                        navigate.run((path,Navigation::Open));
                                    }
                                    Err(message)=>error.set(Some(message)),
                                }
                            });
                        }
                    >"確認重新命名"</button>
                    <button type="button"
                        on:click=move |_|rename_from.set(None)
                    >"取消重新命名"</button>
                </fieldset>
            </Show>
            <Show when=move || folder_form.get()>
                <fieldset class="file-new-directory"
                    disabled=move || creating.get()>
                    <legend>"建立資料夾確認"</legend>
                    <p>{move || format!("建立位置：授權根目錄/{}", state.with(|view| view.path().join("/")))}</p>
                    <label>"資料夾名稱"
                        <input name="new-directory-name"
                            prop:value=move || folder_name.get()
                            on:input=move |ev| folder_name.set(event_target_value(&ev)) />
                    </label>
                    <button type="button"
                        disabled=move || folder_name.with(|name| name.trim().is_empty())
                        on:click=move |_| {
                            if creating.get_untracked() { return; }

                            let path = state.with_untracked(|view| view.path().clone());
                            let name = folder_name.get_untracked();

                            creating.set(true);
                            created.set(None);
                            error.set(None);

                            spawn_local(async move {
                                let result = crate::fil::fil2001::web_service::bridge::create_authorized_directory(&path, &name).await;

                                creating.set(false);

                                match result {
                                    Ok(()) => {
                                        folder_form.set(false);
                                        created.set(Some(format!("已建立資料夾：{name}")));
                                        navigate.run((path, Navigation::Open));
                                    }
                                    Err(message) => error.set(Some(message)),
                                }
                            });
                        }
                    >"確認建立"</button>
                    <button type="button"
                        on:click=move |_| folder_form.set(false)
                    >"取消"</button>
                </fieldset>
            </Show>
            {move || created.get().map(|message| view! { <p role="status">{message}</p> })}
            <Show when=move || failed_target.get().is_some()>
                <button type="button"
                    disabled=move ||loading.get()||creating.get()
                    on:click=move |_|{if let Some(target)=failed_target.get_untracked(){navigate.run(target);}}
                >"重試讀取"</button>
            </Show>
            <div class="file-tools">
                <div class="file-navigation"
                    role="group"
                    aria-label="目錄導覽">
                    <button type="button"
                        disabled=move || loading.get() || creating.get() || state.with(|view| view.index == 0)
                        on:click=move |_| go_history(true)
                    >"上一頁"</button>
                    <button type="button"
                        disabled=move || loading.get() || creating.get() || state.with(|view| view.index + 1 >= view.history.len())
                        on:click=move |_| go_history(false)
                    >"下一頁"</button>
                    <button type="button"
                        disabled=move || loading.get() || creating.get() || state.with(|view| view.path().is_empty())
                        on:click=move |_| {
                            let mut path = state.with_untracked(|view| view.path().clone());
                            path.pop();
                            navigate.run((path, Navigation::Open));
                        }
                    >"上一層"</button>
                    <button type="button"
                        disabled=move || loading.get()
                        on:click=move |_| {
                            navigate.run((state.with_untracked(|view| view.path().clone()), Navigation::Open));
                        }
                    >"重新整理"</button>
                </div>
                <div role="group" aria-label="內容顯示方式">
                    <button type="button"
                        aria-pressed=move || (!icons.get()).to_string()
                        on:click=move |_| icons.set(false)
                    >"詳細清單"</button>
                    <button type="button"
                        aria-pressed=move || icons.get().to_string()
                        on:click=move |_| icons.set(true)
                    >"圖示"</button>
                </div>
            </div>
            <div class="file-name-filter">
                <label for="file-name-filter">"目前目錄名稱篩選"</label>
                <input id="file-name-filter"
                    type="search"
                    prop:value=move ||name_filter.get()
                    disabled=move ||loading.get() || !state.with(|v|v.loaded)
                    on:input=move |event|{
                        name_filter.set(event_target_value(&event));
                        selected.update(BTreeSet::clear);
                    }
                />
                <Show when=move ||!name_filter.get().is_empty()>
                    <button type="button"
                        on:click=move |_|name_filter.set(String::new())
                    >"清除名稱篩選"</button>
                </Show>
            </div>
            <Show when=move ||state.with(|v|v.loaded && !v.entries.is_empty()) && sorted.with(Vec::is_empty)><p role="status">"沒有符合名稱的項目；可清除篩選查看目前目錄。"</p></Show>
            <nav class="file-breadcrumbs"
                aria-label="目前目錄路徑">
                <button type="button"
                    disabled=move || loading.get()
                    on:click=move |_| navigate.run((Vec::new(), Navigation::Open))
                >"授權根目錄"</button>
                {move || state.with(|view| view.path().clone()).into_iter().enumerate().map(|(index, name)| {
                    let path = state.with_untracked(|view| view.path()[..=index].to_vec());
                    view! {
                        <span aria-hidden="true">"/"</span>
                        <button type="button"
                            disabled=move || loading.get() || creating.get()
                            on:click=move |_| navigate.run((path.clone(), Navigation::Open))
                        >{name}</button>
                    }
                }).collect_view()}
            </nav>
            {move || error.get().map(|message| view! { <p class="control-error" role="alert">{message}</p> })}
            <div class="file-body">
                <nav class="file-tree"
                    aria-label="授權目錄樹">
                    <h3>"目錄"</h3>
                    <button type="button"
                        aria-current=move || state.with(|view| view.path().is_empty()).then_some("location")
                        disabled=move || loading.get()
                        on:click=move |_| navigate.run((Vec::new(), Navigation::Open))
                    >"授權根目錄"</button>
                    {move || state.with(|view| {
                        view.tree.iter().flat_map(|(path, children)| children.iter().map(|name| extend(path, name))).collect::<BTreeSet<_>>()
                    }).into_iter().map(|path| {
                        let name = path.last().cloned().unwrap_or_default();
                        let indent = format!("--tree-depth:{}", path.len().min(5));
                        let active_path = path.clone();
                        view! {
                            <button type="button"
                                class="file-tree-item"
                                style=indent
                                aria-current=move || state.with(|view| view.path() == &active_path).then_some("location")
                                disabled=move || loading.get() || creating.get()
                                on:click=move |_| navigate.run((path.clone(), Navigation::Open))
                            >{name}</button>
                        }
                    }).collect_view()}
                </nav>
                <div class="file-list">
                    <p class="file-count"
                        role="status">{move || state.with(|view| {
                            if loading.get() {
                                "正在讀取目錄…".to_owned()
                            } else if !view.loaded {
                                "目錄內容尚未載入。".to_owned()
                            } else if view.skipped > 0 {
                                format!("{} 個項目 · 選取 {} 個 · 略過 {} 個不可讀或連結項目", view.entries.len(), selected.with(BTreeSet::len), view.skipped)
                            } else if view.entries.is_empty() {
                                "這個目錄是空的。".to_owned()
                            } else {
                                format!("{} 個項目 · 選取 {} 個", view.entries.len(), selected.with(BTreeSet::len))
                            }
                        })}
                    </p>
                    <Show when=move || state.with(|view| view.loaded && !view.entries.is_empty())>
                        {move || if icons.get() {
                            view! { <ul class="file-icons">
                                <For each=move || sorted.get()
                                    key=icon_entry_key
                                    children=move |entry| {
                                        let name = entry.name.clone();
                                        view! { <li>
                                            <span class="file-kind"
                                                aria-hidden="true">
                                                {if entry.is_directory {
                                                    "▰"
                                                } else {
                                                     "▤"
                                                }}
                                            </span>
                                            <FileSelection name=entry.name.clone() selected />
                                            {if entry.is_directory {
                                                view! { <button type="button" on:click=move |_| open_folder(&name)>{entry.name}</button> }.into_any()
                                            } else {
                                                view! { <span>{entry.name}</span> }.into_any()
                                            }}
                                        </li>}
                                    }
                                />
                            </ul> }.into_any()
                        } else {
                            view! {
                                <div class="file-table-scroll"
                                    tabindex="0"
                                    role="region"
                                    aria-label="詳細內容">
                                    <table>
                                        <thead>
                                            <tr>
                                                <th scope="col">"選取"</th>
                                                {[SortField::Name, SortField::Kind, SortField::Size, SortField::Modified].into_iter().map(|field| view! {
                                                <th scope="col"
                                                    aria-sort=move || sort.with(|(current, reverse)| (*current == field).then_some(if *reverse { "descending" } else { "ascending" }))>
                                                    <button type="button"
                                                        on:click=move |_| sort.update(|(current, reverse)| {
                                                            *reverse = *current == field && !*reverse;
                                                            *current = field;
                                                        })
                                                    >{field.title()}</button>
                                                </th>
                                                }).collect_view()}
                                            </tr>
                                        </thead>
                                        <tbody>
                                        <For each=move || sorted.get()
                                            key=|entry| (entry.name.clone(), entry.is_directory, entry.size_bytes, entry.modified_at)
                                            children=move |entry| {
                                                let name = entry.name.clone();
                                                let double = name.clone();
                                                view! {
                                                    <tr on:dblclick=move |_| { if entry.is_directory { open_folder(&double); } }>
                                                        <td><FileSelection name=entry.name.clone() selected /></td>
                                                        <td>{if entry.is_directory {
                                                            view! { <button type="button" on:click=move |_| open_folder(&name)>{entry.name}</button> }.into_any()
                                                        } else {
                                                            view! { <span>{entry.name}</span> }.into_any()
                                                        }}</td>
                                                        <td>{if entry.is_directory { "資料夾" } else { "檔案" }}</td>
                                                        <td>{entry.size_bytes.map(|bytes| format!("{bytes} B")).unwrap_or_else(|| "—".into())}</td>
                                                        <td>{entry.modified_at.map(format_time).unwrap_or_else(|| "—".into())}</td>
                                                    </tr>
                                                }
                                            }/>
                                        </tbody>
                                    </table>
                                </div> }.into_any()
                            }
                        }
                    </Show>
                </div>
            </div>
        </div>
    }
}

#[component]
fn FileSelection(name: String, selected: RwSignal<BTreeSet<String>>) -> impl IntoView {
    let checked = name.clone();
    let label = format!("選取 {name}");
    view! {
        <input type="checkbox"
            aria-label=label
            prop:checked=move || selected.with(|names| names.contains(&checked))
            on:change=move |event| selected.update(|names| {
                if event_target_checked(&event) {
                    names.insert(name.clone());
                } else {
                    names.remove(&name);
                }
            })
        />
    }
}

fn format_time(seconds: u64) -> String {
    #[cfg(target_arch = "wasm32")]
    {
        js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(seconds as f64 * 1000.0))
            .to_locale_string("zh-TW", &wasm_bindgen::JsValue::UNDEFINED)
            .into()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        seconds.to_string()
    }
}

/// 檔案替換成同名目錄時重新建立圖示項目，讓進入目錄的入口隨列更新。
fn icon_entry_key(entry: &DirectoryEntry) -> (String, bool) {
    (entry.name.clone(), entry.is_directory)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_entry_key_changes_when_file_becomes_directory() {
        let mut entry = DirectoryEntry {
            name: "same-name".into(),
            is_directory: false,
            size_bytes: Some(1),
            modified_at: None,
        };
        let file_key = icon_entry_key(&entry);
        assert_eq!(file_key, ("same-name".into(), false));
        entry.is_directory = true;
        assert_eq!(icon_entry_key(&entry), ("same-name".into(), true));
    }
}
