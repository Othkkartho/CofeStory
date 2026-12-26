use cofestory_core::{Roastery, UpdateRoasteryRequest};
use leptos::prelude::*;
use uuid::Uuid;

use crate::api::ApiClient;

/// Searchable roastery combobox backed by persistent DB `roasteries`, supporting
/// selection, auto-creation on bean submit, inline rename, and inline soft delete.
#[component]
pub fn RoasteryComboBox(
    id: &'static str,
    value: RwSignal<String>,
    roasteries: RwSignal<Vec<Roastery>>,
    api: RwSignal<ApiClient>,
    on_reload: Callback<()>,
    on_notify: Callback<(String, bool)>,
    placeholder: &'static str,
) -> impl IntoView {
    let open = RwSignal::new(false);
    let show_all = RwSignal::new(false);
    let highlighted = RwSignal::new(Option::<usize>::None);
    let editing_id = RwSignal::new(Option::<Uuid>::None);
    let editing_name = RwSignal::new(String::new());
    let confirm_delete_id = RwSignal::new(Option::<Uuid>::None);
    let busy = RwSignal::new(false);

    let edit_input_ref = NodeRef::<leptos::html::Input>::new();

    let filtered = Memo::new(move |_| {
        let all = roasteries.get();
        let query = value.get().trim().to_lowercase();
        if show_all.get() || query.is_empty() {
            all
        } else {
            all.into_iter()
                .filter(|r| r.name.to_lowercase().contains(&query))
                .collect()
        }
    });

    let has_exact_match = Memo::new(move |_| {
        let q = value.get().trim().to_lowercase();
        if q.is_empty() {
            return true;
        }
        roasteries
            .get()
            .iter()
            .any(|r| r.name.trim().to_lowercase() == q)
    });

    let close_menu = move || {
        open.set(false);
        show_all.set(false);
        highlighted.set(None);
        editing_id.set(None);
        confirm_delete_id.set(None);
    };

    let select_value = move |val: String| {
        value.set(val);
        close_menu();
    };

    let listbox_id = format!("{id}-listbox");

    view! {
        <div class="combobox">
            <div class="combobox-control">
                <input
                    id=id
                    type="text"
                    role="combobox"
                    class="combobox-input"
                    autocomplete="off"
                    autocapitalize="none"
                    spellcheck="false"
                    aria-autocomplete="list"
                    aria-expanded=move || if open.get() { "true" } else { "false" }
                    aria-controls=listbox_id.clone()
                    placeholder=placeholder
                    prop:value=move || value.get()
                    on:focus=move |_| {
                        show_all.set(true);
                        open.set(true);
                        highlighted.set(None);
                    }
                    on:blur=move |_| {
                        let editing = editing_id.try_get_untracked().flatten().is_some();
                        let confirming = confirm_delete_id.try_get_untracked().flatten().is_some();
                        if !editing && !confirming {
                            let _ = open.try_set(false);
                            let _ = show_all.try_set(false);
                            let _ = highlighted.try_set(None);
                        }
                    }
                    on:input=move |ev| {
                        let next = event_target_value(&ev);
                        value.set(next);
                        show_all.set(false);
                        open.set(true);
                        editing_id.set(None);
                        confirm_delete_id.set(None);
                        highlighted.set(Some(0));
                    }
                    on:keydown=move |ev| {
                        let key = ev.key();
                        let opts = filtered.get_untracked();
                        match key.as_str() {
                            "ArrowDown" => {
                                ev.prevent_default();
                                if !open.get_untracked() {
                                    show_all.set(true);
                                    open.set(true);
                                    highlighted.set(if opts.is_empty() { None } else { Some(0) });
                                } else if !opts.is_empty() {
                                    let next = highlighted
                                        .get_untracked()
                                        .map(|i| (i + 1) % opts.len())
                                        .unwrap_or(0);
                                    highlighted.set(Some(next));
                                }
                            }
                            "ArrowUp" => {
                                ev.prevent_default();
                                if open.get_untracked() && !opts.is_empty() {
                                    let next = highlighted
                                        .get_untracked()
                                        .map(|i| if i == 0 { opts.len() - 1 } else { i - 1 })
                                        .unwrap_or(opts.len() - 1);
                                    highlighted.set(Some(next));
                                }
                            }
                            "Enter" => {
                                if open.get_untracked()
                                    && editing_id.get_untracked().is_none()
                                    && confirm_delete_id.get_untracked().is_none()
                                    && let Some(idx) = highlighted.get_untracked()
                                    && let Some(opt) = opts.get(idx)
                                {
                                    ev.prevent_default();
                                    select_value(opt.name.clone());
                                }
                            }
                            "Escape" if open.get_untracked() => {
                                ev.prevent_default();
                                close_menu();
                            }
                            _ => {}
                        }
                    }
                />
                <Show when=move || !value.get().is_empty()>
                    <button
                        type="button"
                        class="combobox-icon-btn"
                        aria-label="입력 지우기"
                        tabindex="-1"
                        on:mousedown=move |ev| {
                            ev.prevent_default();
                            value.set(String::new());
                            show_all.set(true);
                            open.set(true);
                            highlighted.set(None);
                        }
                    >
                        "×"
                    </button>
                </Show>
                <button
                    type="button"
                    class="combobox-icon-btn"
                    aria-label="목록 열기"
                    tabindex="-1"
                    on:mousedown=move |ev| {
                        ev.prevent_default();
                        let next_open = !open.get_untracked();
                        if next_open {
                            open.set(true);
                            show_all.set(true);
                            highlighted.set(None);
                        } else {
                            close_menu();
                        }
                    }
                >
                    <svg
                        class=move || if open.get() { "combobox-chevron open" } else { "combobox-chevron" }
                        viewBox="0 0 16 16"
                        width="14"
                        height="14"
                        fill="none"
                        stroke="currentColor"
                        stroke-width="2"
                        stroke-linecap="round"
                        stroke-linejoin="round"
                        aria-hidden="true"
                    >
                        <polyline points="4 6 8 10 12 6"></polyline>
                    </svg>
                </button>
            </div>

            <Show when=move || open.get()>
                <div id=listbox_id.clone() class="combobox-menu" role="listbox">
                    {move || {
                        let list = filtered.get();
                        let current = value.get();
                        let trimmed = current.trim().to_string();
                        let exact = has_exact_match.get();

                        if list.is_empty() && trimmed.is_empty() {
                            view! {
                                <div class="combobox-empty">"저장된 로스팅 업체가 없습니다. 업체명을 입력하고 원두를 저장하면 자동 등록됩니다."</div>
                            }.into_any()
                        } else {
                            view! {
                                <>
                                    {list
                                        .into_iter()
                                        .enumerate()
                                        .map(|(idx, r)| {
                                            let rid = r.id;
                                            let rname = r.name.clone();
                                            let rname_select = r.name.clone();
                                            let rname_edit = r.name.clone();
                                            let rname_save_old = r.name.clone();
                                            let rname_del = r.name.clone();
                                            let is_selected = current
                                                .trim()
                                                .eq_ignore_ascii_case(r.name.trim());
                                            let is_hi = move || highlighted.get() == Some(idx);

                                            view! {
                                                {move || {
                                                    if editing_id.get() == Some(rid) {
                                                        let old_for_save = rname_save_old.clone();
                                                        let old_for_enter = rname_save_old.clone();
                                                        let do_save = move |old_name: String| {
                                                            if busy.get_untracked() {
                                                                return;
                                                            }
                                                            let next_name = editing_name.get_untracked().trim().to_string();
                                                            if next_name.is_empty() {
                                                                on_notify.run(("로스팅 업체명을 입력해 주세요.".to_string(), true));
                                                                return;
                                                            }
                                                            let client = api.get_untracked();
                                                            busy.set(true);
                                                            leptos::task::spawn_local(async move {
                                                                let res = client
                                                                    .update_roastery(
                                                                        rid,
                                                                        &UpdateRoasteryRequest { name: next_name.clone() },
                                                                    )
                                                                    .await;
                                                                let _ = busy.try_set(false);
                                                                match res {
                                                                    Ok(updated) => {
                                                                        if value.try_get_untracked().is_some_and(|v| v.trim().eq_ignore_ascii_case(old_name.trim())) {
                                                                            let _ = value.try_set(updated.name.clone());
                                                                        }
                                                                        let _ = editing_id.try_set(None);
                                                                        on_notify.run((format!("로스팅 업체를 '{}'로 수정했습니다.", updated.name), false));
                                                                        on_reload.run(());
                                                                    }
                                                                    Err(err) => on_notify.run((err, true)),
                                                                }
                                                            });
                                                        };
                                                        let do_save_btn = do_save;
                                                        view! {
                                                            <div class="roastery-inline-edit">
                                                                <input
                                                                    node_ref=edit_input_ref
                                                                    type="text"
                                                                    autocomplete="off"
                                                                    aria-label="로스팅 업체명 수정"
                                                                    prop:value=move || editing_name.get()
                                                                    on:input=move |ev| editing_name.set(event_target_value(&ev))
                                                                    on:keydown=move |ev| {
                                                                        match ev.key().as_str() {
                                                                            "Enter" => {
                                                                                ev.prevent_default();
                                                                                do_save(old_for_enter.clone());
                                                                            }
                                                                            "Escape" => {
                                                                                ev.prevent_default();
                                                                                editing_id.set(None);
                                                                            }
                                                                            _ => {}
                                                                        }
                                                                    }
                                                                />
                                                                <button
                                                                    type="button"
                                                                    class="roastery-mini-btn roastery-mini-primary"
                                                                    disabled=move || busy.get()
                                                                    on:mousedown=move |ev| ev.prevent_default()
                                                                    on:click=move |_| do_save_btn(old_for_save.clone())
                                                                >
                                                                    "저장"
                                                                </button>
                                                                <button
                                                                    type="button"
                                                                    class="roastery-mini-btn"
                                                                    on:mousedown=move |ev| ev.prevent_default()
                                                                    on:click=move |_| editing_id.set(None)
                                                                >
                                                                    "취소"
                                                                </button>
                                                            </div>
                                                        }.into_any()
                                                    } else if confirm_delete_id.get() == Some(rid) {
                                                        let del_name = rname_del.clone();
                                                        view! {
                                                            <div class="roastery-row roastery-row-confirm">
                                                                <span class="combobox-option-label">{format!("'{del_name}' 삭제할까요?")}</span>
                                                                <div class="roastery-row-actions">
                                                                    <button
                                                                        type="button"
                                                                        class="roastery-mini-btn roastery-mini-danger"
                                                                        disabled=move || busy.get()
                                                                        on:mousedown=move |ev| ev.prevent_default()
                                                                        on:click=move |_| {
                                                                            if busy.get_untracked() {
                                                                                return;
                                                                            }
                                                                            let client = api.get_untracked();
                                                                            busy.set(true);
                                                                            leptos::task::spawn_local(async move {
                                                                                let res = client.delete_roastery(rid).await;
                                                                                let _ = busy.try_set(false);
                                                                                match res {
                                                                                    Ok(()) => {
                                                                                        let _ = confirm_delete_id.try_set(None);
                                                                                        on_notify.run(("로스팅 업체를 목록에서 삭제했습니다.".to_string(), false));
                                                                                        on_reload.run(());
                                                                                    }
                                                                                    Err(err) => on_notify.run((err, true)),
                                                                                }
                                                                            });
                                                                        }
                                                                    >
                                                                        "삭제 확인"
                                                                    </button>
                                                                    <button
                                                                        type="button"
                                                                        class="roastery-mini-btn"
                                                                        on:mousedown=move |ev| ev.prevent_default()
                                                                        on:click=move |_| confirm_delete_id.set(None)
                                                                    >
                                                                        "취소"
                                                                    </button>
                                                                </div>
                                                            </div>
                                                        }.into_any()
                                                    } else {
                                                        let select_name = rname_select.clone();
                                                        let edit_seed = rname_edit.clone();
                                                        let label_text = rname.clone();
                                                        view! {
                                                            <div
                                                                class=move || {
                                                                    match (is_selected, is_hi()) {
                                                                        (true, true) => "roastery-row selected highlighted",
                                                                        (true, false) => "roastery-row selected",
                                                                        (false, true) => "roastery-row highlighted",
                                                                        (false, false) => "roastery-row",
                                                                    }
                                                                }
                                                                on:mouseenter=move |_| highlighted.set(Some(idx))
                                                            >
                                                                <button
                                                                    type="button"
                                                                    role="option"
                                                                    class="roastery-select-btn"
                                                                    aria-selected=if is_selected { "true" } else { "false" }
                                                                    on:mousedown=move |ev| {
                                                                        ev.prevent_default();
                                                                        select_value(select_name.clone());
                                                                    }
                                                                >
                                                                    <span class="combobox-option-label">{label_text}</span>
                                                                </button>
                                                                <div class="roastery-row-actions">
                                                                    <button
                                                                        type="button"
                                                                        class="roastery-mini-btn"
                                                                        aria-label=format!("{} 수정", r.name)
                                                                        on:mousedown=move |ev| ev.prevent_default()
                                                                        on:click=move |_| {
                                                                            confirm_delete_id.set(None);
                                                                            editing_name.set(edit_seed.clone());
                                                                            editing_id.set(Some(rid));
                                                                            #[cfg(target_arch = "wasm32")]
                                                                            leptos::task::spawn_local(async move {
                                                                                gloo_timers::future::TimeoutFuture::new(0).await;
                                                                                if let Some(el) = edit_input_ref.get_untracked() {
                                                                                    let _ = el.focus();
                                                                                    el.select();
                                                                                }
                                                                            });
                                                                        }
                                                                    >
                                                                        "수정"
                                                                    </button>
                                                                    <button
                                                                        type="button"
                                                                        class="roastery-mini-btn roastery-mini-danger"
                                                                        aria-label=format!("{} 삭제", r.name)
                                                                        on:mousedown=move |ev| ev.prevent_default()
                                                                        on:click=move |_| {
                                                                            editing_id.set(None);
                                                                            confirm_delete_id.set(Some(rid));
                                                                        }
                                                                    >
                                                                        "삭제"
                                                                    </button>
                                                                </div>
                                                            </div>
                                                        }.into_any()
                                                    }
                                                }}
                                            }
                                        })
                                        .collect_view()}
                                    {(!exact && !trimmed.is_empty()).then(|| {
                                        let create_val = trimmed.clone();
                                        view! {
                                            <button
                                                type="button"
                                                role="option"
                                                class="combobox-option combobox-create"
                                                on:mousedown=move |ev| {
                                                    ev.prevent_default();
                                                    select_value(create_val.clone());
                                                }
                                            >
                                                <span>{format!("+ '{trimmed}' 새로 사용 (원두 저장 시 자동 등록)")}</span>
                                            </button>
                                        }
                                    })}
                                </>
                            }.into_any()
                        }
                    }}
                </div>
            </Show>
        </div>
    }
}
