use leptos::prelude::*;

/// Option displayed inside [`ComboBox`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComboOption {
    pub value: String,
    pub badge: Option<String>,
}

/// Custom UI-matched searchable combobox that supports selecting an existing item,
/// clearing the value, or typing a brand-new value. When `auto_save` is `true`,
/// hints indicate that a new value will be registered automatically on submit.
#[component]
pub fn ComboBox(
    id: &'static str,
    value: RwSignal<String>,
    options: Signal<Vec<ComboOption>>,
    placeholder: &'static str,
    #[prop(default = false)] required: bool,
    #[prop(default = false)] auto_save: bool,
    #[prop(optional)] hint: Option<Signal<String>>,
    #[prop(optional)] on_select: Option<Callback<String>>,
) -> impl IntoView {
    let open = RwSignal::new(false);
    let highlighted = RwSignal::new(Option::<usize>::None);
    let show_all = RwSignal::new(false);

    let filtered = Memo::new(move |_| {
        let all = options.get();
        let query = value.get().trim().to_lowercase();
        if show_all.get() || query.is_empty() {
            all
        } else {
            all.into_iter()
                .filter(|opt| {
                    opt.value.to_lowercase().contains(&query)
                        || opt
                            .badge
                            .as_deref()
                            .is_some_and(|b| b.to_lowercase().contains(&query))
                })
                .collect()
        }
    });

    let has_exact_match = Memo::new(move |_| {
        let q = value.get().trim().to_lowercase();
        if q.is_empty() {
            return true;
        }
        options
            .get()
            .iter()
            .any(|opt| opt.value.trim().to_lowercase() == q)
    });

    let select_value = move |val: String| {
        value.set(val.clone());
        open.set(false);
        show_all.set(false);
        highlighted.set(None);
        if let Some(cb) = on_select {
            cb.run(val);
        }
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
                    aria-autocomplete="list"
                    aria-expanded=move || if open.get() { "true" } else { "false" }
                    aria-controls=listbox_id.clone()
                    required=required
                    placeholder=placeholder
                    prop:value=move || value.get()
                    on:focus=move |_| {
                        show_all.set(true);
                        open.set(true);
                        highlighted.set(None);
                    }
                    on:blur=move |_| {
                        let _ = open.try_set(false);
                        let _ = show_all.try_set(false);
                        let _ = highlighted.try_set(None);
                    }
                    on:input=move |ev| {
                        let next = event_target_value(&ev);
                        value.set(next.clone());
                        show_all.set(false);
                        open.set(true);
                        highlighted.set(Some(0));
                        if let Some(cb) = on_select {
                            cb.run(next);
                        }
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
                                    && let Some(idx) = highlighted.get_untracked()
                                    && let Some(opt) = opts.get(idx)
                                {
                                    ev.prevent_default();
                                    select_value(opt.value.clone());
                                }
                            }
                            "Escape" if open.get_untracked() => {
                                ev.prevent_default();
                                open.set(false);
                                highlighted.set(None);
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
                            if let Some(cb) = on_select {
                                cb.run(String::new());
                            }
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
                        open.set(next_open);
                        show_all.set(next_open);
                        highlighted.set(None);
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
                            let empty_msg = if auto_save {
                                "등록된 항목이 없습니다. 직접 입력하면 자동 저장됩니다."
                            } else {
                                "등록된 기물이 없습니다. 임의로 직접 입력해 사용할 수 있습니다."
                            };
                            view! {
                                <div class="combobox-empty">{empty_msg}</div>
                            }.into_any()
                        } else {
                            view! {
                                <>
                                    {list
                                        .into_iter()
                                        .enumerate()
                                        .map(|(idx, opt)| {
                                            let opt_val = opt.value.clone();
                                            let badge = opt.badge.clone();
                                            let is_selected = current
                                                .trim()
                                                .eq_ignore_ascii_case(opt.value.trim());
                                            let is_hi = move || highlighted.get() == Some(idx);
                                            view! {
                                                <button
                                                    type="button"
                                                    role="option"
                                                    class=move || {
                                                        match (is_selected, is_hi()) {
                                                            (true, true) => "combobox-option selected highlighted",
                                                            (true, false) => "combobox-option selected",
                                                            (false, true) => "combobox-option highlighted",
                                                            (false, false) => "combobox-option",
                                                        }
                                                    }
                                                    aria-selected=if is_selected { "true" } else { "false" }
                                                    on:mouseenter=move |_| highlighted.set(Some(idx))
                                                    on:mousedown=move |ev| {
                                                        ev.prevent_default();
                                                        select_value(opt_val.clone());
                                                    }
                                                >
                                                    <span class="combobox-option-label">{opt.value}</span>
                                                    {badge.map(|b| view! {
                                                        <span class="combobox-option-badge">{b}</span>
                                                    })}
                                                </button>
                                            }
                                        })
                                        .collect_view()}
                                    {(!exact && !trimmed.is_empty()).then(|| {
                                        let create_val = trimmed.clone();
                                        let label = if auto_save {
                                            format!("+ '{trimmed}' 새로 사용 (자동 등록)")
                                        } else {
                                            format!("'{trimmed}' 그대로 사용")
                                        };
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
                                                <span>{label}</span>
                                            </button>
                                        }
                                    })}
                                </>
                            }.into_any()
                        }
                    }}
                </div>
            </Show>

            {hint.map(|h| view! {
                <Show when=move || !h.get().is_empty()>
                    <span class="hint">{move || h.get()}</span>
                </Show>
            })}
        </div>
    }
}

