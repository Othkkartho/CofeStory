use cofestory_core::{
    AiChatMessage, AiChatRequest, AiChatRole, AiConfigDto, AiProvider, AiToolAction,
};
use leptos::prelude::*;

use crate::api::ApiClient;

#[derive(Debug, Clone)]
struct UiChatEntry {
    role: AiChatRole,
    content: String,
    actions: Vec<AiToolAction>,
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
    let entries = RwSignal::new(vec![UiChatEntry {
        role: AiChatRole::Assistant,
        content: "안녕하세요! CofeStory AI 어시스턴트입니다. 저장된 레시피·원두·기물 조회는 물론, 대화로 새 레시피·원두·기물·브루잉 노트를 바로 등록할 수 있습니다.".to_string(),
        actions: Vec::new(),
    }]);
    let input = RwSignal::new(String::new());
    let sending = RwSignal::new(false);

    let load_config = move || {
        let client = api.get_untracked();
        leptos::task::spawn_local(async move {
            if let Ok(cfg) = client.get_ai_config().await {
                if selected_provider.get_untracked().is_none() {
                    let _ = selected_provider.try_set(Some(cfg.active_provider));
                }
                let _ = config.try_set(Some(cfg));
            }
        });
    };

    Effect::new(move |_| {
        let _ = api.get();
        load_config();
    });

    let send_prompt = move |prompt_text: String| {
        let text = prompt_text.trim().to_string();
        if text.is_empty() || sending.get_untracked() {
            return;
        }
        entries.update(|list| {
            list.push(UiChatEntry {
                role: AiChatRole::User,
                content: text.clone(),
                actions: Vec::new(),
            });
        });
        input.set(String::new());
        sending.set(true);

        let payload_messages: Vec<AiChatMessage> = entries
            .get_untracked()
            .into_iter()
            .map(|e| AiChatMessage {
                role: e.role,
                content: e.content,
            })
            .collect();
        let client = api.get_untracked();
        let provider_opt = selected_provider.get_untracked();

        leptos::task::spawn_local(async move {
            let res = client
                .ai_chat(&AiChatRequest {
                    messages: payload_messages,
                    provider: provider_opt,
                    model: None,
                })
                .await;
            let _ = sending.try_set(false);
            match res {
                Ok(resp) => {
                    let mutated = resp.mutated;
                    entries.update(|list| {
                        list.push(UiChatEntry {
                            role: AiChatRole::Assistant,
                            content: resp.reply,
                            actions: resp.tool_actions,
                        });
                    });
                    if mutated {
                        on_reload.run(());
                        on_notify.run((
                            "AI가 데이터를 저장했습니다. 목록을 새로고침했습니다.".to_string(),
                            false,
                        ));
                    }
                }
                Err(err) => {
                    entries.update(|list| {
                        list.push(UiChatEntry {
                            role: AiChatRole::Assistant,
                            content: format!("오류: {err}"),
                            actions: Vec::new(),
                        });
                    });
                    on_notify.run((err, true));
                }
            }
        });
    };

    let has_active_key = Memo::new(move |_| {
        let Some(cfg) = config.get() else {
            return false;
        };
        let p = selected_provider.get().unwrap_or(cfg.active_provider);
        cfg.has_key_for(p)
    });

