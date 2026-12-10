use crate::pcm::pcm2002::web_dto::IdleDraft;
use leptos::prelude::*;

#[component]
pub(crate) fn IdleAppearance(
    pending: RwSignal<Option<IdleDraft>>,
    available: ReadSignal<bool>,
    custom: ReadSignal<bool>,
    on_pick: Callback<leptos::ev::Event>,
) -> impl IntoView {
    view! {
        <details>
            <summary>"外觀覆寫（選用）"</summary>
            <p>{move|| if custom.get() {"目前已設定自訂待機外觀"} else {"目前使用內建待機外觀"}}</p>
            <Show when=move||available.get() fallback=||view!{<p>"此平台尚未啟用待機換圖。"</p>}>
                <label>"選擇待機圖片"
                    <input type="file" id="pet-idle-image" accept="image/png,image/jpeg,image/webp"
                        on:change=move|e|on_pick.run(e)/>
                </label>
                <p>"只更換待機姿態。確認預覽後，按「儲存設定」才生效。"</p>
                <Show when=move||pending.with(Option::is_some)>
                    <img id="pet-idle-preview" alt="待機外觀草稿預覽"
                        style="width:128px;height:128px;object-fit:contain"
                        src=move||pending.with(|p|p.as_ref().map(|v|v.preview.clone()).unwrap_or_default())/>
                </Show>
            </Show>
        </details>
    }
}
