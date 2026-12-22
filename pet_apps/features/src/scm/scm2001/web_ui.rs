use crate::common::web::bridge;
use crate::fil::fil2001::web_service::generation::accept_scan_result;
use leptos::prelude::*;
use leptos::task::spawn_local;

/// 授權根一般掃描的唯讀預覽。
#[component]
pub(crate) fn ScanPreview(active: Signal<bool>) -> impl IntoView {
    let generation = RwSignal::new(0_u64);
    let busy = RwSignal::new(false);
    let regular_request = RwSignal::new(None::<u64>);
    let cancelling = RwSignal::new(false);
    let status = RwSignal::new(String::new());
    let failed = RwSignal::new(false);

    Effect::new(move |_| {
        if !active.get() {
            generation.update(|g| *g = g.wrapping_add(1));
            status.set(String::new());
            failed.set(false);
        }
    });

    let start = Callback::new(move |find_duplicates: bool| {
        if busy.get_untracked() || !active.get_untracked() {
            return;
        }
        generation.update(|g| *g = g.wrapping_add(1));
        let request = generation.get_untracked();
        busy.set(true);
        regular_request.set((!find_duplicates).then_some(request));
        cancelling.set(false);
        failed.set(false);
        status.set("掃描中".into());
        spawn_local(async move {
            let result = if find_duplicates {
                bridge::scan_duplicate_preview()
                    .await
                    .map(|preview| Some(preview.summary()))
            } else {
                bridge::run_cancellable_file_scan(&request.to_string())
                    .await
                    .map(|result| result.map(|preview| preview.summary()))
            };
            busy.set(false);
            regular_request.set(None);
            cancelling.set(false);
            if accept_scan_result(request, generation.get_untracked()) {
                match result {
                    Ok(Some(preview)) => status.set(preview),
                    Ok(None) => status.set("一般掃描已停止".into()),
                    Err(()) => {
                        failed.set(true);
                        status.set("無法完成掃描預覽，請確認授權目錄後重試。".into());
                    }
                }
            }
        });
    });

    view! {
        <section aria-labelledby="file-scan-title">
            <h3 id="file-scan-title">"授權根掃描"</h3>
            <button type="button" disabled=move || busy.get()
                on:click=move |_| start.run(false)>"掃描預覽"</button>
            <button type="button" disabled=move || busy.get()
                on:click=move |_| start.run(true)>"掃描重複檔案"</button>
            <Show when=move || busy.get() && status.with(|text| text == "掃描中")>
                <button type="button" on:click=move |_| {
                    if let Some(request)=regular_request.get_untracked() {
                        if cancelling.get_untracked(){return;}
                        cancelling.set(true);
                        spawn_local(async move {
                            let result=bridge::cancel_file_scan(&request.to_string()).await;
                            if regular_request.get_untracked()==Some(request) {
                                if matches!(result,Ok(true)) {
                                    status.set("正在停止掃描".into());
                                } else {
                                    cancelling.set(false);
                                    status.set("掃描中".into());
                                }
                            }
                        });
                    } else {
                        generation.update(|g| *g = g.wrapping_add(1));
                        status.set("已取消預覽".into());
                    }
                }>{move || if regular_request.get().is_some() {"停止掃描"} else {"取消預覽"}}</button>
            </Show>
            <p role=move || if failed.get() { "alert" } else { "status" }>{move || status.get()}</p>
        </section>
    }
}
