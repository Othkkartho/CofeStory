use cofestory_core::{
    AiAttachment, AiChatMessage, AiChatRequest, AiChatRole, AiConfigDto, AiModelOption,
    AiModelsRequest, AiProvider, AiThinkingLevel, AiToolAction, UpdateAiConfigRequest,
};
#[cfg(target_arch = "wasm32")]
use cofestory_core::{MAX_AI_ATTACHMENT_BYTES, MAX_AI_ATTACHMENTS_PER_MESSAGE};
use leptos::prelude::*;

use crate::api::ApiClient;

#[derive(Debug, Clone)]
struct UiChatEntry {
    role: AiChatRole,
    content: String,
    attachments: Vec<AiAttachment>,
    actions: Vec<AiToolAction>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PickerModelItem {
    provider: AiProvider,
    id: String,
    label: String,
}

const STARTER_PROMPTS: [&str; 3] = [
    "내 레시피 목록 보여줘",
    "보유 중인 원두 요약해줘",
    "최근 브루잉 노트 정리해줘",
];

fn thinking_badge_ko(level: AiThinkingLevel) -> &'static str {
    match level {
        AiThinkingLevel::Auto => "자동",
        AiThinkingLevel::Off => "끄기",
        AiThinkingLevel::Low => "낮음",
        AiThinkingLevel::Medium => "보통",
        AiThinkingLevel::High => "높음",
    }
}

fn provider_glyph(provider: AiProvider) -> &'static str {
    match provider {
        AiProvider::Gemini => "✦",
        AiProvider::Anthropic => "✳",
        AiProvider::OpenAi => "◎",
        AiProvider::LocalLlm => "◈",
    }
}

fn provider_icon_class(provider: AiProvider) -> &'static str {
    match provider {
        AiProvider::Gemini => "ai-picker-icon ai-icon-gemini",
        AiProvider::Anthropic => "ai-picker-icon ai-icon-anthropic",
        AiProvider::OpenAi => "ai-picker-icon ai-icon-openai",
        AiProvider::LocalLlm => "ai-picker-icon ai-icon-local",
    }
}

fn seed_models_from_config(cfg: &AiConfigDto) -> Vec<(AiProvider, Vec<AiModelOption>)> {
    AiProvider::all()
        .into_iter()
        .filter(|p| cfg.is_provider_ready(*p))
        .map(|p| {
            let model_id = cfg.model_for(p).trim();
            let id = if model_id.is_empty() {
                p.default_model().to_string()
            } else {
                model_id.to_string()
            };
            (
                p,
                vec![AiModelOption {
                    id,
                    display_name: None,
                }],
            )
        })
        .collect()
}

fn merge_provider_models(
    list: &mut Vec<(AiProvider, Vec<AiModelOption>)>,
    provider: AiProvider,
    saved_model: &str,
    fetched: Vec<AiModelOption>,
) {
    let mut merged: Vec<AiModelOption> = Vec::with_capacity(fetched.len() + 1);
    for opt in fetched {
        if !merged.iter().any(|existing| existing.id == opt.id) {
            merged.push(opt);
        }
    }
    let saved_trimmed = saved_model.trim();
    if !saved_trimmed.is_empty() && !merged.iter().any(|existing| existing.id == saved_trimmed) {
        merged.insert(
            0,
            AiModelOption {
                id: saved_trimmed.to_string(),
                display_name: None,
            },
        );
    }
    if let Some((_, existing)) = list.iter_mut().find(|(p, _)| *p == provider) {
        *existing = merged;
    } else {
        list.push((provider, merged));
    }
}