    view! {
        <section class="stack">
            <div class="page-header">
                <div>
                    <h1>"AI 어시스턴트"</h1>
                    <p>"대화만으로 레시피·원두·기물·노트를 조회하거나 자동 등록합니다. 공식 Claude/Gemini/ChatGPT 앱 연동(MCP·OpenAPI)은 설정에서 복사할 수 있습니다."</p>
                </div>
                <button type="button" class="btn btn-sm" on:click=move |_| on_open_settings.run(())>
                    "AI · MCP 설정"
                </button>
            </div>

            <Show when=move || config.get().is_some() && !has_active_key.get()>
                <div class="status-banner warn">
                    <span>
                        "선택된 AI 제공자의 API 키가 아직 등록되지 않았습니다. 'AI · MCP 설정'에서 API 키를 입력하거나, 이미 구독 중인 Claude/Gemini/ChatGPT 공식 앱과 MCP/OpenAPI로 연동해 사용하세요."
                    </span>
                </div>
            </Show>

            <div class="card stack ai-chat-card">
                <div class="row-between" style="flex-wrap: wrap; gap: 0.5rem;">
                    <div class="time-mode-toggle" role="group" aria-label="AI 제공자 선택">
                        {AiProvider::all()
                            .into_iter()
                            .map(|p| {
                                let label = match p {
                                    AiProvider::Anthropic => "Claude",
                                    AiProvider::Gemini => "Gemini",
                                    AiProvider::OpenAi => "ChatGPT",
                                };
                                view! {
                                    <button
                                        type="button"
                                        class=move || {
                                            let active = selected_provider.get()
                                                .or_else(|| config.get().map(|c| c.active_provider))
                                                .unwrap_or(AiProvider::Anthropic);
                                            if active == p { "time-mode-btn active" } else { "time-mode-btn" }
                                        }
                                        on:click=move |_| selected_provider.set(Some(p))
                                    >
                                        {label}
                                    </button>
                                }
                            })
                            .collect_view()}
                    </div>
                    <button
                        type="button"
                        class="btn btn-sm"
                        on:click=move |_| {
                            entries.set(vec![UiChatEntry {
                                role: AiChatRole::Assistant,
                                content: "대화를 초기화했습니다. 무엇을 도와드릴까요?".to_string(),
                                actions: Vec::new(),
                            }]);
                        }
                    >
                        "대화 지우기"
                    </button>
                </div>

                <div class="ai-quick-prompts" role="group" aria-label="빠른 질문 예시">
                    {[
                        "저장된 레시피 목록 알려줘",
                        "보유 중인 원두 목록 보여줘",
                        "하리오 스위치 02 (하이브리드, 스위치) 기물 등록해줘",
                        "에티오피아 예가체프 워카(워시드, 라이트, 자스민·복숭아) 원두 등록해줘",
                    ]
                    .into_iter()
                    .map(|prompt| {
                        view! {
                            <button
                                type="button"
                                class="chip-btn"
                                disabled=move || sending.get()
                                on:click=move |_| send_prompt(prompt.to_string())
                            >
                                {prompt}
                            </button>
                        }
                    })
                    .collect_view()}
                </div>

                <div class="ai-chat-log" role="log" aria-live="polite">
                    {move || {
                        entries
                            .get()
                            .into_iter()
                            .map(|entry| {
                                let is_user = entry.role == AiChatRole::User;
                                let cls = if is_user {
                                    "ai-msg ai-msg-user"
                                } else {
                                    "ai-msg ai-msg-assistant"
                                };
                                view! {
                                    <div class=cls>
                                        <span class="ai-msg-role">
                                            {if is_user { "나" } else { "CofeStory AI" }}
                                        </span>
                                        <p class="ai-msg-text">{entry.content}</p>
                                        {(!entry.actions.is_empty()).then(|| view! {
                                            <div class="metric-strip">
                                                {entry.actions.into_iter().map(|act| {
                                                    let chip_cls = if act.is_error {
                                                        "metric-chip warn"
                                                    } else if act.mutated {
                                                        "metric-chip positive"
                                                    } else {
                                                        "metric-chip"
                                                    };
                                                    view! {
                                                        <span class=chip_cls>{format!("{} · {}", act.tool_name, act.summary)}</span>
                                                    }
                                                }).collect_view()}
                                            </div>
                                        })}
                                    </div>
                                }
                            })
                            .collect_view()
                    }}
                </div>

                <form
                    class="ai-chat-form"
                    autocomplete="off"
                    on:submit=move |ev| {
                        ev.prevent_default();
                        let txt = input.get_untracked();
                        send_prompt(txt);
                    }
                >
                    <input
                        id="ai-chat-input"
                        type="text"
                        class="grow"
                        autocomplete="off"
                        placeholder="예: 15g/240g V60 레시피 추천해서 바로 저장해줘..."
                        prop:value=move || input.get()
                        on:input=move |ev| input.set(event_target_value(&ev))
                    />
                    <button
                        id="ai-chat-send"
                        type="submit"
                        class="btn btn-primary"
                        disabled=move || sending.get() || input.get().trim().is_empty()
                    >
                        {move || if sending.get() { "전송 중..." } else { "전송" }}
                    </button>
                </form>
            </div>
        </section>
    }
}
