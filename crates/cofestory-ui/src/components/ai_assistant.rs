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

const STARTER_PROMPTS: [&str; 3] = [
    "내 레시피 목록 보여줘",
    "보유 중인 원두 요약해줘",
    "최근 브루잉 노트 정리해줘",
];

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
        content: "안녕하세요! CofeStory AI 어시스턴트입니다. 저장된 레시피·원두·기물·브루잉 노트를 조회하거나 새 항목을 등록·수정할 수 있습니다.".to_string(),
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
                    let _ = entries.try_update(|list| {
                        list.push(UiChatEntry {
                            role: AiChatRole::Assistant,
                            content: resp.reply,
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
                            actions: Vec::new(),
                        });
                    });
                    on_notify.run((err, true));
                }
            }
        });
    };

    let active_provider = Signal::derive(move || {
        selected_provider
            .get()
            .or_else(|| config.get().map(|c| c.active_provider))
            .unwrap_or(AiProvider::LocalLlm)
    });

    let active_ready = Signal::derive(move || {
        let p = active_provider.get();
        config.get().is_some_and(|c| c.is_provider_ready(p))
    });

    view! {
        <section class="stack">
            <div class="page-header" style="flex-wrap: wrap; gap: 0.75rem;">
                <div>
                    <h1>"AI 어시스턴트"</h1>
                    <p>"로컬 LLM(Ollama·LM Studio) 또는 클라우드 API로 CofeStory 데이터를 대화형으로 관리합니다."</p>
                </div>
                <div class="row" style="gap: 0.45rem; flex-wrap: wrap; align-items: center;">
                    <select
                        id="ai-assistant-provider"
                        aria-label="AI 제공자 선택"
                        prop:value=move || active_provider.get().as_str()
                        on:change=move |ev| {
                            if let Ok(p) = event_target_value(&ev).parse::<AiProvider>() {
                                selected_provider.set(Some(p));
                            }
                        }
                    >
                        {AiProvider::all().into_iter().map(|p| view! {
                            <option value=p.as_str() prop:selected=move || active_provider.get() == p>
                                {p.short_label()}
                            </option>
                        }).collect_view()}
                    </select>
                    {move || config.get().map(|cfg| view! {
                        <span class=if cfg.read_only { "metric-chip warn" } else { "metric-chip positive" }>
                            {if cfg.read_only { "읽기 전용" } else { "읽기·쓰기" }}
                        </span>
                    })}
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

                <form
                    class="ai-chat-form"
                    autocomplete="off"
                    on:submit=move |ev: leptos::ev::SubmitEvent| {
                        ev.prevent_default();
                        send_prompt(input.get_untracked());
                    }
                >
                    <input
                        id="ai-chat-input"
                        type="text"
                        autocomplete="off"
                        placeholder="예: 에티오피아 워카 16g 아이스 레시피 등록해줘"
                        disabled=move || sending.get()
                        prop:value=move || input.get()
                        on:input=move |ev| input.set(event_target_value(&ev))
                    />
                    <button
                        id="btn-ai-send"
                        type="submit"
                        class="btn btn-primary"
                        disabled=move || sending.get() || input.get().trim().is_empty()
                    >
                        {move || if sending.get() { "응답 생성 중..." } else { "전송" }}
                    </button>
                </form>
            </div>
        </section>
    }
}
