use cofestory_core::{
    Bean, CreateBeanRequest, CreateEquipmentRequest, EquipmentItem, EquipmentKind, RoastLevel,
    UpdateBeanRequest, UpdateEquipmentRequest,
};
use leptos::prelude::*;
use uuid::Uuid;

use crate::api::ApiClient;
use crate::components::confirm_dialog::ConfirmDialog;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InventorySubTab {
    Equipment,
    Beans,
}

#[component]
pub fn InventoryView(
    api: RwSignal<ApiClient>,
    equipment: RwSignal<Vec<EquipmentItem>>,
    beans: RwSignal<Vec<Bean>>,
    on_reload: Callback<()>,
    on_notify: Callback<(String, bool)>,
) -> impl IntoView {
    let sub_tab = RwSignal::new(InventorySubTab::Equipment);

    view! {
        <section class="stack">
            <div class="page-header">
                <div>
                    <h1>"기물 / 원두 관리"</h1>
                    <p>"보유 중인 그라인더·드리퍼·필터와 원두 정보를 미리 등록하고 레시피·커핑 노트에서 빠르게 선택합니다."</p>
                </div>
            </div>

            <div class="subtab-bar" role="tablist" aria-label="관리 항목">
                <button
                    type="button"
                    role="tab"
                    class=move || if sub_tab.get() == InventorySubTab::Equipment { "subtab-btn active" } else { "subtab-btn" }
                    aria-selected=move || if sub_tab.get() == InventorySubTab::Equipment { "true" } else { "false" }
                    on:click=move |_| sub_tab.set(InventorySubTab::Equipment)
                >
                    {move || format!("기물 관리 ({})", equipment.get().len())}
                </button>
                <button
                    type="button"
                    role="tab"
                    class=move || if sub_tab.get() == InventorySubTab::Beans { "subtab-btn active" } else { "subtab-btn" }
                    aria-selected=move || if sub_tab.get() == InventorySubTab::Beans { "true" } else { "false" }
                    on:click=move |_| sub_tab.set(InventorySubTab::Beans)
                >
                    {move || format!("원두 관리 ({})", beans.get().len())}
                </button>
            </div>

            {move || match sub_tab.get() {
                InventorySubTab::Equipment => view! {
                    <EquipmentPanel api=api equipment=equipment on_reload=on_reload on_notify=on_notify />
                }.into_any(),
                InventorySubTab::Beans => view! {
                    <BeansPanel api=api beans=beans on_reload=on_reload on_notify=on_notify />
                }.into_any(),
            }}
        </section>
    }
}

