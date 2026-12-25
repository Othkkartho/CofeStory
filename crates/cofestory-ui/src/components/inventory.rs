use chrono::NaiveDate;
use cofestory_core::{
    Bean, CreateBeanRequest, CreateEquipmentRequest, DripperShape, EquipmentItem, EquipmentKind,
    FilterShape, RoastLevel, UpdateBeanRequest, UpdateEquipmentRequest,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BeanListFilter {
    Active,
    Archived,
    All,
}

/// Returns today's calendar date in the user's local timezone (wasm32) or UTC (native tests).
pub(crate) fn today_local_date() -> NaiveDate {
    #[cfg(target_arch = "wasm32")]
    {
        let now = js_sys::Date::new_0();
        let y = now.get_full_year() as i32;
        let m = now.get_month() + 1;
        let d = now.get_date();
        NaiveDate::from_ymd_opt(y, m, d).unwrap_or_else(|| chrono::Utc::now().date_naive())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        chrono::Utc::now().date_naive()
    }
}

pub(crate) fn format_roast_elapsed(days: i64) -> String {
    if days == 0 {
        "오늘 로스팅".to_string()
    } else if days > 0 {
        format!("로스팅 후 {days}일 경과")
    } else {
        format!("로스팅 D{days}")
    }
}

fn format_degassing_status(days_until: i64) -> String {
    if days_until > 0 {
        format!("디게싱 D-{days_until}")
    } else if days_until == 0 {
        "오늘 디게싱 권장".to_string()
    } else {
        "디게싱 완료".to_string()
    }
}

fn safe_external_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.starts_with("https://") || trimmed.starts_with("http://") {
        Some(trimmed.to_string())
    } else {
        None
    }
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
                    <p>"드리퍼·필터 형태 호환 정보와 원두 디게싱·아카이빙·상세 산지 정보를 깔끔하게 관리합니다."</p>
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
                    {move || {
                        let active = beans.get().iter().filter(|b| !b.is_archived).count();
                        format!("원두 관리 ({active})")
                    }}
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
    let form_ref = NodeRef::<leptos::html::Form>::new();
    let filter_kind = RwSignal::new(Option::<EquipmentKind>::None);
    let editing_id = RwSignal::new(Option::<Uuid>::None);
    let kind = RwSignal::new(EquipmentKind::Dripper);
    let name = RwSignal::new(String::new());
    let is_switch = RwSignal::new(false);
    let dripper_shape = RwSignal::new(String::new());
    let filter_shape = RwSignal::new(String::new());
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
        dripper_shape.set(String::new());
        filter_shape.set(String::new());
        memo.set(String::new());
        #[cfg(target_arch = "wasm32")]
        if let Some(form) = form_ref.get_untracked() {
            form.reset();
        }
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
        let d_shape = if k == EquipmentKind::Dripper {
            dripper_shape
                .get_untracked()
                .trim()
                .parse::<DripperShape>()
                .ok()
        } else {
            None
        };
        let f_shape = if k == EquipmentKind::Filter {
            filter_shape
                .get_untracked()
                .trim()
                .parse::<FilterShape>()
                .ok()
        } else {
            None
        };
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
                        dripper_shape: d_shape,
                        filter_shape: f_shape,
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
                            dripper_shape: d_shape,
                            filter_shape: f_shape,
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
            <form node_ref=form_ref class="card stack" on:submit=handle_submit>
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

                <div class="form-grid-2">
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
                    <Show when=move || kind.get() == EquipmentKind::Dripper>
                        <div class="field">
                            <label for="eq-dripper-shape">"드리퍼 타입 (선택)"</label>
                            <select
                                id="eq-dripper-shape"
                                on:change=move |ev| dripper_shape.set(event_target_value(&ev))
                            >
                                <option value="" prop:selected=move || dripper_shape.get().is_empty()>"선택 안 함"</option>
                                {DripperShape::all()
                                    .into_iter()
                                    .map(|s| {
                                        view! {
                                            <option value=s.as_str() prop:selected=move || dripper_shape.get() == s.as_str()>
                                                {s.label_ko()}
                                            </option>
                                        }
                                    })
                                    .collect_view()}
                            </select>
                        </div>
                    </Show>
                    <Show when=move || kind.get() == EquipmentKind::Filter>
                        <div class="field">
                            <label for="eq-filter-shape">"필터 타입 (선택)"</label>
                            <select
                                id="eq-filter-shape"
                                on:change=move |ev| filter_shape.set(event_target_value(&ev))
                            >
                                <option value="" prop:selected=move || filter_shape.get().is_empty()>"선택 안 함"</option>
                                {FilterShape::all()
                                    .into_iter()
                                    .map(|s| {
                                        view! {
                                            <option value=s.as_str() prop:selected=move || filter_shape.get() == s.as_str()>
                                                {s.label_ko()}
                                            </option>
                                        }
                                    })
                                    .collect_view()}
                            </select>
                        </div>
                    </Show>
                    <div class=move || if kind.get() == EquipmentKind::Grinder { "field field-full" } else { "field" }>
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
                            class="checkbox-custom"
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
                                            <div class="metric-strip">
                                                <span class="metric-chip">{item.kind.label_ko()}</span>
                                                {item.dripper_shape.map(|s| view! {
                                                    <span class="metric-chip positive">{s.short_label_ko()}</span>
                                                })}
                                                {item.filter_shape.map(|s| view! {
                                                    <span class="metric-chip positive">{s.label_ko()}</span>
                                                })}
                                                {item.is_switch.then(|| view! {
                                                    <span class="metric-chip warn">"스위치"</span>
                                                })}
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
                                                        dripper_shape.set(edit_item.dripper_shape.map(|s| s.as_str().to_string()).unwrap_or_default());
                                                        filter_shape.set(edit_item.filter_shape.map(|s| s.as_str().to_string()).unwrap_or_default());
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
    let bean_form_ref = NodeRef::<leptos::html::Form>::new();
    let list_filter = RwSignal::new(BeanListFilter::Active);
    let editing_id = RwSignal::new(Option::<Uuid>::None);
    let name = RwSignal::new(String::new());
    let roastery = RwSignal::new(String::new());
    let roast_date = RwSignal::new(String::new());
    let recommended_degassing_date = RwSignal::new(String::new());
    let roast_level = RwSignal::new(String::new());
    let flavor_notes = RwSignal::new(String::new());
    let memo = RwSignal::new(String::new());
    let acidity = RwSignal::new(Option::<f64>::None);
    let body = RwSignal::new(Option::<f64>::None);
    let fermentation = RwSignal::new(Option::<f64>::None);
    let is_archived = RwSignal::new(false);
    let image_data_url = RwSignal::new(Option::<String>::None);
    let purchase_url = RwSignal::new(String::new());
    let region = RwSignal::new(String::new());
    let farm = RwSignal::new(String::new());
    let washing_station = RwSignal::new(String::new());
    let producer = RwSignal::new(String::new());
    let altitude = RwSignal::new(String::new());
    let saving = RwSignal::new(false);

    // Detail & full-size image lightbox dialog state
    let detail_bean = RwSignal::new(Option::<Bean>::None);
    let detail_dialog_ref = NodeRef::<leptos::html::Dialog>::new();
    let lightbox_img = RwSignal::new(Option::<(String, String)>::None);
    let lightbox_dialog_ref = NodeRef::<leptos::html::Dialog>::new();

    let (confirm_open, set_confirm_open) = signal(false);
    let (confirm_title, set_confirm_title) = signal(String::new());
    let (confirm_message, set_confirm_message) = signal(String::new());
    let delete_target = RwSignal::new(Option::<Uuid>::None);

    let reset_form = move || {
        editing_id.set(None);
        name.set(String::new());
        roastery.set(String::new());
        roast_date.set(String::new());
        recommended_degassing_date.set(String::new());
        roast_level.set(String::new());
        flavor_notes.set(String::new());
        memo.set(String::new());
        acidity.set(None);
        body.set(None);
        fermentation.set(None);
        is_archived.set(false);
        image_data_url.set(None);
        purchase_url.set(String::new());
        region.set(String::new());
        farm.set(String::new());
        washing_station.set(String::new());
        producer.set(String::new());
        altitude.set(String::new());
        #[cfg(target_arch = "wasm32")]
        if let Some(form) = bean_form_ref.get_untracked() {
            form.reset();
        }
    };

    let open_detail = move |bean: Bean| {
        detail_bean.set(Some(bean));
        if let Some(el) = detail_dialog_ref.get() {
            #[cfg(target_arch = "wasm32")]
            {
                let dialog: &web_sys::HtmlDialogElement = &el;
                if !dialog.open() {
                    let _ = dialog.show_modal();
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = el;
            }
        }
    };

    let close_detail = move || {
        if let Some(el) = detail_dialog_ref.get() {
            #[cfg(target_arch = "wasm32")]
            {
                let dialog: &web_sys::HtmlDialogElement = &el;
                if dialog.open() {
                    dialog.close();
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = el;
            }
        }
        detail_bean.set(None);
    };

    let open_lightbox = move |src: String, alt: String| {
        lightbox_img.set(Some((src, alt)));
        if let Some(el) = lightbox_dialog_ref.get() {
            #[cfg(target_arch = "wasm32")]
            {
                let dialog: &web_sys::HtmlDialogElement = &el;
                if !dialog.open() {
                    let _ = dialog.show_modal();
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = el;
            }
        }
    };

    let close_lightbox = move || {
        if let Some(el) = lightbox_dialog_ref.get() {
            #[cfg(target_arch = "wasm32")]
            {
                let dialog: &web_sys::HtmlDialogElement = &el;
                if dialog.open() {
                    dialog.close();
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = el;
            }
        }
        lightbox_img.set(None);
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
        let req_roastery = non_empty(roastery.get_untracked());
        let req_roast_date = non_empty(roast_date.get_untracked());
        let req_degas_date = non_empty(recommended_degassing_date.get_untracked());
        let req_level = roast_level
            .get_untracked()
            .trim()
            .parse::<RoastLevel>()
            .ok();
        let req_flavor = non_empty(flavor_notes.get_untracked());
        let req_memo = non_empty(memo.get_untracked());
        let req_acidity = acidity.get_untracked();
        let req_body = body.get_untracked();
        let req_fermentation = fermentation.get_untracked();
        let req_archived = is_archived.get_untracked();
        let req_image = image_data_url.get_untracked().and_then(non_empty);
        let req_url = non_empty(purchase_url.get_untracked());
        let req_region = non_empty(region.get_untracked());
        let req_farm = non_empty(farm.get_untracked());
        let req_station = non_empty(washing_station.get_untracked());
        let req_producer = non_empty(producer.get_untracked());
        let req_altitude = non_empty(altitude.get_untracked());
        let target = editing_id.get_untracked();
        let client = api.get_untracked();

        saving.set(true);
        leptos::task::spawn_local(async move {
            let res = match target {
                None => client
                    .create_bean(&CreateBeanRequest {
                        name: name_val,
                        roastery: req_roastery,
                        roast_date: req_roast_date,
                        roast_level: req_level,
                        flavor_notes: req_flavor,
                        memo: req_memo,
                        acidity: req_acidity,
                        body: req_body,
                        fermentation: req_fermentation,
                        recommended_degassing_date: req_degas_date,
                        is_archived: req_archived,
                        image_data_url: req_image,
                        purchase_url: req_url,
                        region: req_region,
                        farm: req_farm,
                        washing_station: req_station,
                        producer: req_producer,
                        altitude: req_altitude,
                    })
                    .await
                    .map(|_| "원두를 등록했습니다."),
                Some(id) => client
                    .update_bean(
                        id,
                        &UpdateBeanRequest {
                            name: name_val,
                            roastery: req_roastery,
                            roast_date: req_roast_date,
                            roast_level: req_level,
                            flavor_notes: req_flavor,
                            memo: req_memo,
                            acidity: req_acidity,
                            body: req_body,
                            fermentation: req_fermentation,
                            recommended_degassing_date: req_degas_date,
                            is_archived: req_archived,
                            image_data_url: req_image,
                            purchase_url: req_url,
                            region: req_region,
                            farm: req_farm,
                            washing_station: req_station,
                            producer: req_producer,
                            altitude: req_altitude,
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

    let handle_paste = move |clip: web_sys::ClipboardEvent| {
        #[cfg(target_arch = "wasm32")]
        {
            if let Some(data) = clip.clipboard_data() {
                let items = data.items();
                for i in 0..items.length() {
                    if let Some(item) = items.get(i) {
                        let mime = item.type_();
                        if mime.starts_with("image/")
                            && let Ok(Some(file)) = item.get_as_file()
                        {
                            clip.prevent_default();
                            read_image_file(file, image_data_url, on_notify);
                            return;
                        }
                    }
                }
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = clip;
    };

    let handle_file_pick = move |ev: leptos::ev::Event| {
        #[cfg(target_arch = "wasm32")]
        {
            use wasm_bindgen::JsCast;
            if let Some(target) = ev.target()
                && let Ok(input) = target.dyn_into::<web_sys::HtmlInputElement>()
                && let Some(files) = input.files()
                && let Some(file) = files.get(0)
            {
                read_image_file(file, image_data_url, on_notify);
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = ev;
    };

    let filtered_beans = Memo::new(move |_| {
        let f = list_filter.get();
        beans
            .get()
            .into_iter()
            .filter(|b| match f {
                BeanListFilter::Active => !b.is_archived,
                BeanListFilter::Archived => b.is_archived,
                BeanListFilter::All => true,
            })
            .collect::<Vec<_>>()
    });

    let counts = Memo::new(move |_| {
        let all = beans.get();
        let active = all.iter().filter(|b| !b.is_archived).count();
        let archived = all.len() - active;
        (active, archived, all.len())
    });

    view! {
        <div class="stack">
            <form node_ref=bean_form_ref class="card stack" on:submit=handle_submit>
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

                <div class="form-grid-2">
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
                        <label for="bean-degassing-date">"권장 디게싱 날짜 (선택)"</label>
                        <input
                            id="bean-degassing-date"
                            type="date"
                            prop:value=move || recommended_degassing_date.get()
                            on:input=move |ev| recommended_degassing_date.set(event_target_value(&ev))
                        />
                    </div>
                    <div class="field">
                        <label for="bean-roast-level">"배전도"</label>
                        <select
                            id="bean-roast-level"
                            on:change=move |ev| roast_level.set(event_target_value(&ev))
                        >
                            <option value="" prop:selected=move || roast_level.get().is_empty()>"선택 안 함"</option>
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
                    <div class="field">
                        <label for="bean-flavor">"향미 (Flavor Notes)"</label>
                        <input
                            id="bean-flavor"
                            type="text"
                            placeholder="예: 자스민, 복숭아, 베르가못"
                            prop:value=move || flavor_notes.get()
                            on:input=move |ev| flavor_notes.set(event_target_value(&ev))
                        />
                    </div>
                </div>

                <details class="detail-disclosure">
                    <summary>"상세 정보 추가 (메모 · 로스터 지표 · 산지 · 링크 · 이미지 — 선택)"</summary>
                    <div class="detail-disclosure-body stack">
                        <div class="field">
                            <label for="bean-memo">"메모"</label>
                            <input
                                id="bean-memo"
                                type="text"
                                placeholder="가공 방식, 추출 팁, 보관 상태 등..."
                                prop:value=move || memo.get()
                                on:input=move |ev| memo.set(event_target_value(&ev))
                            />
                        </div>

                        <div class="form-grid-3">
                            <SphereRatingInput label="산미 (Acidity)" value=acidity />
                            <SphereRatingInput label="무게감 / 바디감 (Body)" value=body />
                            <SphereRatingInput label="발효도 (Fermentation)" value=fermentation />
                        </div>

                        <div class="form-grid-3">
                            <div class="field">
                                <label for="bean-region">"지역 (Region)"</label>
                                <input
                                    id="bean-region"
                                    type="text"
                                    placeholder="예: Gedeb, Yirgacheffe"
                                    prop:value=move || region.get()
                                    on:input=move |ev| region.set(event_target_value(&ev))
                                />
                            </div>
                            <div class="field">
                                <label for="bean-farm">"농장 (Farm)"</label>
                                <input
                                    id="bean-farm"
                                    type="text"
                                    placeholder="예: Finca La Palma"
                                    prop:value=move || farm.get()
                                    on:input=move |ev| farm.set(event_target_value(&ev))
                                />
                            </div>
                            <div class="field">
                                <label for="bean-station">"워싱스테이션"</label>
                                <input
                                    id="bean-station"
                                    type="text"
                                    placeholder="예: Worka Sakaro"
                                    prop:value=move || washing_station.get()
                                    on:input=move |ev| washing_station.set(event_target_value(&ev))
                                />
                            </div>
                            <div class="field">
                                <label for="bean-producer">"프로듀서"</label>
                                <input
                                    id="bean-producer"
                                    type="text"
                                    placeholder="예: 생산자 이름"
                                    prop:value=move || producer.get()
                                    on:input=move |ev| producer.set(event_target_value(&ev))
                                />
                            </div>
                            <div class="field">
                                <label for="bean-altitude">"고도 (Altitude)"</label>
                                <input
                                    id="bean-altitude"
                                    type="text"
                                    placeholder="예: 1,950 - 2,100m"
                                    prop:value=move || altitude.get()
                                    on:input=move |ev| altitude.set(event_target_value(&ev))
                                />
                            </div>
                            <div class="field">
                                <label for="bean-url">"링크 (URL)"</label>
                                <input
                                    id="bean-url"
                                    type="url"
                                    placeholder="https://..."
                                    prop:value=move || purchase_url.get()
                                    on:input=move |ev| purchase_url.set(event_target_value(&ev))
                                />
                            </div>
                        </div>

                        <div class="field">
                            <label>"원두 이미지 (클립보드 붙여넣기 / 파일 선택)"</label>
                            <div
                                class="paste-zone"
                                tabindex="0"
                                role="region"
                                aria-label="이미지 붙여넣기 영역"
                                on:paste=handle_paste
                            >
                                <Show
                                    when=move || image_data_url.get().is_some()
                                    fallback=move || view! {
                                        <div class="paste-zone-empty">
                                            <p>"이 영역을 클릭하고 Ctrl+V로 클립보드 이미지를 붙여넣거나 파일을 선택하세요."</p>
                                            <label class="btn btn-sm">
                                                "이미지 파일 선택"
                                                <input
                                                    type="file"
                                                    accept="image/*"
                                                    class="visually-hidden"
                                                    on:change=handle_file_pick
                                                />
                                            </label>
                                        </div>
                                    }
                                >
                                    <div class="paste-zone-preview">
                                        <button
                                            type="button"
                                            class="paste-thumb-btn"
                                            aria-label="이미지 크게 보기"
                                            on:click=move |_| {
                                                if let Some(src) = image_data_url.get_untracked() {
                                                    let alt = {
                                                        let n = name.get_untracked();
                                                        if n.trim().is_empty() { "원두 이미지".to_string() } else { n }
                                                    };
                                                    open_lightbox(src, alt);
                                                }
                                            }
                                        >
                                            <img
                                                class="paste-thumb"
                                                src=move || image_data_url.get().unwrap_or_default()
                                                alt="원두 이미지 미리보기"
                                            />
                                        </button>
                                        <div class="row">
                                            <button
                                                type="button"
                                                class="btn btn-sm"
                                                on:click=move |_| {
                                                    if let Some(src) = image_data_url.get_untracked() {
                                                        let alt = {
                                                            let n = name.get_untracked();
                                                            if n.trim().is_empty() { "원두 이미지".to_string() } else { n }
                                                        };
                                                        open_lightbox(src, alt);
                                                    }
                                                }
                                            >
                                                "크게 보기"
                                            </button>
                                            <label class="btn btn-sm">
                                                "이미지 변경"
                                                <input
                                                    type="file"
                                                    accept="image/*"
                                                    class="visually-hidden"
                                                    on:change=handle_file_pick
                                                />
                                            </label>
                                            <button
                                                type="button"
                                                class="btn btn-sm btn-danger"
                                                on:click=move |_| image_data_url.set(None)
                                            >
                                                "이미지 삭제"
                                            </button>
                                        </div>
                                    </div>
                                </Show>
                            </div>
                        </div>
                    </div>
                </details>

                <div class="row-between">
                    <label class="checkbox-inline" for="bean-archived">
                        <input
                            id="bean-archived"
                            type="checkbox"
                            class="checkbox-custom"
                            prop:checked=move || is_archived.get()
                            on:change=move |ev| is_archived.set(event_target_checked(&ev))
                        />
                        <span>"다 마심 (아카이빙 · 커핑 노트 원두 선택 목록에서 숨김)"</span>
                    </label>
                    <button type="submit" class="btn btn-primary" disabled=move || saving.get()>
                        {move || if saving.get() { "저장 중..." } else if editing_id.get().is_some() { "원두 수정 저장" } else { "+ 원두 추가" }}
                    </button>
                </div>
            </form>

            <div class="row">
                <button
                    type="button"
                    class=move || if list_filter.get() == BeanListFilter::Active { "chip-btn active" } else { "chip-btn" }
                    on:click=move |_| list_filter.set(BeanListFilter::Active)
                >
                    {move || format!("보유 중 ({})", counts.get().0)}
                </button>
                <button
                    type="button"
                    class=move || if list_filter.get() == BeanListFilter::Archived { "chip-btn active" } else { "chip-btn" }
                    on:click=move |_| list_filter.set(BeanListFilter::Archived)
                >
                    {move || format!("아카이브 ({})", counts.get().1)}
                </button>
                <button
                    type="button"
                    class=move || if list_filter.get() == BeanListFilter::All { "chip-btn active" } else { "chip-btn" }
                    on:click=move |_| list_filter.set(BeanListFilter::All)
                >
                    {move || format!("전체 ({})", counts.get().2)}
                </button>
            </div>

            {move || {
                let items = filtered_beans.get();
                let today = today_local_date();
                if items.is_empty() {
                    view! {
                        <div class="empty-state">
                            <p>{match list_filter.get() {
                                BeanListFilter::Active => "보유 중인 원두가 없습니다. 새 원두를 추가하면 커핑 노트에서 선택할 수 있습니다.",
                                BeanListFilter::Archived => "아카이빙된(다 마신) 원두가 없습니다.",
                                BeanListFilter::All => "등록된 원두가 없습니다.",
                            }}</p>
                        </div>
                    }.into_any()
                } else {
                    view! {
                        <div class="card-grid">
                            {items
                                .into_iter()
                                .map(|bean| {
                                    let detail_target = bean.clone();
                                    let edit_bean = bean.clone();
                                    let toggle_bean = bean.clone();
                                    let del_id = bean.id;
                                    let del_name = bean.name.clone();
                                    let archive_chk_id = format!("bean-done-{}", bean.id);
                                    let elapsed_label = bean.days_since_roast(today).map(format_roast_elapsed);
                                    let degas_label = bean.days_until_degassing(today).map(format_degassing_status);
                                    view! {
                                        <article class=if bean.is_archived { "card stack bean-card-archived" } else { "card stack" } style="gap: 0.65rem;">
                                            <div class="row-between">
                                                <h3 class="card-title">{bean.name}</h3>
                                                {bean.is_archived.then(|| view! {
                                                    <span class="metric-chip warn">"아카이브"</span>
                                                })}
                                            </div>
                                            <div class="metric-strip">
                                                {bean.roastery.map(|r| view! { <span class="metric-chip">{r}</span> })}
                                                {bean.roast_date.map(|d| view! { <span class="metric-chip">{format!("로스팅 {d}")}</span> })}
                                                {elapsed_label.map(|el| view! { <span class="metric-chip positive">{el}</span> })}
                                                {bean.roast_level.map(|rl| view! { <span class="metric-chip">{rl.label_ko()}</span> })}
                                                {bean.recommended_degassing_date.zip(degas_label).map(|(dd, dl)| view! {
                                                    <span class="metric-chip warn">{format!("{dl} ({dd})")}</span>
                                                })}
                                            </div>
                                            {bean.flavor_notes.map(|fl| view! {
                                                <p class="card-meta" style="margin: 0;"><strong>"향미: "</strong>{fl}</p>
                                            })}

                                            <label class="checkbox-inline" for=archive_chk_id.clone() style="margin-block-start: auto;">
                                                <input
                                                    id=archive_chk_id.clone()
                                                    type="checkbox"
                                                    class="checkbox-custom"
                                                    prop:checked=bean.is_archived
                                                    on:change=move |ev| {
                                                        let checked = event_target_checked(&ev);
                                                        let client = api.get_untracked();
                                                        let id = toggle_bean.id;
                                                        let req = toggle_bean.to_update_request(checked);
                                                        leptos::task::spawn_local(async move {
                                                            match client.update_bean(id, &req).await {
                                                                Ok(_) => {
                                                                    let msg = if checked {
                                                                        "원두를 아카이브(다 마심)로 이동했습니다."
                                                                    } else {
                                                                        "원두를 보유 중으로 복원했습니다."
                                                                    };
                                                                    on_notify.run((msg.to_string(), false));
                                                                    on_reload.run(());
                                                                }
                                                                Err(err) => on_notify.run((err, true)),
                                                            }
                                                        });
                                                    }
                                                />
                                                <span>"다 마심 (아카이빙)"</span>
                                            </label>

                                            <div class="row">
                                                <button
                                                    type="button"
                                                    class="btn btn-primary btn-sm"
                                                    on:click=move |_| open_detail(detail_target.clone())
                                                >
                                                    "자세히 보기"
                                                </button>
                                                <button
                                                    type="button"
                                                    class="btn btn-sm"
                                                    on:click=move |_| {
                                                        editing_id.set(Some(edit_bean.id));
                                                        name.set(edit_bean.name.clone());
                                                        roastery.set(edit_bean.roastery.clone().unwrap_or_default());
                                                        roast_date.set(edit_bean.roast_date.clone().unwrap_or_default());
                                                        recommended_degassing_date.set(edit_bean.recommended_degassing_date.clone().unwrap_or_default());
                                                        roast_level.set(edit_bean.roast_level.map(|r| r.as_str().to_string()).unwrap_or_default());
                                                        flavor_notes.set(edit_bean.flavor_notes.clone().unwrap_or_default());
                                                        memo.set(edit_bean.memo.clone().unwrap_or_default());
                                                        acidity.set(edit_bean.acidity);
                                                        body.set(edit_bean.body);
                                                        fermentation.set(edit_bean.fermentation);
                                                        is_archived.set(edit_bean.is_archived);
                                                        image_data_url.set(edit_bean.image_data_url.clone());
                                                        purchase_url.set(edit_bean.purchase_url.clone().unwrap_or_default());
                                                        region.set(edit_bean.region.clone().unwrap_or_default());
                                                        farm.set(edit_bean.farm.clone().unwrap_or_default());
                                                        washing_station.set(edit_bean.washing_station.clone().unwrap_or_default());
                                                        producer.set(edit_bean.producer.clone().unwrap_or_default());
                                                        altitude.set(edit_bean.altitude.clone().unwrap_or_default());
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

            <dialog
                node_ref=detail_dialog_ref
                class="confirm-dialog bean-detail-dialog"
                aria-labelledby="bean-detail-title"
                on:close=move |_| detail_bean.set(None)
            >
                {move || detail_bean.get().map(|bean| {
                    let today = today_local_date();
                    let elapsed = bean.days_since_roast(today).map(format_roast_elapsed);
                    let degas = bean.days_until_degassing(today).map(format_degassing_status);
                    let has_origin = bean.region.is_some()
                        || bean.farm.is_some()
                        || bean.washing_station.is_some()
                        || bean.producer.is_some()
                        || bean.altitude.is_some();
                    let has_sensory = bean.acidity.is_some()
                        || bean.body.is_some()
                        || bean.fermentation.is_some();
                    let safe_url = bean.purchase_url.as_deref().and_then(safe_external_url);
                    let has_any_detail = bean.has_detail_info();
                    view! {
                        <div class="row-between">
                            <h1 id="bean-detail-title">{bean.name.clone()}</h1>
                            <button type="button" class="btn btn-sm" on:click=move |_| close_detail()>
                                "닫기"
                            </button>
                        </div>

                        {bean.image_data_url.map(|src| {
                            let src_click = src.clone();
                            let src_btn = src.clone();
                            let alt_click = bean.name.clone();
                            let alt_btn = bean.name.clone();
                            view! {
                                <div class="bean-detail-image-wrap">
                                    <button
                                        type="button"
                                        class="bean-detail-image-btn"
                                        aria-label="원본 크기로 크게 보기"
                                        on:click=move |_| open_lightbox(src_click.clone(), alt_click.clone())
                                    >
                                        <img class="bean-detail-image" src=src alt=bean.name.clone() />
                                    </button>
                                    <div class="row-between">
                                        <span class="hint">"이미지를 클릭하면 원본 크기로 크게 볼 수 있습니다."</span>
                                        <button
                                            type="button"
                                            class="btn btn-sm"
                                            on:click=move |_| open_lightbox(src_btn.clone(), alt_btn.clone())
                                        >
                                            "크게 보기"
                                        </button>
                                    </div>
                                </div>
                            }
                        })}

                        <div class="metric-strip">
                            {bean.roastery.map(|r| view! { <span class="metric-chip">{r}</span> })}
                            {bean.roast_date.map(|d| view! { <span class="metric-chip">{format!("로스팅 {d}")}</span> })}
                            {elapsed.map(|el| view! { <span class="metric-chip positive">{el}</span> })}
                            {bean.roast_level.map(|rl| view! { <span class="metric-chip">{rl.label_ko()}</span> })}
                            {bean.recommended_degassing_date.zip(degas).map(|(dd, dl)| view! {
                                <span class="metric-chip warn">{format!("{dl} ({dd})")}</span>
                            })}
                        </div>

                        {bean.flavor_notes.map(|fl| view! {
                            <p style="margin: 0;"><strong>"향미: "</strong>{fl}</p>
                        })}
                        {bean.memo.map(|m| view! {
                            <p style="margin: 0;"><strong>"메모: "</strong>{m}</p>
                        })}

                        {has_sensory.then(|| view! {
                            <div class="sub-panel stack" style="gap: 0.55rem;">
                                <strong>"로스터 제시 지표 (5단계)"</strong>
                                {bean.acidity.map(|v| view! { <RatingBar label="산미" value=v /> })}
                                {bean.body.map(|v| view! { <RatingBar label="무게감 / 바디감" value=v /> })}
                                {bean.fermentation.map(|v| view! { <RatingBar label="발효도" value=v /> })}
                            </div>
                        })}

                        {has_origin.then(|| view! {
                            <dl class="detail-dl">
                                {bean.region.map(|v| view! { <div><dt>"지역"</dt><dd>{v}</dd></div> })}
                                {bean.farm.map(|v| view! { <div><dt>"농장"</dt><dd>{v}</dd></div> })}
                                {bean.washing_station.map(|v| view! { <div><dt>"워싱스테이션"</dt><dd>{v}</dd></div> })}
                                {bean.producer.map(|v| view! { <div><dt>"프로듀서"</dt><dd>{v}</dd></div> })}
                                {bean.altitude.map(|v| view! { <div><dt>"고도"</dt><dd>{v}</dd></div> })}
                            </dl>
                        })}

                        {safe_url.map(|href| view! {
                            <div>
                                <a class="btn btn-sm" href=href target="_blank" rel="noreferrer">
                                    "원두 링크 열기 ↗"
                                </a>
                            </div>
                        })}

                        {(!has_any_detail).then(|| view! {
                            <p class="hint" style="margin: 0;">"추가 상세 정보가 없습니다. '수정' 버튼을 눌러 이미지, 산지, 로스터 지표를 등록할 수 있습니다."</p>
                        })}
                    }
                })}
            </dialog>

            <dialog
                node_ref=lightbox_dialog_ref
                class="confirm-dialog image-lightbox-dialog"
                aria-label="원두 이미지 원본 보기"
                on:click=move |ev| {
                    #[cfg(target_arch = "wasm32")]
                    {
                        use wasm_bindgen::JsCast;
                        if let Some(target) = ev.target()
                            && let Some(dlg) = lightbox_dialog_ref.get()
                        {
                            let dlg_el: &web_sys::Element = dlg.as_ref();
                            if target.dyn_ref::<web_sys::Element>() == Some(dlg_el) {
                                close_lightbox();
                            }
                        }
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    let _ = ev;
                }
                on:close=move |_| lightbox_img.set(None)
            >
                {move || lightbox_img.get().map(|(src, alt)| view! {
                    <div class="row-between">
                        <h2 class="card-title" style="margin: 0;">{alt.clone()}</h2>
                        <button type="button" class="btn btn-sm" on:click=move |_| close_lightbox()>
                            "닫기"
                        </button>
                    </div>
                    <div class="lightbox-body">
                        <img class="lightbox-img" src=src alt=alt />
                    </div>
                })}
            </dialog>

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
fn SphereRatingInput(label: &'static str, value: RwSignal<Option<f64>>) -> impl IntoView {
    view! {
        <div class="field">
            <div class="row-between" style="gap: 0.35rem;">
                <label>{label}</label>
                <span class="sphere-readout">
                    {move || match value.get() {
                        Some(v) => format!("{} / 5", format_half_score(v)),
                        None => "미지정".to_string(),
                    }}
                </span>
            </div>
            <div class="sphere-rating" role="group" aria-label=label>
                <div class="sphere-group">
                    {(1u8..=5u8)
                        .map(|i| {
                            let half_val = f64::from(i) - 0.5;
                            let full_val = f64::from(i);
                            let state_class = move || match value.get() {
                                Some(v) if v + 1e-6 >= full_val => "sphere-item full",
                                Some(v) if v + 1e-6 >= half_val => "sphere-item half",
                                _ => "sphere-item empty",
                            };
                            view! {
                                <span class=state_class>
                                    <button
                                        type="button"
                                        class="sphere-half-left"
                                        aria-label=format!("{label} {half_val}점")
                                        title=format!("{half_val}점")
                                        on:click=move |_| {
                                            if value.get_untracked().is_some_and(|v| (v - half_val).abs() < 1e-6) {
                                                value.set(None);
                                            } else {
                                                value.set(Some(half_val));
                                            }
                                        }
                                    ></button>
                                    <button
                                        type="button"
                                        class="sphere-half-right"
                                        aria-label=format!("{label} {full_val}점")
                                        title=format!("{full_val}점")
                                        on:click=move |_| {
                                            if value.get_untracked().is_some_and(|v| (v - full_val).abs() < 1e-6) {
                                                value.set(None);
                                            } else {
                                                value.set(Some(full_val));
                                            }
                                        }
                                    ></button>
                                </span>
                            }
                        })
                        .collect_view()}
                </div>
                <Show when=move || value.get().is_some()>
                    <button
                        type="button"
                        class="sphere-clear-btn"
                        aria-label=format!("{label} 초기화")
                        title="초기화"
                        on:click=move |_| value.set(None)
                    >
                        "×"
                    </button>
                </Show>
            </div>
        </div>
    }
}

#[component]
fn RatingBar(label: &'static str, value: f64) -> impl IntoView {
    let formatted = format_half_score(value);
    view! {
        <div class="rating-bar-row">
            <span class="rating-bar-label">{label}</span>
            <div class="sphere-group sphere-group-readonly" aria-label=format!("{label} {formatted} / 5")>
                {(1u8..=5u8)
                    .map(|i| {
                        let half_val = f64::from(i) - 0.5;
                        let full_val = f64::from(i);
                        let cls = if value + 1e-6 >= full_val {
                            "sphere-item full"
                        } else if value + 1e-6 >= half_val {
                            "sphere-item half"
                        } else {
                            "sphere-item empty"
                        };
                        view! { <span class=cls aria-hidden="true"></span> }
                    })
                    .collect_view()}
            </div>
            <span class="rating-bar-num">{format!("{formatted} / 5")}</span>
        </div>
    }
}

fn format_half_score(value: f64) -> String {
    if (value - value.round()).abs() < 1e-6 {
        format!("{:.0}", value.round())
    } else {
        format!("{value:.1}")
    }
}

#[cfg(target_arch = "wasm32")]
fn read_image_file(
    file: web_sys::File,
    target: RwSignal<Option<String>>,
    on_notify: Callback<(String, bool)>,
) {
    use wasm_bindgen::JsCast;
    use wasm_bindgen::closure::Closure;

    const MAX_BYTES: f64 = 30.0 * 1024.0 * 1024.0;
    if file.size() > MAX_BYTES {
        on_notify.run(("이미지는 30MB 이하만 등록할 수 있습니다.".to_string(), true));
        return;
    }

    let Ok(reader) = web_sys::FileReader::new() else {
        on_notify.run(("이미지 파일을 읽을 수 없습니다.".to_string(), true));
        return;
    };

    let reader_for_cb = reader.clone();
    let onload = Closure::once(Box::new(move |_ev: web_sys::Event| {
        if let Ok(result) = reader_for_cb.result()
            && let Some(data_url) = result.as_string()
        {
            target.set(Some(data_url));
            on_notify.run(("원두 이미지를 추가했습니다.".to_string(), false));
        }
    }) as Box<dyn FnOnce(web_sys::Event)>);

    reader.set_onload(Some(onload.as_ref().unchecked_ref()));
    onload.forget();

    let blob: &web_sys::Blob = file.as_ref();
    if reader.read_as_data_url(blob).is_err() {
        on_notify.run(("이미지를 Data URL로 변환하지 못했습니다.".to_string(), true));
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