#[component]
pub fn AiAssistantView(
    api: RwSignal<ApiClient>,
    on_reload: Callback<()>,
    on_notify: Callback<(String, bool)>,
    on_open_settings: Callback<()>,
) -> impl IntoView {
    let config = RwSignal::new(Option::<AiConfigDto>::None);
    let selected_provider = RwSignal::new(Option::<AiProvider>::None);
    let selected_model = RwSignal::new(Option::<String>::None);
    let selected_thinking = RwSignal::new(AiThinkingLevel::Auto);

    // Unified model & thinking picker popover state
    let picker_open = RwSignal::new(false);
    let picker_search = RwSignal::new(String::new());
    let picker_thinking_target = RwSignal::new(Option::<(AiProvider, String)>::None);
    let provider_models = RwSignal::new(Vec::<(AiProvider, Vec<AiModelOption>)>::new());
    let models_loading_count = RwSignal::new(0usize);

    let entries = RwSignal::new(vec![UiChatEntry {
        role: AiChatRole::Assistant,
        content: "안녕하세요! CofeStory AI 어시스턴트입니다. 저장된 레시피·원두·기물·브루잉 노트를 조회하거나 새 항목을 등록·수정할 수 있습니다. 이미지나 텍스트·PDF 파일도 함께 첨부해 보세요.".to_string(),
        attachments: Vec::new(),
        actions: Vec::new(),
    }]);
    let input = RwSignal::new(String::new());
    let pending_attachments = RwSignal::new(Vec::<AiAttachment>::new());
    let sending = RwSignal::new(false);

    let close_picker = move || {
        picker_open.set(false);
        picker_search.set(String::new());
        picker_thinking_target.set(None);
    };

    let refresh_all_models = move |cfg: AiConfigDto| {
        let ready: Vec<(AiProvider, String)> = AiProvider::all()
            .into_iter()
            .filter(|p| cfg.is_provider_ready(*p))
            .map(|p| (p, cfg.model_for(p).to_string()))
            .collect();
        if ready.is_empty() {
            return;
        }
        let client = api.get_untracked();
        models_loading_count.set(ready.len());
        for (provider, saved_model) in ready {
            let cli = client.clone();
            leptos::task::spawn_local(async move {
                let res = cli
                    .list_ai_models(&AiModelsRequest {
                        provider,
                        api_key: None,
                        base_url: None,
                    })
                    .await;
                if let Ok(resp) = res
                    && resp.ok
                {
                    let _ = provider_models.try_update(|list| {
                        merge_provider_models(list, provider, &saved_model, resp.models);
                    });
                }
                let _ = models_loading_count.try_update(|c| {
                    *c = c.saturating_sub(1);
                });
            });
        }
    };

    let load_config = move || {
        let client = api.get_untracked();
        leptos::task::spawn_local(async move {
            if let Ok(cfg) = client.get_ai_config().await {
                let active_p = cfg.active_provider;
                let active_m = cfg.model_for(active_p).to_string();
                let _ = selected_provider.try_set(Some(active_p));
                let _ = selected_model.try_set(Some(active_m));
                let _ = selected_thinking.try_set(cfg.thinking_level);
                let _ = provider_models.try_set(seed_models_from_config(&cfg));
                let cfg_for_refresh = cfg.clone();
                let _ = config.try_set(Some(cfg));
                refresh_all_models(cfg_for_refresh);
            }
        });
    };

    Effect::new(move |_| {
        let _ = api.get();
        load_config();
    });

    let apply_selection = move |provider: AiProvider,
                                model: String,
                                thinking: AiThinkingLevel,
                                should_close: bool| {
        let clean_model = if model.trim().is_empty() {
            provider.default_model().to_string()
        } else {
            model.trim().to_string()
        };
        selected_provider.set(Some(provider));
        selected_model.set(Some(clean_model.clone()));
        selected_thinking.set(thinking);

        config.update(|opt| {
            if let Some(cfg) = opt.as_mut() {
                cfg.active_provider = provider;
                cfg.model = clean_model.clone();
                cfg.thinking_level = thinking;
                match provider {
                    AiProvider::LocalLlm => cfg.local_llm_model = clean_model.clone(),
                    AiProvider::Anthropic => cfg.anthropic_model = clean_model.clone(),
                    AiProvider::Gemini => cfg.gemini_model = clean_model.clone(),
                    AiProvider::OpenAi => cfg.openai_model = clean_model.clone(),
                }
            }
        });
        provider_models.update(|list| {
            if let Some((_, models)) = list.iter_mut().find(|(p, _)| *p == provider) {
                if !models.iter().any(|m| m.id == clean_model) {
                    models.insert(
                        0,
                        AiModelOption {
                            id: clean_model.clone(),
                            display_name: None,
                        },
                    );
                }
            } else {
                list.push((
                    provider,
                    vec![AiModelOption {
                        id: clean_model.clone(),
                        display_name: None,
                    }],
                ));
            }
        });

        if should_close {
            close_picker();
        }

        let client = api.get_untracked();
        leptos::task::spawn_local(async move {
            if let Err(err) = client
                .update_ai_config(&UpdateAiConfigRequest {
                    active_provider: Some(provider),
                    model: Some(clean_model),
                    thinking_level: Some(thinking),
                    ..Default::default()
                })
                .await
            {
                on_notify.run((format!("모델 설정 저장 실패: {err}"), true));
            }
        });
    };

    let active_provider = Signal::derive(move || {
        selected_provider
            .get()
            .or_else(|| config.get().map(|c| c.active_provider))
            .unwrap_or(AiProvider::LocalLlm)
    });

    let active_model = Signal::derive(move || {
        selected_model
            .get()
            .filter(|m| !m.trim().is_empty())
            .or_else(|| {
                let p = active_provider.get();
                config.get().map(|c| c.model_for(p).to_string())
            })
            .unwrap_or_else(|| active_provider.get().default_model().to_string())
    });

    let active_model_label = Signal::derive(move || {
        let p = active_provider.get();
        let m_id = active_model.get();
        provider_models
            .get()
            .into_iter()
            .find(|(prov, _)| *prov == p)
            .and_then(|(_, models)| {
                models
                    .into_iter()
                    .find(|opt| opt.id == m_id)
                    .and_then(|opt| opt.display_name)
            })
            .unwrap_or(m_id)
    });

    let active_ready = Signal::derive(move || {
        let p = active_provider.get();
        config.get().is_some_and(|c| c.is_provider_ready(p))
    });

    let all_picker_items = Memo::new(move |_| {
        let groups = provider_models.get();
        let mut items: Vec<PickerModelItem> = Vec::new();
        for (p, models) in groups {
            for opt in models {
                let label = opt.display_name.unwrap_or_else(|| opt.id.clone());
                items.push(PickerModelItem {
                    provider: p,
                    id: opt.id,
                    label,
                });
            }
        }
        if items.is_empty() {
            let p = active_provider.get();
            let id = active_model.get();
            items.push(PickerModelItem {
                provider: p,
                label: id.clone(),
                id,
            });
        }
        items
    });

    let filtered_picker_items = Memo::new(move |_| {
        let q = picker_search.get().trim().to_lowercase();
        let items = all_picker_items.get();
        if q.is_empty() {
            return items;
        }
        items
            .into_iter()
            .filter(|item| {
                item.id.to_lowercase().contains(&q)
                    || item.label.to_lowercase().contains(&q)
                    || item.provider.short_label().to_lowercase().contains(&q)
            })
            .collect()
    });

    let has_unconfigured_provider = Signal::derive(move || {
        config
            .get()
            .is_some_and(|cfg| AiProvider::all().iter().any(|p| !cfg.is_provider_ready(*p)))
    });

    let send_prompt = move |prompt_text: String| {
        let attached = pending_attachments.get_untracked();
        let trimmed = prompt_text.trim().to_string();
        if (trimmed.is_empty() && attached.is_empty()) || sending.get_untracked() {
            return;
        }
        let text = if trimmed.is_empty() {
            "첨부한 내용을 확인해 주세요.".to_string()
        } else {
            trimmed
        };
        entries.update(|list| {
            list.push(UiChatEntry {
                role: AiChatRole::User,
                content: text.clone(),
                attachments: attached,
                actions: Vec::new(),
            });
        });
        input.set(String::new());
        pending_attachments.set(Vec::new());
        sending.set(true);

        let payload_messages: Vec<AiChatMessage> = entries
            .get_untracked()
            .into_iter()
            .map(|e| AiChatMessage {
                role: e.role,
                content: e.content,
                attachments: e.attachments,
            })
            .collect();
        let client = api.get_untracked();
        let provider = active_provider.get_untracked();
        let model = active_model.get_untracked();
        let thinking = selected_thinking.get_untracked();

        leptos::task::spawn_local(async move {
            let res = client
                .ai_chat(&AiChatRequest {
                    messages: payload_messages,
                    provider: Some(provider),
                    model: Some(model),
                    thinking_level: Some(thinking),
                })
                .await;
            let _ = sending.try_set(false);
            match res {
                Ok(resp) => {
                    let mutated = resp.mutated;
                    let _ = entries.try_update(|list| {
                        list.push(UiChatEntry {
                            role: AiChatRole::Assistant,
                            content: resp.reply,
                            attachments: Vec::new(),
                            actions: resp.tool_actions,
                        });
                    });
                    if mutated {
                        on_reload.run(());
                        on_notify.run((
                            "AI가 데이터를 변경하여 목록을 새로고침했습니다.".to_string(),
                            false,
                        ));
                    }
                }
                Err(err) => {
                    let _ = entries.try_update(|list| {
                        list.push(UiChatEntry {
                            role: AiChatRole::Assistant,
                            content: format!("오류가 발생했습니다: {err}"),
                            attachments: Vec::new(),
                            actions: Vec::new(),
                        });
                    });
                    on_notify.run((err, true));
                }
            }
        });
    };

    let handle_file_pick = move |ev: leptos::ev::Event| {
        #[cfg(target_arch = "wasm32")]
        {
            use wasm_bindgen::JsCast;
            if let Some(target) = ev.target()
                && let Ok(file_input) = target.dyn_into::<web_sys::HtmlInputElement>()
            {
                if let Some(files) = file_input.files() {
                    let len = files.length();
                    for i in 0..len {
                        if let Some(file) = files.get(i) {
                            read_file_to_attachment(file, pending_attachments, on_notify);
                        }
                    }
                }
                file_input.set_value("");
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = ev;
    };

    let handle_paste = move |clip: web_sys::ClipboardEvent| {
        #[cfg(target_arch = "wasm32")]
        {
            if let Some(dt) = clip.clipboard_data() {
                let items = dt.items();
                let mut found = false;
                for i in 0..items.length() {
                    if let Some(item) = items.get(i)
                        && item.kind() == "file"
                        && let Ok(Some(file)) = item.get_as_file()
                    {
                        found = true;
                        read_file_to_attachment(file, pending_attachments, on_notify);
                    }
                }
                if found {
                    clip.prevent_default();
                }
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = clip;
    };

    let local_attach_warn = Signal::derive(move || {
        if active_provider.get() != AiProvider::LocalLlm {
            return None;
        }
        let list = pending_attachments.get();
        if list
            .iter()
            .any(|a| !a.is_image() && a.text_content.is_none())
        {
            Some(
                "로컬 LLM은 PDF·바이너리 파일을 직접 처리할 수 없습니다. 텍스트 파일이나 클라우드 AI를 사용해 주세요.",
            )
        } else if list.iter().any(AiAttachment::is_image) {
            Some(
                "로컬 LLM 중 이미지 입력(Vision)을 지원하지 않는 모델은 오류 안내가 표시됩니다. (Vision 지원 모델 권장)",
            )
        } else {
            None
        }
    });

    view! {
        <section
            class="stack"
            on:keydown=move |ev: leptos::ev::KeyboardEvent| {
                if ev.key() == "Escape" && picker_open.get_untracked() {
                    close_picker();
                }
            }
        >
            <div class="page-header" style="flex-wrap: wrap; gap: 0.75rem;">
                <div>
                    <h1>"AI 어시스턴트"</h1>
                    <p>"로컬 LLM(Ollama·LM Studio) 또는 클라우드 API로 CofeStory 데이터를 대화형으로 관리합니다."</p>
                </div>
                <div class="row" style="gap: 0.45rem; flex-wrap: wrap; align-items: center;">
                    <div class="ai-model-picker-wrap">
                        <button
                            id="btn-ai-model-picker"
                            type="button"
                            class="ai-model-picker-trigger"
                            aria-haspopup="dialog"
                            aria-expanded=move || if picker_open.get() { "true" } else { "false" }
                            aria-controls="ai-model-picker-menu"
                            on:click=move |_| {
                                let next = !picker_open.get_untracked();
                                if next {
                                    picker_thinking_target.set(None);
                                    picker_search.set(String::new());
                                    picker_open.set(true);
                                } else {
                                    close_picker();
                                }
                            }
                        >
                            <span class=move || provider_icon_class(active_provider.get()) aria-hidden="true">
                                {move || provider_glyph(active_provider.get())}
                            </span>
                            <span class="ai-picker-trigger-name">{move || active_model_label.get()}</span>
                            <span class="ai-picker-trigger-thinking">{move || thinking_badge_ko(selected_thinking.get())}</span>
                            <span class="ai-picker-trigger-caret" aria-hidden="true">"▾"</span>
                        </button>

                        <Show when=move || picker_open.get()>
                            <div
                                class="ai-model-picker-backdrop"
                                on:click=move |_| close_picker()
                            ></div>
                            <div
                                id="ai-model-picker-menu"
                                class="ai-model-picker-menu"
                                role="dialog"
                                aria-label="AI 모델 및 Thinking Level 선택"
                            >
                                {move || match picker_thinking_target.get() {
                                    None => view! {
                                        <div class="ai-picker-header">
                                            <span class="ai-picker-title">"모델"</span>
                                            <button
                                                id="btn-ai-picker-refresh"
                                                type="button"
                                                class={move || if models_loading_count.get() > 0 { "ai-picker-icon-btn spinning" } else { "ai-picker-icon-btn" }}
                                                aria-label="모델 목록 새로고침"
                                                title="등록된 API 키·로컬 서버에서 모델 목록 새로고침"
                                                disabled={move || models_loading_count.get() > 0}
                                                on:click=move |_| {
                                                    if let Some(cfg) = config.get_untracked() {
                                                        refresh_all_models(cfg);
                                                    }
                                                }
                                            >
                                                "↻"
                                            </button>
                                        </div>

                                        <div class="ai-picker-search-wrap">
                                            <input
                                                id="ai-picker-search"
                                                type="search"
                                                autocomplete="off"
                                                placeholder="모델 검색..."
                                                prop:value=move || picker_search.get()
                                                on:input=move |ev| picker_search.set(event_target_value(&ev))
                                            />
                                        </div>

                                        <div class="ai-picker-list" role="listbox" aria-label="사용 가능한 모델 목록">
                                            {move || {
                                                let cur_p = active_provider.get();
                                                let cur_m = active_model.get();
                                                let cur_t = selected_thinking.get();
                                                let items = filtered_picker_items.get();
                                                let q = picker_search.get().trim().to_string();
                                                let exact_match = !q.is_empty()
                                                    && items.iter().any(|i| i.id.eq_ignore_ascii_case(&q));

                                                view! {
                                                    {items.into_iter().map(|item| {
                                                        let is_active = item.provider == cur_p && item.id == cur_m;
                                                        let p_sel = item.provider;
                                                        let id_sel = item.id.clone();
                                                        let p_sub = item.provider;
                                                        let id_sub = item.id.clone();
                                                        let title_attr = format!("{} · {}", item.provider.short_label(), item.id);
                                                        view! {
                                                            <div class=if is_active { "ai-picker-row active" } else { "ai-picker-row" }>
                                                                <button
                                                                    type="button"
                                                                    role="option"
                                                                    aria-selected=if is_active { "true" } else { "false" }
                                                                    class="ai-picker-row-main"
                                                                    title=title_attr
                                                                    on:click=move |_| {
                                                                        apply_selection(p_sel, id_sel.clone(), cur_t, true);
                                                                    }
                                                                >
                                                                    <span class=provider_icon_class(item.provider) aria-hidden="true">
                                                                        {provider_glyph(item.provider)}
                                                                    </span>
                                                                    <span class="ai-picker-row-name">{item.label}</span>
                                                                    {if is_active {
                                                                        view! {
                                                                            <span class="ai-picker-row-meta">{thinking_badge_ko(cur_t)}</span>
                                                                        }.into_any()
                                                                    } else {
                                                                        view! {
                                                                            <span class="ai-picker-row-meta">{item.provider.short_label()}</span>
                                                                        }.into_any()
                                                                    }}
                                                                    {is_active.then(|| view! {
                                                                        <span class="ai-picker-check" aria-hidden="true">"✓"</span>
                                                                    })}
                                                                </button>
                                                                <button
                                                                    type="button"
                                                                    class="ai-picker-row-chevron"
                                                                    aria-label=format!("{} Thinking Level 선택", item.id)
                                                                    title="Thinking Level 선택"
                                                                    on:click=move |_| {
                                                                        picker_thinking_target.set(Some((p_sub, id_sub.clone())));
                                                                    }
                                                                >
                                                                    "›"
                                                                </button>
                                                            </div>
                                                        }
                                                    }).collect_view()}

                                                    {(!q.is_empty() && !exact_match).then(|| {
                                                        let custom_m = q.clone();
                                                        let custom_p = cur_p;
                                                        view! {
                                                            <div class="ai-picker-row">
                                                                <button
                                                                    type="button"
                                                                    class="ai-picker-row-main"
                                                                    on:click=move |_| {
                                                                        apply_selection(custom_p, custom_m.clone(), cur_t, true);
                                                                    }
                                                                >
                                                                    <span class=provider_icon_class(custom_p) aria-hidden="true">
                                                                        {provider_glyph(custom_p)}
                                                                    </span>
                                                                    <span class="ai-picker-row-name">{format!("'{q}' 직접 사용")}</span>
                                                                    <span class="ai-picker-row-meta">{custom_p.short_label()}</span>
                                                                </button>
                                                            </div>
                                                        }
                                                    })}
                                                }
                                            }}
                                        </div>

                                        <Show when=move || has_unconfigured_provider.get()>
                                            <div class="ai-picker-footer">
                                                <button
                                                    type="button"
                                                    class="ai-picker-footer-btn"
                                                    on:click=move |_| {
                                                        close_picker();
                                                        on_open_settings.run(());
                                                    }
                                                >
                                                    "다른 AI 키 추가 · 모델 설정 →"
                                                </button>
                                            </div>
                                        </Show>
                                    }.into_any(),
                                    Some((target_p, target_m)) => {
                                        let target_m_attr = target_m.clone();
                                        let target_m_title = target_m.clone();
                                        let target_m_cur = target_m.clone();
                                        let is_same_model = active_provider.get() == target_p && active_model.get() == target_m_cur;
                                        let cur_t = selected_thinking.get();
                                        view! {
                                            <div class="ai-picker-header">
                                                <button
                                                    id="btn-ai-picker-back"
                                                    type="button"
                                                    class="ai-picker-back-btn"
                                                    on:click=move |_| picker_thinking_target.set(None)
                                                >
                                                    "← 모델"
                                                </button>
                                                <span class="ai-picker-sub-title" title=target_m_attr>{target_m_title}</span>
                                            </div>
                                            <div class="ai-picker-list" role="listbox" aria-label="Thinking Level 선택">
                                                {AiThinkingLevel::all().into_iter().map(|lvl| {
                                                    let m_click = target_m.clone();
                                                    let checked = is_same_model && cur_t == lvl;
                                                    view! {
                                                        <div class=if checked { "ai-picker-row active" } else { "ai-picker-row" }>
                                                            <button
                                                                type="button"
                                                                role="option"
                                                                aria-selected=if checked { "true" } else { "false" }
                                                                class="ai-picker-row-main"
                                                                on:click=move |_| {
                                                                    apply_selection(target_p, m_click.clone(), lvl, true);
                                                                }
                                                            >
                                                                <span class="ai-picker-row-name">{lvl.label_ko()}</span>
                                                                {checked.then(|| view! {
                                                                    <span class="ai-picker-check" aria-hidden="true">"✓"</span>
                                                                })}
                                                            </button>
                                                        </div>
                                                    }
                                                }).collect_view()}
                                            </div>
                                        }.into_any()
                                    }
                                }}
                            </div>
                        </Show>
                    </div>
                    {move || config.get().map(|cfg| view! {
                        <span class=if cfg.read_only { "metric-chip warn" } else { "metric-chip positive" }>
                            {if cfg.read_only { "읽기 전용" } else { "읽기·쓰기" }}
                        </span>
                    })}
                    <button
                        type="button"
                        class="btn btn-sm"
                        on:click=move |_| {
                            pending_attachments.set(Vec::new());
                            entries.set(vec![UiChatEntry {
                                role: AiChatRole::Assistant,
                                content: "대화를 초기화했습니다. 무엇을 도와드릴까요?".to_string(),
                                attachments: Vec::new(),
                                actions: Vec::new(),
                            }]);
                        }
                    >
                        "대화 초기화"
                    </button>
                    <button
                        type="button"
                        class="btn btn-sm"
                        on:click=move |_| on_open_settings.run(())
                    >
                        "AI 설정"
                    </button>
                </div>
            </div>

            <Show when=move || config.get().is_some() && !active_ready.get()>
                <div class="status-banner warn row-between" style="flex-wrap: wrap; gap: 0.5rem;">
                    <span>
                        {move || format!(
                            "{} 연결 설정(API 키 또는 모델)이 필요합니다.",
                            active_provider.get().short_label()
                        )}
                    </span>
                    <button
                        type="button"
                        class="btn btn-sm btn-primary"
                        on:click=move |_| on_open_settings.run(())
                    >
                        "AI 설정으로 이동"
                    </button>
                </div>
            </Show>

            <div class="card stack" style="gap: 0.85rem;">
                <div class="ai-quick-prompts">
                    {STARTER_PROMPTS.into_iter().map(|prompt| {
                        view! {
                            <button
                                type="button"
                                class="btn btn-sm"
                                disabled=move || sending.get()
                                on:click=move |_| send_prompt(prompt.to_string())
                            >
                                {prompt}
                            </button>
                        }
                    }).collect_view()}
                </div>

                <div class="ai-chat-log" role="log" aria-live="polite">
                    {move || entries.get().into_iter().map(|entry| {
                        let is_user = entry.role == AiChatRole::User;
                        view! {
                            <article class=if is_user { "ai-msg ai-msg-user" } else { "ai-msg ai-msg-assistant" }>
                                <span class="ai-msg-role">{if is_user { "나" } else { "CofeStory AI" }}</span>
                                {(!entry.attachments.is_empty()).then(|| view! {
                                    <div class="ai-msg-attachments">
                                        {entry.attachments.into_iter().map(|att| {
                                            if att.is_image() && let Some(src) = att.data_url {
                                                view! {
                                                    <div class="ai-attach-chip">
                                                        <img class="ai-attach-thumb" src=src alt=att.name.clone() />
                                                        <span class="ai-attach-name">{att.name}</span>
                                                    </div>
                                                }.into_any()
                                            } else {
                                                view! {
                                                    <div class="ai-attach-chip">
                                                        <span class="ai-attach-badge">{file_kind_badge(&att)}</span>
                                                        <span class="ai-attach-name">{att.name}</span>
                                                    </div>
                                                }.into_any()
                                            }
                                        }).collect_view()}
                                    </div>
                                })}
                                <p class="ai-msg-text">{entry.content}</p>
                                {(!entry.actions.is_empty()).then(|| view! {
                                    <div class="metric-strip" style="margin-top: 0.2rem;">
                                        {entry.actions.into_iter().map(|act| {
                                            let cls = if act.is_error {
                                                "metric-chip warn"
                                            } else if act.mutated {
                                                "metric-chip positive"
                                            } else {
                                                "metric-chip"
                                            };
                                            view! {
                                                <span class=cls>{act.summary}</span>
                                            }
                                        }).collect_view()}
                                    </div>
                                })}
                            </article>
                        }
                    }).collect_view()}
                </div>

                <div class="stack ai-chat-composer" style="gap: 0.45rem;">
                    <Show when=move || !pending_attachments.get().is_empty()>
                        <div class="ai-attach-preview">
                            {move || pending_attachments.get().into_iter().enumerate().map(|(idx, att)| {
                                let size_txt = format_bytes(att.size_bytes);
                                let thumb = att.is_image().then_some(att.data_url.clone()).flatten();
                                let badge = file_kind_badge(&att);
                                view! {
                                    <div class="ai-attach-chip">
                                        {match thumb {
                                            Some(src) => view! {
                                                <img class="ai-attach-thumb" src=src alt=att.name.clone() />
                                            }.into_any(),
                                            None => view! {
                                                <span class="ai-attach-badge">{badge}</span>
                                            }.into_any(),
                                        }}
                                        <span class="ai-attach-name">{att.name}</span>
                                        <span class="hint" style="margin: 0;">{size_txt}</span>
                                        <button
                                            type="button"
                                            class="ai-attach-remove"
                                            aria-label="첨부 파일 제거"
                                            on:click=move |_| {
                                                pending_attachments.update(|list| {
                                                    if idx < list.len() {
                                                        list.remove(idx);
                                                    }
                                                });
                                            }
                                        >
                                            "×"
                                        </button>
                                    </div>
                                }
                            }).collect_view()}
                        </div>
                    </Show>

                    {move || local_attach_warn.get().map(|msg| view! {
                        <span class="hint-warn">{msg}</span>
                    })}

                    <form
                        class="ai-chat-form"
                        autocomplete="off"
                        on:submit=move |ev: leptos::ev::SubmitEvent| {
                            ev.prevent_default();
                            send_prompt(input.get_untracked());
                        }
                    >
                        <label class="btn btn-sm ai-attach-btn" for="ai-chat-file-input" title="이미지 또는 파일 첨부 (최대 5개, 15MB)">
                            "📎 파일·이미지"
                            <input
                                id="ai-chat-file-input"
                                type="file"
                                multiple
                                accept="image/*,.txt,.md,.csv,.json,.pdf,.xml,.yaml,.yml,.log,.toml"
                                class="visually-hidden"
                                disabled=move || sending.get()
                                on:change=handle_file_pick
                            />
                        </label>
                        <input
                            id="ai-chat-input"
                            type="text"
                            autocomplete="off"
                            placeholder="메시지 입력 또는 이미지 붙여넣기(Ctrl+V)..."
                            disabled=move || sending.get()
                            prop:value=move || input.get()
                            on:input=move |ev| input.set(event_target_value(&ev))
                            on:paste=handle_paste
                        />
                        <button
                            id="btn-ai-send"
                            type="submit"
                            class="btn btn-primary"
                            disabled=move || sending.get() || (input.get().trim().is_empty() && pending_attachments.get().is_empty())
                        >
                            {move || if sending.get() { "응답 생성 중..." } else { "전송" }}
                        </button>
                    </form>
                </div>
            </div>
        </section>
    }
}

fn is_text_attachment(name: &str, mime: &str) -> bool {
    let lower_mime = mime.trim().to_ascii_lowercase();
    if lower_mime.starts_with("text/")
        || matches!(
            lower_mime.as_str(),
            "application/json" | "application/xml" | "application/x-yaml"
        )
    {
        return true;
    }
    let lower_name = name.trim().to_ascii_lowercase();
    [
        ".txt",
        ".md",
        ".markdown",
        ".csv",
        ".json",
        ".xml",
        ".yaml",
        ".yml",
        ".log",
        ".toml",
    ]
    .iter()
    .any(|ext| lower_name.ends_with(ext))
}

fn file_kind_badge(att: &AiAttachment) -> &'static str {
    if att.is_image() {
        "IMG"
    } else if att.is_pdf() {
        "PDF"
    } else if att.text_content.is_some() {
        "TXT"
    } else {
        "FILE"
    }
}

fn format_bytes(bytes: usize) -> String {
    if bytes < 1024 {
        format!("{bytes}B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1}KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1}MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

#[cfg(target_arch = "wasm32")]
fn read_file_to_attachment(
    file: web_sys::File,
    target: RwSignal<Vec<AiAttachment>>,
    on_notify: Callback<(String, bool)>,
) {
    use wasm_bindgen::JsCast;
    use wasm_bindgen::closure::Closure;

    if target.get_untracked().len() >= MAX_AI_ATTACHMENTS_PER_MESSAGE {
        on_notify.run((
            format!(
                "한 메시지에 첨부할 수 있는 파일은 최대 {MAX_AI_ATTACHMENTS_PER_MESSAGE}개입니다."
            ),
            true,
        ));
        return;
    }

    let size_bytes = file.size() as usize;
    if file.size() > MAX_AI_ATTACHMENT_BYTES as f64 {
        on_notify.run((
            "첨부 파일은 15MB 이하만 등록할 수 있습니다.".to_string(),
            true,
        ));
        return;
    }

    let name = file.name();
    let raw_mime = file.type_();
    let mime_type = if raw_mime.trim().is_empty() {
        if is_text_attachment(&name, "") {
            "text/plain".to_string()
        } else if name.to_ascii_lowercase().ends_with(".pdf") {
            "application/pdf".to_string()
        } else {
            "application/octet-stream".to_string()
        }
    } else {
        raw_mime
    };
    let as_text = is_text_attachment(&name, &mime_type);

    let Ok(reader) = web_sys::FileReader::new() else {
        on_notify.run(("파일을 읽을 수 없습니다.".to_string(), true));
        return;
    };

    let reader_for_cb = reader.clone();
    let name_cb = name.clone();
    let mime_cb = mime_type.clone();
    let onload = Closure::once(Box::new(move |_ev: web_sys::Event| {
        if target.get_untracked().len() >= MAX_AI_ATTACHMENTS_PER_MESSAGE {
            return;
        }
        if let Ok(result) = reader_for_cb.result()
            && let Some(content) = result.as_string()
        {
            let att = if as_text {
                AiAttachment {
                    name: name_cb,
                    mime_type: mime_cb,
                    text_content: Some(content),
                    data_url: None,
                    size_bytes,
                }
            } else {
                AiAttachment {
                    name: name_cb,
                    mime_type: mime_cb,
                    text_content: None,
                    data_url: Some(content),
                    size_bytes,
                }
            };
            target.update(|list| list.push(att));
        }
    }) as Box<dyn FnOnce(web_sys::Event)>);

    reader.set_onload(Some(onload.as_ref().unchecked_ref()));
    onload.forget();

    let blob: &web_sys::Blob = file.as_ref();
    let started = if as_text {
        reader.read_as_text(blob)
    } else {
        reader.read_as_data_url(blob)
    };
    if started.is_err() {
        on_notify.run((format!("'{name}' 파일을 읽지 못했습니다."), true));
    }
}