#[component]
fn EquipmentPanel(
    api: RwSignal<ApiClient>,
    equipment: RwSignal<Vec<EquipmentItem>>,
    on_reload: Callback<()>,
    on_notify: Callback<(String, bool)>,
) -> impl IntoView {
    let filter_kind = RwSignal::new(Option::<EquipmentKind>::None);
    let editing_id = RwSignal::new(Option::<Uuid>::None);
    let kind = RwSignal::new(EquipmentKind::Dripper);
    let name = RwSignal::new(String::new());
    let is_switch = RwSignal::new(false);
    let memo = RwSignal::new(String::new());
    let saving = RwSignal::new(false);

    let (confirm_open, set_confirm_open) = signal(false);
    let (confirm_title, set_confirm_title) = signal(String::new());
    let (confirm_message, set_confirm_message) = signal(String::new());
    let delete_target = RwSignal::new(Option::<Uuid>::None);

    let reset_form = move || {
        editing_id.set(None);
        name.set(String::new());
        is_switch.set(false);
        memo.set(String::new());
    };

    let handle_submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if saving.get_untracked() {
            return;
        }
        let name_val = name.get_untracked();
        if name_val.trim().is_empty() {
            on_notify.run(("기물 이름을 입력해 주세요.".to_string(), true));
            return;
        }
        let k = kind.get_untracked();
        let sw = k == EquipmentKind::Dripper && is_switch.get_untracked();
        let memo_opt = non_empty(memo.get_untracked());
        let target = editing_id.get_untracked();
        let client = api.get_untracked();

        saving.set(true);
        leptos::task::spawn_local(async move {
            let res = match target {
                None => client
                    .create_equipment(&CreateEquipmentRequest {
                        kind: k,
                        name: name_val,
                        is_switch: sw,
                        memo: memo_opt,
                    })
                    .await
                    .map(|_| "기물을 등록했습니다."),
                Some(id) => client
                    .update_equipment(
                        id,
                        &UpdateEquipmentRequest {
                            kind: k,
                            name: name_val,
                            is_switch: sw,
                            memo: memo_opt,
                        },
                    )
                    .await
                    .map(|_| "기물을 수정했습니다."),
            };
            saving.set(false);
            match res {
                Ok(msg) => {
                    reset_form();
                    on_notify.run((msg.to_string(), false));
                    on_reload.run(());
                }
                Err(err) => on_notify.run((err, true)),
            }
        });
    };

    let on_confirm_delete = Callback::new(move |()| {
        if let Some(id) = delete_target.get_untracked() {
            let client = api.get_untracked();
            leptos::task::spawn_local(async move {
                match client.delete_equipment(id).await {
                    Ok(()) => {
                        on_notify.run(("기물을 삭제했습니다.".to_string(), false));
                        on_reload.run(());
                    }
                    Err(err) => on_notify.run((err, true)),
                }
            });
        }
        delete_target.set(None);
        set_confirm_open.set(false);
    });

    let on_cancel_delete = Callback::new(move |()| {
        delete_target.set(None);
        set_confirm_open.set(false);
    });

    let filtered = Memo::new(move |_| {
        let f = filter_kind.get();
        equipment
            .get()
            .into_iter()
            .filter(|e| f.is_none_or(|k| e.kind == k))
            .collect::<Vec<_>>()
    });

    view! {
        <div class="stack">
            <form class="card stack" on:submit=handle_submit>
                <div class="row-between">
                    <h2 class="card-title">
                        {move || if editing_id.get().is_some() { "기물 수정" } else { "기물 등록" }}
                    </h2>
                    <Show when=move || editing_id.get().is_some()>
                        <button type="button" class="btn btn-sm" on:click=move |_| reset_form()>
                            "수정 취소"
                        </button>
                    </Show>
                </div>

                <div class="form-grid">
                    <div class="field">
                        <label for="eq-kind">"종류 *"</label>
                        <select
                            id="eq-kind"
                            on:change=move |ev| {
                                if let Ok(k) = event_target_value(&ev).parse::<EquipmentKind>() {
                                    kind.set(k);
                                }
                            }
                        >
                            {EquipmentKind::all()
                                .into_iter()
                                .map(|k| {
                                    view! {
                                        <option value=k.as_str() prop:selected=move || kind.get() == k>
                                            {k.label_ko()}
                                        </option>
                                    }
                                })
                                .collect_view()}
                        </select>
                    </div>
                    <div class="field">
                        <label for="eq-name">"이름 *"</label>
                        <input
                            id="eq-name"
                            type="text"
                            required
                            placeholder="예: Hario Switch 02 / Comandante C40 / Cafec Abaca"
                            prop:value=move || name.get()
                            on:input=move |ev| name.set(event_target_value(&ev))
                        />
                    </div>
                    <div class="field">
                        <label for="eq-memo">"메모"</label>
                        <input
                            id="eq-memo"
                            type="text"
                            placeholder="버 교체, 재질, 특징 등..."
                            prop:value=move || memo.get()
                            on:input=move |ev| memo.set(event_target_value(&ev))
                        />
                    </div>
                </div>

                <Show when=move || kind.get() == EquipmentKind::Dripper>
                    <label class="checkbox-inline" for="eq-is-switch">
                        <input
                            id="eq-is-switch"
                            type="checkbox"
                            prop:checked=move || is_switch.get()
                            on:change=move |ev| is_switch.set(event_target_checked(&ev))
                        />
                        <span>"스위치 / 침출식 밸브 드리퍼 (예: Hario Switch, Clever)"</span>
                    </label>
                </Show>

                <div class="row" style="justify-content: flex-end;">
                    <button type="submit" class="btn btn-primary" disabled=move || saving.get()>
                        {move || if saving.get() { "저장 중..." } else if editing_id.get().is_some() { "기물 수정 저장" } else { "+ 기물 추가" }}
                    </button>
                </div>
            </form>

            <div class="row">
                <button
                    type="button"
                    class=move || if filter_kind.get().is_none() { "chip-btn active" } else { "chip-btn" }
                    on:click=move |_| filter_kind.set(None)
                >
                    "전체"
                </button>
                {EquipmentKind::all()
                    .into_iter()
                    .map(|k| {
                        view! {
                            <button
                                type="button"
                                class=move || if filter_kind.get() == Some(k) { "chip-btn active" } else { "chip-btn" }
                                on:click=move |_| filter_kind.set(Some(k))
                            >
                                {k.label_ko()}
                            </button>
                        }
                    })
                    .collect_view()}
            </div>

            {move || {
                let items = filtered.get();
                if items.is_empty() {
                    view! {
                        <div class="empty-state">
                            <p>"등록된 기물이 없습니다. 여기서 추가하거나 새 레시피 입력 시 자동으로 저장됩니다."</p>
                        </div>
                    }.into_any()
                } else {
                    view! {
                        <div class="card-grid">
                            {items
                                .into_iter()
                                .map(|item| {
                                    let edit_item = item.clone();
                                    let del_id = item.id;
                                    let del_name = item.name.clone();
                                    view! {
                                        <article class="card stack" style="gap: 0.65rem;">
                                            <div class="row-between">
                                                <div class="row">
                                                    <span class="metric-chip">{item.kind.label_ko()}</span>
                                                    {item.is_switch.then(|| view! {
                                                        <span class="metric-chip positive">"스위치"</span>
                                                    })}
                                                </div>
                                            </div>
                                            <h3 class="card-title">{item.name}</h3>
                                            {item.memo.map(|m| view! { <p class="card-meta" style="margin: 0;">{m}</p> })}
                                            <div class="row" style="margin-block-start: auto;">
                                                <button
                                                    type="button"
                                                    class="btn btn-sm"
                                                    on:click=move |_| {
                                                        editing_id.set(Some(edit_item.id));
                                                        kind.set(edit_item.kind);
                                                        name.set(edit_item.name.clone());
                                                        is_switch.set(edit_item.is_switch);
                                                        memo.set(edit_item.memo.clone().unwrap_or_default());
                                                    }
                                                >
                                                    "수정"
                                                </button>
                                                <button
                                                    type="button"
                                                    class="btn btn-sm btn-danger"
                                                    on:click=move |_| {
                                                        delete_target.set(Some(del_id));
                                                        set_confirm_title.set("기물 삭제".to_string());
                                                        set_confirm_message.set(format!("'{del_name}' 기물을 삭제하시겠습니까?"));
                                                        set_confirm_open.set(true);
                                                    }
                                                >
                                                    "삭제"
                                                </button>
                                            </div>
                                        </article>
                                    }
                                })
                                .collect_view()}
                        </div>
                    }.into_any()
                }
            }}

            <ConfirmDialog
                open=confirm_open
                title=confirm_title
                message=confirm_message
                confirm_label="삭제"
                on_confirm=on_confirm_delete
                on_cancel=on_cancel_delete
            />
        </div>
    }
}