/// Option displayed inside [`SearchableSelect`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectOption {
    pub id: String,
    pub label: String,
    pub badge: Option<String>,
}

/// UI-matched searchable dropdown for selecting a single entity by ID.
/// Unlike [`ComboBox`], it only permits choosing registered options (or clearing when allowed).
#[component]
pub fn SearchableSelect(
    id: &'static str,
    selected_id: RwSignal<String>,
    options: Signal<Vec<SelectOption>>,
    placeholder: &'static str,
    #[prop(default = false)] required: bool,
    #[prop(default = false)] allow_clear: bool,
    #[prop(default = "전체")] clear_label: &'static str,
    #[prop(optional)] on_select: Option<Callback<String>>,
) -> impl IntoView {
    let query = RwSignal::new(String::new());
    let open = RwSignal::new(false);
    let show_all = RwSignal::new(false);
    let highlighted = RwSignal::new(Option::<usize>::None);

    // Keep displayed text synchronized with selected_id whenever the dropdown is closed.
    Effect::new(move |_| {
        let sel = selected_id.get();
        let opts = options.get();
        let is_open = open.get();
        if !is_open {
            let label = opts
                .iter()
                .find(|o| o.id == sel)
                .map(|o| o.label.clone())
                .unwrap_or_default();
            let _ = query.try_set(label);
        }
    });

    let filtered = Memo::new(move |_| {
        let all = options.get();
        let q = query.get().trim().to_lowercase();
        if show_all.get() || q.is_empty() {
            all
        } else {
            all.into_iter()
                .filter(|opt| {
                    opt.label.to_lowercase().contains(&q)
                        || opt
                            .badge
                            .as_deref()
                            .is_some_and(|b| b.to_lowercase().contains(&q))
                })
                .collect()
        }
    });

    let snap_query_to_selected = move || {
        let sel = selected_id.try_get_untracked().unwrap_or_default();
        let label = options
            .try_get_untracked()
            .unwrap_or_default()
            .into_iter()
            .find(|o| o.id == sel)
            .map(|o| o.label)
            .unwrap_or_default();
        let _ = query.try_set(label);
    };

    let select_option = move |opt_id: String, opt_label: String| {
        let _ = selected_id.try_set(opt_id.clone());
        let _ = query.try_set(opt_label);
        let _ = open.try_set(false);
        let _ = show_all.try_set(false);
        let _ = highlighted.try_set(None);
        if let Some(cb) = on_select {
            cb.run(opt_id);
        }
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
                    required=required
                    placeholder=placeholder
                    prop:value=move || query.get()
                    on:focus=move |_| {
                        let _ = show_all.try_set(true);
                        let _ = open.try_set(true);
                        let _ = highlighted.try_set(None);
                    }
                    on:blur=move |_| {
                        let _ = open.try_set(false);
                        let _ = show_all.try_set(false);
                        let _ = highlighted.try_set(None);
                        snap_query_to_selected();
                    }
                    on:input=move |ev| {
                        let next = event_target_value(&ev);
                        let trimmed_empty = next.trim().is_empty();
                        let _ = query.try_set(next);
                        let _ = show_all.try_set(false);
                        let _ = open.try_set(true);
                        let _ = highlighted.try_set(Some(0));
                        if trimmed_empty {
                            let _ = selected_id.try_set(String::new());
                            if let Some(cb) = on_select {
                                cb.run(String::new());
                            }
                        }
                    }
                    on:keydown=move |ev| {
                        let key = ev.key();
                        let opts = filtered.try_get_untracked().unwrap_or_default();
                        match key.as_str() {
                            "ArrowDown" => {
                                ev.prevent_default();
                                if !open.try_get_untracked().unwrap_or(false) {
                                    let _ = show_all.try_set(true);
                                    let _ = open.try_set(true);
                                    let _ = highlighted
                                        .try_set(if opts.is_empty() { None } else { Some(0) });
                                } else if !opts.is_empty() {
                                    let next = highlighted
                                        .try_get_untracked()
                                        .flatten()
                                        .map(|i| (i + 1) % opts.len())
                                        .unwrap_or(0);
                                    let _ = highlighted.try_set(Some(next));
                                }
                            }
                            "ArrowUp" => {
                                ev.prevent_default();
                                if open.try_get_untracked().unwrap_or(false) && !opts.is_empty() {
                                    let next = highlighted
                                        .try_get_untracked()
                                        .flatten()
                                        .map(|i| if i == 0 { opts.len() - 1 } else { i - 1 })
                                        .unwrap_or(opts.len() - 1);
                                    let _ = highlighted.try_set(Some(next));
                                }
                            }
                            "Enter" => {
                                if open.try_get_untracked().unwrap_or(false)
                                    && let Some(idx) = highlighted.try_get_untracked().flatten()
                                    && let Some(opt) = opts.get(idx)
                                {
                                    ev.prevent_default();
                                    select_option(opt.id.clone(), opt.label.clone());
                                }
                            }
                            "Escape" if open.try_get_untracked().unwrap_or(false) => {
                                ev.prevent_default();
                                let _ = open.try_set(false);
                                let _ = highlighted.try_set(None);
                                snap_query_to_selected();
                            }
                            _ => {}
                        }
                    }
                />
                <Show when=move || !query.get().is_empty() || !selected_id.get().is_empty()>
                    <button
                        type="button"
                        class="combobox-icon-btn"
                        aria-label="선택 지우기"
                        tabindex="-1"
                        on:mousedown=move |ev| {
                            ev.prevent_default();
                            let _ = selected_id.try_set(String::new());
                            let _ = query.try_set(String::new());
                            let _ = show_all.try_set(true);
                            let _ = open.try_set(true);
                            let _ = highlighted.try_set(None);
                            if let Some(cb) = on_select {
                                cb.run(String::new());
                            }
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
                        let next_open = !open.try_get_untracked().unwrap_or(false);
                        let _ = open.try_set(next_open);
                        let _ = show_all.try_set(next_open);
                        let _ = highlighted.try_set(None);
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
                        let current_id = selected_id.get();
                        let q_empty = query.get().trim().is_empty();
                        let show_clear_opt = allow_clear && (show_all.get() || q_empty);

                        if list.is_empty() && !show_clear_opt {
                            view! {
                                <div class="combobox-empty">"일치하는 항목이 없습니다."</div>
                            }.into_any()
                        } else {
                            view! {
                                <>
                                    {show_clear_opt.then(|| view! {
                                        <button
                                            type="button"
                                            role="option"
                                            class=if current_id.is_empty() {
                                                "combobox-option selected"
                                            } else {
                                                "combobox-option"
                                            }
                                            aria-selected=if current_id.is_empty() { "true" } else { "false" }
                                            on:mousedown=move |ev| {
                                                ev.prevent_default();
                                                select_option(String::new(), String::new());
                                            }
                                        >
                                            <span class="combobox-option-label">{clear_label}</span>
                                        </button>
                                    })}
                                    {list
                                        .into_iter()
                                        .enumerate()
                                        .map(|(idx, opt)| {
                                            let opt_id = opt.id.clone();
                                            let opt_label = opt.label.clone();
                                            let badge = opt.badge.clone();
                                            let is_selected = current_id == opt.id;
                                            let is_hi = move || highlighted.get() == Some(idx);
                                            view! {
                                                <button
                                                    type="button"
                                                    role="option"
                                                    class=move || {
                                                        match (is_selected, is_hi()) {
                                                            (true, true) => "combobox-option selected highlighted",
                                                            (true, false) => "combobox-option selected",
                                                            (false, true) => "combobox-option highlighted",
                                                            (false, false) => "combobox-option",
                                                        }
                                                    }
                                                    aria-selected=if is_selected { "true" } else { "false" }
                                                    on:mouseenter=move |_| {
                                                        let _ = highlighted.try_set(Some(idx));
                                                    }
                                                    on:mousedown=move |ev| {
                                                        ev.prevent_default();
                                                        select_option(opt_id.clone(), opt_label.clone());
                                                    }
                                                >
                                                    <span class="combobox-option-label">{opt.label}</span>
                                                    {badge.map(|b| view! {
                                                        <span class="combobox-option-badge">{b}</span>
                                                    })}
                                                </button>
                                            }
                                        })
                                        .collect_view()}
                                </>
                            }.into_any()
                        }
                    }}
                </div>
            </Show>
        </div>
    }
}