#[component]
fn BeansPanel(
    api: RwSignal<ApiClient>,
    beans: RwSignal<Vec<Bean>>,
    on_reload: Callback<()>,
    on_notify: Callback<(String, bool)>,
) -> impl IntoView {
    let editing_id = RwSignal::new(Option::<Uuid>::None);
    let name = RwSignal::new(String::new());
    let roastery = RwSignal::new(String::new());
    let roast_date = RwSignal::new(String::new());
    let roast_level = RwSignal::new(String::new());
    let memo = RwSignal::new(String::new());
    let saving = RwSignal::new(false);

    let (confirm_open, set_confirm_open) = signal(false);
    let (confirm_title, set_confirm_title) = signal(String::new());
    let (confirm_message, set_confirm_message) = signal(String::new());
    let delete_target = RwSignal::new(Option::<Uuid>::None);

    let reset_form = move || {
        editing_id.set(None);
        name.set(String::new());
        roastery.set(String::new());
        roast_date.set(String::new());
        roast_level.set(String::new());
        memo.set(String::new());
    };

    let handle_submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if saving.get_untracked() {
            return;
        }
        let name_val = name.get_untracked();
        if name_val.trim().is_empty() {
            on_notify.run(("원두 이름을 입력해 주세요.".to_string(), true));
            return;
        }
        let roastery_opt = non_empty(roastery.get_untracked());
        let date_opt = non_empty(roast_date.get_untracked());
        let level_opt = roast_level
            .get_untracked()
            .trim()
            .parse::<RoastLevel>()
            .ok();
        let memo_opt = non_empty(memo.get_untracked());
        let target = editing_id.get_untracked();
        let client = api.get_untracked();

        saving.set(true);
        leptos::task::spawn_local(async move {
            let res = match target {
                None => client
                    .create_bean(&CreateBeanRequest {
                        name: name_val,
                        roastery: roastery_opt,
                        roast_date: date_opt,
                        roast_level: level_opt,
                        memo: memo_opt,
                    })
                    .await
                    .map(|_| "원두를 등록했습니다."),
                Some(id) => client
                    .update_bean(
                        id,
                        &UpdateBeanRequest {
                            name: name_val,
                            roastery: roastery_opt,
                            roast_date: date_opt,
                            roast_level: level_opt,
                            memo: memo_opt,
                        },
                    )
                    .await
                    .map(|_| "원두 정보를 수정했습니다."),
            };
            saving.set(false);
            match res {
                Ok(msg) => {
                    reset_form();
                    on_notify.run((msg.to_string(), false));
                    on_reload.run(());
                }
                Err(err) => on_notify.run((err, true)),
            }
        });
    };

    let on_confirm_delete = Callback::new(move |()| {
        if let Some(id) = delete_target.get_untracked() {
            let client = api.get_untracked();
            leptos::task::spawn_local(async move {
                match client.delete_bean(id).await {
                    Ok(()) => {
                        on_notify.run(("원두를 삭제했습니다.".to_string(), false));
                        on_reload.run(());
                    }
                    Err(err) => on_notify.run((err, true)),
                }
            });
        }
        delete_target.set(None);
        set_confirm_open.set(false);
    });

    let on_cancel_delete = Callback::new(move |()| {
        delete_target.set(None);
        set_confirm_open.set(false);
    });

    view! {
        <div class="stack">
            <form class="card stack" on:submit=handle_submit>
                <div class="row-between">
                    <h2 class="card-title">
                        {move || if editing_id.get().is_some() { "원두 수정" } else { "원두 등록" }}
                    </h2>
                    <Show when=move || editing_id.get().is_some()>
                        <button type="button" class="btn btn-sm" on:click=move |_| reset_form()>
                            "수정 취소"
                        </button>
                    </Show>
                </div>

                <div class="form-grid">
                    <div class="field">
                        <label for="bean-name">"원두 이름 *"</label>
                        <input
                            id="bean-name"
                            type="text"
                            required
                            placeholder="예: 에티오피아 예가체프 워카"
                            prop:value=move || name.get()
                            on:input=move |ev| name.set(event_target_value(&ev))
                        />
                    </div>
                    <div class="field">
                        <label for="bean-roastery">"로스팅 업체"</label>
                        <input
                            id="bean-roastery"
                            type="text"
                            placeholder="예: 로스터리명"
                            prop:value=move || roastery.get()
                            on:input=move |ev| roastery.set(event_target_value(&ev))
                        />
                    </div>
                    <div class="field">
                        <label for="bean-roast-date">"로스팅 날짜"</label>
                        <input
                            id="bean-roast-date"
                            type="date"
                            prop:value=move || roast_date.get()
                            on:input=move |ev| roast_date.set(event_target_value(&ev))
                        />
                    </div>
                    <div class="field">
                        <label for="bean-roast-level">"배전도"</label>
                        <select
                            id="bean-roast-level"
                            on:change=move |ev| roast_level.set(event_target_value(&ev))
                        >
                            <option value="">"선택 안 함"</option>
                            {RoastLevel::all()
                                .into_iter()
                                .map(|rl| {
                                    view! {
                                        <option
                                            value=rl.as_str()
                                            prop:selected=move || roast_level.get() == rl.as_str()
                                        >
                                            {rl.label_ko()}
                                        </option>
                                    }
                                })
                                .collect_view()}
                        </select>
                    </div>
                </div>

                <div class="field">
                    <label for="bean-memo">"메모"</label>
                    <input
                        id="bean-memo"
                        type="text"
                        placeholder="가공 방식, 권장 디개싱 기간, 기본 향미 노트 등..."
                        prop:value=move || memo.get()
                        on:input=move |ev| memo.set(event_target_value(&ev))
                    />
                </div>

                <div class="row" style="justify-content: flex-end;">
                    <button type="submit" class="btn btn-primary" disabled=move || saving.get()>
                        {move || if saving.get() { "저장 중..." } else if editing_id.get().is_some() { "원두 수정 저장" } else { "+ 원두 추가" }}
                    </button>
                </div>
            </form>

            {move || {
                let items = beans.get();
                if items.is_empty() {
                    view! {
                        <div class="empty-state">
                            <p>"등록된 원두가 없습니다. 원두를 등록하면 커핑 노트 작성 시 바로 불러올 수 있습니다."</p>
                        </div>
                    }.into_any()
                } else {
                    view! {
                        <div class="card-grid">
                            {items
                                .into_iter()
                                .map(|bean| {
                                    let edit_bean = bean.clone();
                                    let del_id = bean.id;
                                    let del_name = bean.name.clone();
                                    view! {
                                        <article class="card stack" style="gap: 0.65rem;">
                                            <h3 class="card-title">{bean.name}</h3>
                                            <div class="metric-strip">
                                                {bean.roastery.map(|r| view! { <span class="metric-chip">{r}</span> })}
                                                {bean.roast_date.map(|d| view! { <span class="metric-chip positive">{format!("로스팅 {d}")}</span> })}
                                                {bean.roast_level.map(|rl| view! { <span class="metric-chip">{rl.label_ko()}</span> })}
                                            </div>
                                            {bean.memo.map(|m| view! { <p class="card-meta" style="margin: 0;">{m}</p> })}
                                            <div class="row" style="margin-block-start: auto;">
                                                <button
                                                    type="button"
                                                    class="btn btn-sm"
                                                    on:click=move |_| {
                                                        editing_id.set(Some(edit_bean.id));
                                                        name.set(edit_bean.name.clone());
                                                        roastery.set(edit_bean.roastery.clone().unwrap_or_default());
                                                        roast_date.set(edit_bean.roast_date.clone().unwrap_or_default());
                                                        roast_level.set(edit_bean.roast_level.map(|r| r.as_str().to_string()).unwrap_or_default());
                                                        memo.set(edit_bean.memo.clone().unwrap_or_default());
                                                    }
                                                >
                                                    "수정"
                                                </button>
                                                <button
                                                    type="button"
                                                    class="btn btn-sm btn-danger"
                                                    on:click=move |_| {
                                                        delete_target.set(Some(del_id));
                                                        set_confirm_title.set("원두 삭제".to_string());
                                                        set_confirm_message.set(format!("'{del_name}' 원두를 삭제하시겠습니까?"));
                                                        set_confirm_open.set(true);
                                                    }
                                                >
                                                    "삭제"
                                                </button>
                                            </div>
                                        </article>
                                    }
                                })
                                .collect_view()}
                        </div>
                    }.into_any()
                }
            }}

            <ConfirmDialog
                open=confirm_open
                title=confirm_title
                message=confirm_message
                confirm_label="삭제"
                on_confirm=on_confirm_delete
                on_cancel=on_cancel_delete
            />
        </div>
    }
}

fn non_empty(raw: String) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}
