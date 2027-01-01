use cofestory_core::{
    AiConfigDto, AiModelOption, AiModelsRequest, AiProvider, AiThinkingLevel,
    DEFAULT_LMSTUDIO_BASE_URL, DEFAULT_LOCAL_MCP_PORT, DEFAULT_OLLAMA_BASE_URL,
    LocalLlmProbeRequest, LocalLlmProbeResponse, UpdateAiConfigRequest, UserPreferences,
    build_http_mcp_snippet, build_mcp_remote_bridge_snippet, build_stdio_mcp_snippet,
    normalize_https_remote_origin, normalize_local_llm_base_url, validate_local_mcp_port,
};
use leptos::prelude::*;

use crate::api::{
    ApiClient, copy_text_to_clipboard, derive_https_remote_origin, derive_pc_mcp_url,
};
use crate::components::combobox::{ComboBox, ComboOption};
use crate::components::info_tip::InfoTip;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SettingsTab {
    LocalPc,
    ExternalCloud,
    InApp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LocalClient {
    ClaudeDesktop,
    ChatGptDesktop,
    GeminiCli,
    Antigravity,
    LocalLlm,
}

impl LocalClient {
    const fn all() -> [Self; 5] {
        [
            Self::ClaudeDesktop,
            Self::ChatGptDesktop,
            Self::GeminiCli,
            Self::Antigravity,
            Self::LocalLlm,
        ]
    }

    const fn label(self) -> &'static str {
        match self {
            Self::ClaudeDesktop => "Claude Desktop",
            Self::ChatGptDesktop => "ChatGPT Desktop",
            Self::GeminiCli => "Gemini CLI",
            Self::Antigravity => "Antigravity",
            Self::LocalLlm => "로컬 LLM",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ExternalClient {
    Claude,
    ChatGpt,
    Gemini,
}

impl ExternalClient {
    const fn all() -> [Self; 3] {
        [Self::Claude, Self::ChatGpt, Self::Gemini]
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Claude => "Claude",
            Self::ChatGpt => "ChatGPT",
            Self::Gemini => "Gemini",
        }
    }
}

#[component]
pub fn AiSettingsSection(
    api: RwSignal<ApiClient>,
    user_prefs: RwSignal<UserPreferences>,
    on_open_ai_assistant: Callback<()>,
    on_notify: Callback<(String, bool)>,
) -> impl IntoView {
    let active_tab = RwSignal::new(SettingsTab::LocalPc);
    let local_client = RwSignal::new(LocalClient::ClaudeDesktop);
    let ext_client = RwSignal::new(ExternalClient::Claude);

    let ai_config = RwSignal::new(Option::<AiConfigDto>::None);
    let ai_busy = RwSignal::new(false);

    // Local MCP HTTP bridge state (desktop app)
    let port_input = RwSignal::new(DEFAULT_LOCAL_MCP_PORT.to_string());

    // External HTTPS & Bearer token state
    let remote_url_input = RwSignal::new(
        user_prefs
            .get_untracked()
            .remote_mcp_url
            .unwrap_or_default(),
    );
    let url_saving = RwSignal::new(false);
    let generated_token_once = RwSignal::new(Option::<String>::None);

    // In-app assistant state
    let selected_provider = RwSignal::new(AiProvider::LocalLlm);
    let local_base_url = RwSignal::new(DEFAULT_OLLAMA_BASE_URL.to_string());
    let model_input = RwSignal::new(AiProvider::LocalLlm.default_model().to_string());
    let thinking_level = RwSignal::new(AiThinkingLevel::Auto);
    let api_key_input = RwSignal::new(String::new());
    let probe_busy = RwSignal::new(false);
    let probe_result = RwSignal::new(Option::<LocalLlmProbeResponse>::None);
    let discovered_models = RwSignal::new(Vec::<AiModelOption>::new());
    let models_busy = RwSignal::new(false);
    let models_status = RwSignal::new(Option::<(String, bool)>::None);

    let fetch_models = move |provider: AiProvider,
                             key_override: Option<String>,
                             base_url_override: Option<String>,
                             notify_on_result: bool| {
        if models_busy.get_untracked() {
            return;
        }
        let client = api.get_untracked();
        models_busy.set(true);
        models_status.set(None);
        leptos::task::spawn_local(async move {
            let res = client
                .list_ai_models(&AiModelsRequest {
                    provider,
                    api_key: key_override,
                    base_url: base_url_override,
                })
                .await;
            let _ = models_busy.try_set(false);
            // Ignore stale results if user switched provider while fetching
            if selected_provider.get_untracked() != provider {
                return;
            }
            match res {
                Ok(resp) => {
                    let is_err = !resp.ok;
                    let msg = resp.message.clone();
                    if resp.ok {
                        if model_input.get_untracked().trim().is_empty()
                            && let Some(first) = resp.models.first()
                        {
                            let _ = model_input.try_set(first.id.clone());
                        }
                        let _ = discovered_models.try_set(resp.models);
                    }
                    let _ = models_status.try_set(Some((msg.clone(), is_err)));
                    if notify_on_result {
                        on_notify.run((msg, is_err));
                    }
                }
                Err(err) => {
                    let _ = models_status.try_set(Some((err.clone(), true)));
                    if notify_on_result {
                        on_notify.run((err, true));
                    }
                }
            }
        });
    };

    let apply_config = move |cfg: AiConfigDto| {
        let _ = port_input.try_set(cfg.local_mcp_port.to_string());
        let _ = local_base_url.try_set(cfg.local_llm_base_url.clone());
        let _ = thinking_level.try_set(cfg.thinking_level);
        let p = selected_provider.get_untracked();
        let _ = model_input.try_set(cfg.model_for(p).to_string());
        let _ = ai_config.try_set(Some(cfg));
    };

    let load_config = move || {
        let client = api.get_untracked();
        leptos::task::spawn_local(async move {
            match client.get_ai_config().await {
                Ok(cfg) => {
                    let active_p = cfg.active_provider;
                    let has_key = cfg.has_key_for(active_p);
                    let _ = selected_provider.try_set(active_p);
                    let _ = port_input.try_set(cfg.local_mcp_port.to_string());
                    let _ = local_base_url.try_set(cfg.local_llm_base_url.clone());
                    let _ = thinking_level.try_set(cfg.thinking_level);
                    let _ = model_input.try_set(cfg.model_for(active_p).to_string());
                    let _ = ai_config.try_set(Some(cfg));
                    if !active_p.is_local() && has_key {
                        fetch_models(active_p, None, None, false);
                    }
                }
                Err(err) => on_notify.run((err, true)),
            }
        });
    };

    Effect::new(move |_| {
        let _ = api.get();
        load_config();
    });

    Effect::new(move |_| {
        let saved = user_prefs.get().remote_mcp_url.unwrap_or_default();
        if !saved.is_empty() && remote_url_input.get_untracked().trim().is_empty() {
            let _ = remote_url_input.try_set(saved);
        }
    });

    let copy_snippet = move |text: String, ok_msg: &'static str| {
        leptos::task::spawn_local(async move {
            match copy_text_to_clipboard(&text).await {
                Ok(()) => on_notify.run((ok_msg.to_string(), false)),
                Err(err) => on_notify.run((err, true)),
            }
        });
    };

    let on_toggle_read_only = move |ev: leptos::ev::Event| {
        let checked = event_target_checked(&ev);
        let client = api.get_untracked();
        ai_busy.set(true);
        leptos::task::spawn_local(async move {
            let res = client
                .update_ai_config(&UpdateAiConfigRequest {
                    read_only: Some(checked),
                    ..Default::default()
                })
                .await;
            let _ = ai_busy.try_set(false);
            match res {
                Ok(cfg) => {
                    apply_config(cfg);
                    let msg = if checked {
                        "AI 읽기 전용 모드를 켰습니다. 이제 생성·수정이 차단됩니다."
                    } else {
                        "AI 읽기·쓰기 모드를 켰습니다. (삭제는 항상 비활성화)"
                    };
                    on_notify.run((msg.to_string(), false));
                }
                Err(err) => on_notify.run((err, true)),
            }
        });
    };

    let on_toggle_local_mcp = move |ev: leptos::ev::Event| {
        let checked = event_target_checked(&ev);
        let port = port_input
            .get_untracked()
            .trim()
            .parse::<u16>()
            .ok()
            .and_then(|p| validate_local_mcp_port(p).ok())
            .unwrap_or(DEFAULT_LOCAL_MCP_PORT);
        let client = api.get_untracked();
        ai_busy.set(true);
        leptos::task::spawn_local(async move {
            let res = client
                .update_ai_config(&UpdateAiConfigRequest {
                    local_mcp_enabled: Some(checked),
                    local_mcp_port: Some(port),
                    ..Default::default()
                })
                .await;
            let _ = ai_busy.try_set(false);
            match res {
                Ok(cfg) => {
                    let err_opt = cfg.runtime.local_mcp_error.clone();
                    let running = cfg.runtime.local_mcp_running;
                    apply_config(cfg);
                    if let Some(err) = err_opt {
                        on_notify.run((err, true));
                    } else if running {
                        on_notify.run((
                            format!("로컬 MCP 서버를 127.0.0.1:{port}에서 시작했습니다."),
                            false,
                        ));
                    } else {
                        on_notify.run(("로컬 MCP 서버를 중지했습니다.".to_string(), false));
                    }
                }
                Err(err) => on_notify.run((err, true)),
            }
        });
    };

    let on_apply_local_port = move |_| {
        let parsed = match port_input
            .get_untracked()
            .trim()
            .parse::<u16>()
            .ok()
            .and_then(|p| validate_local_mcp_port(p).ok())
        {
            Some(p) => p,
            None => {
                on_notify.run(("포트 번호는 1024~65535 사이여야 합니다.".to_string(), true));
                return;
            }
        };
        let currently_on = ai_config
            .get_untracked()
            .is_some_and(|c| c.local_mcp_enabled);
        let client = api.get_untracked();
        ai_busy.set(true);
        leptos::task::spawn_local(async move {
            let res = client
                .update_ai_config(&UpdateAiConfigRequest {
                    local_mcp_enabled: Some(currently_on),
                    local_mcp_port: Some(parsed),
                    ..Default::default()
                })
                .await;
            let _ = ai_busy.try_set(false);
            match res {
                Ok(cfg) => {
                    let err_opt = cfg.runtime.local_mcp_error.clone();
                    apply_config(cfg);
                    if let Some(err) = err_opt {
                        on_notify.run((err, true));
                    } else {
                        on_notify.run((format!("로컬 MCP 포트 {parsed} 적용 완료"), false));
                    }
                }
                Err(err) => on_notify.run((err, true)),
            }
        });
    };

    let on_generate_token = move |_| {
        if ai_busy.get_untracked() {
            return;
        }
        let client = api.get_untracked();
        ai_busy.set(true);
        leptos::task::spawn_local(async move {
            let res = client.generate_ai_remote_token().await;
            let _ = ai_busy.try_set(false);
            match res {
                Ok(generated) => {
                    let _ = generated_token_once.try_set(Some(generated.token));
                    apply_config(generated.config);
                    on_notify.run((
                        "새 원격 Bearer 토큰을 발급했습니다. 지금 복사해 보관하세요.".to_string(),
                        false,
                    ));
                }
                Err(err) => on_notify.run((err, true)),
            }
        });
    };

    let on_delete_token = move |_| {
        if ai_busy.get_untracked() {
            return;
        }
        let client = api.get_untracked();
        ai_busy.set(true);
        leptos::task::spawn_local(async move {
            let res = client.delete_ai_remote_token().await;
            let _ = ai_busy.try_set(false);
            match res {
                Ok(cfg) => {
                    let _ = generated_token_once.try_set(None);
                    apply_config(cfg);
                    on_notify.run(("원격 Bearer 토큰을 삭제했습니다.".to_string(), false));
                }
                Err(err) => on_notify.run((err, true)),
            }
        });
    };

    let on_select_provider = move |p: AiProvider| {
        selected_provider.set(p);
        api_key_input.set(String::new());
        probe_result.set(None);
        discovered_models.set(Vec::new());
        models_status.set(None);
        if let Some(cfg) = ai_config.get_untracked() {
            model_input.set(cfg.model_for(p).to_string());
            if !p.is_local() && cfg.has_key_for(p) {
                fetch_models(p, None, None, false);
            }
        } else {
            model_input.set(p.default_model().to_string());
        }
    };

    let model_combo_options = Signal::derive(move || {
        let p = selected_provider.get();
        let list = discovered_models.get();
        if list.is_empty() {
            vec![ComboOption {
                value: p.default_model().to_string(),
                badge: Some("기본값".to_string()),
            }]
        } else {
            list.into_iter()
                .map(|m| ComboOption {
                    value: m.id,
                    badge: m.display_name,
                })
                .collect()
        }
    });

    let on_probe_local = move |_| {
        if probe_busy.get_untracked() {
            return;
        }
        let raw_url = local_base_url.get_untracked();
        let norm_url = match normalize_local_llm_base_url(&raw_url) {
            Ok(u) => u,
            Err(_) => {
                on_notify.run((
                    "올바른 http:// 또는 https:// 주소를 입력해 주세요.".to_string(),
                    true,
                ));
                return;
            }
        };
        let key_opt = {
            let k = api_key_input.get_untracked();
            let t = k.trim();
            if t.is_empty() {
                None
            } else {
                Some(t.to_string())
            }
        };
        let client = api.get_untracked();
        probe_busy.set(true);
        probe_result.set(None);
        leptos::task::spawn_local(async move {
            let res = client
                .probe_local_llm(&LocalLlmProbeRequest {
                    base_url: norm_url,
                    api_key: key_opt,
                })
                .await;
            let _ = probe_busy.try_set(false);
            match res {
                Ok(pr) => {
                    let is_err = !pr.reachable;
                    let msg = pr.message.clone();
                    if pr.reachable {
                        let opts: Vec<AiModelOption> = pr
                            .models
                            .iter()
                            .map(|id| AiModelOption {
                                id: id.clone(),
                                display_name: None,
                            })
                            .collect();
                        let _ = discovered_models.try_set(opts);
                    }
                    let _ = probe_result.try_set(Some(pr));
                    on_notify.run((msg, is_err));
                }
                Err(err) => on_notify.run((err, true)),
            }
        });
    };

    let on_save_provider = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if ai_busy.get_untracked() {
            return;
        }
        let p = selected_provider.get_untracked();
        let model = model_input.get_untracked();
        let t_level = thinking_level.get_untracked();
        let base_url_opt = if p.is_local() {
            let raw = local_base_url.get_untracked();
            match normalize_local_llm_base_url(&raw) {
                Ok(u) => Some(u),
                Err(_) => {
                    on_notify.run((
                        "로컬 LLM 주소는 http:// 또는 https://로 시작해야 합니다.".to_string(),
                        true,
                    ));
                    return;
                }
            }
        } else {
            None
        };
        let key_opt = {
            let k = api_key_input.get_untracked();
            let t = k.trim();
            if t.is_empty() {
                None
            } else {
                Some(t.to_string())
            }
        };
        let key_was_supplied = key_opt.is_some();
        let base_for_fetch = base_url_opt.clone();
        let client = api.get_untracked();
        ai_busy.set(true);
        leptos::task::spawn_local(async move {
            let res = client
                .update_ai_config(&UpdateAiConfigRequest {
                    active_provider: Some(p),
                    model: Some(model),
                    thinking_level: Some(t_level),
                    local_llm_base_url: base_url_opt,
                    api_key: key_opt,
                    key_provider: Some(p),
                    ..Default::default()
                })
                .await;
            let _ = ai_busy.try_set(false);
            match res {
                Ok(cfg) => {
                    let has_key = cfg.has_key_for(p);
                    let _ = api_key_input.try_set(String::new());
                    apply_config(cfg);
                    on_notify.run((format!("{} 설정을 저장했습니다.", p.short_label()), false));
                    if key_was_supplied || (!p.is_local() && has_key) {
                        fetch_models(p, None, base_for_fetch, key_was_supplied);
                    }
                }
                Err(err) => on_notify.run((err, true)),
            }
        });
    };

    view! {
        <div id="ai-settings-card" class="card stack ai-settings-card">
            // Compact Header
            <div class="row-between" style="flex-wrap: wrap; gap: 0.5rem;">
                <h2 class="card-title">"AI 연동"</h2>
                <div class="metric-strip">
                    {move || ai_config.get().map(|cfg| view! {
                        <span class=if cfg.read_only { "metric-chip warn" } else { "metric-chip positive" }>
                            {if cfg.read_only { "읽기 전용" } else { "읽기·쓰기" }}
                        </span>
                        {cfg.runtime.local_mcp_running.then(|| view! {
                            <span class="metric-chip positive">"로컬 MCP 활성"</span>
                        })}
                        <span class="metric-chip">{cfg.secret_storage_backend}</span>
                    })}
                </div>
            </div>

            // Global Read-only Permission Toggle
            <div class="ai-switch-row">
                <div class="row" style="gap: 0.35rem;">
                    <strong class="ai-switch-title">"읽기 전용 모드"</strong>
                    <InfoTip
                        id="tip-ai-read-only"
                        label="읽기 전용 모드 설명"
                        text="켜면 PC·외부·앱 내 모든 AI가 조회만 할 수 있습니다. 삭제는 항상 비활성화됩니다."
                    />
                </div>
                <label class="ai-toggle-switch" aria-label="AI 읽기 전용 모드">
                    <input
                        id="ai-read-only-toggle"
                        type="checkbox"
                        role="switch"
                        disabled=move || ai_busy.get()
                        prop:checked=move || ai_config.get().is_some_and(|c| c.read_only)
                        on:change=on_toggle_read_only
                    />
                    <span class="ai-toggle-track"></span>
                </label>
            </div>

            // 3-Tab Segmented Control
            <div class="ai-segmented-tabs" role="tablist" aria-label="AI 연동 방식">
                <button
                    id="ai-tab-local"
                    type="button"
                    role="tab"
                    class=move || if active_tab.get() == SettingsTab::LocalPc { "ai-seg-tab active" } else { "ai-seg-tab" }
                    aria-selected=move || if active_tab.get() == SettingsTab::LocalPc { "true" } else { "false" }
                    on:click=move |_| active_tab.set(SettingsTab::LocalPc)
                >
                    "PC 클라이언트"
                </button>
                <button
                    id="ai-tab-external"
                    type="button"
                    role="tab"
                    class=move || if active_tab.get() == SettingsTab::ExternalCloud { "ai-seg-tab active" } else { "ai-seg-tab" }
                    aria-selected=move || if active_tab.get() == SettingsTab::ExternalCloud { "true" } else { "false" }
                    on:click=move |_| active_tab.set(SettingsTab::ExternalCloud)
                >
                    "외부 클라이언트"
                </button>
                <button
                    id="ai-tab-inapp"
                    type="button"
                    role="tab"
                    class=move || if active_tab.get() == SettingsTab::InApp { "ai-seg-tab active" } else { "ai-seg-tab" }
                    aria-selected=move || if active_tab.get() == SettingsTab::InApp { "true" } else { "false" }
                    on:click=move |_| active_tab.set(SettingsTab::InApp)
                >
                    "앱 내 어시스턴트"
                </button>
            </div>

            // Tab 1: PC Local Clients
            <Show when=move || active_tab.get() == SettingsTab::LocalPc>
                <div class="sub-panel stack" style="gap: 0.85rem;" role="tabpanel" aria-labelledby="ai-tab-local">
                    {move || {
                        let cfg = ai_config.get();
                        let is_desktop = cfg.as_ref().is_some_and(|c| c.runtime.is_desktop_app);
                        let running = cfg.as_ref().is_some_and(|c| c.runtime.local_mcp_running);
                        let mcp_url = derive_pc_mcp_url(
                            &api.get(),
                            cfg.as_ref().and_then(|c| c.runtime.local_mcp_url.as_deref()),
                            &port_input.get(),
                        );
                        let mcp_err = cfg.as_ref().and_then(|c| c.runtime.local_mcp_error.clone());
                        let mcp_url_copy = mcp_url.clone();
                        let (bridge_title, bridge_hint) = if is_desktop {
                            (
                                "로컬 MCP HTTP 브리지",
                                "127.0.0.1 전용이라 PC 외부로 노출되지 않습니다. HTTP MCP를 지원하는 로컬 클라이언트 연결에 사용하세요.",
                            )
                        } else {
                            (
                                "내부망 MCP HTTP 엔드포인트",
                                "localhost 및 내부망(192.168.x.x · 10.x.x.x · 172.16~31.x.x · .local 등)에서 HTTP로 바로 연결할 수 있습니다.",
                            )
                        };

                        view! {
                            <div class="ai-bridge-bar stack" style="gap: 0.5rem;">
                                <div class="row-between" style="flex-wrap: wrap; gap: 0.5rem;">
                                    <div class="row" style="gap: 0.35rem;">
                                        <strong class="ai-switch-title">{bridge_title}</strong>
                                        <InfoTip
                                            id="tip-ai-bridge"
                                            label="MCP HTTP 연결 설명"
                                            text=bridge_hint
                                        />
                                    </div>
                                    {if is_desktop {
                                        view! {
                                            <label class="ai-toggle-switch" aria-label="로컬 MCP HTTP 서버">
                                                <input
                                                    id="ai-local-mcp-toggle"
                                                    type="checkbox"
                                                    role="switch"
                                                    disabled=move || ai_busy.get()
                                                    prop:checked=move || ai_config.get().is_some_and(|c| c.local_mcp_enabled)
                                                    on:change=on_toggle_local_mcp
                                                />
                                                <span class="ai-toggle-track"></span>
                                            </label>
                                        }.into_any()
                                    } else {
                                        view! {
                                            <span class="metric-chip positive">"자동 실행 중"</span>
                                        }.into_any()
                                    }}
                                </div>

                                <div class="row" style="flex-wrap: wrap; gap: 0.45rem; align-items: center;">
                                    {is_desktop.then(|| view! {
                                        <input
                                            id="ai-local-mcp-port"
                                            type="number"
                                            min="1024"
                                            max="65535"
                                            style="width: 96px;"
                                            aria-label="로컬 MCP 포트"
                                            prop:value=move || port_input.get()
                                            on:input=move |ev| port_input.set(event_target_value(&ev))
                                        />
                                        <button
                                            type="button"
                                            class="btn btn-sm"
                                            disabled=move || ai_busy.get()
                                            on:click=on_apply_local_port
                                        >
                                            "포트 적용"
                                        </button>
                                    })}
                                    <code class="copy-snippet-inline" style="flex: 1 1 200px;">{mcp_url}</code>
                                    <button
                                        type="button"
                                        class="btn btn-sm"
                                        disabled=is_desktop && !running
                                        on:click=move |_| copy_snippet(mcp_url_copy.clone(), "로컬 MCP URL을 복사했습니다.")
                                    >
                                        "URL 복사"
                                    </button>
                                </div>

                                {mcp_err.map(|e| view! {
                                    <span class="hint-warn">{e}</span>
                                })}
                            </div>
                        }
                    }}

                    <div class="ai-pill-bar" role="group" aria-label="PC AI 클라이언트 선택">
                        {LocalClient::all().into_iter().map(|c| {
                            view! {
                                <button
                                    type="button"
                                    class=move || if local_client.get() == c { "ai-pill active" } else { "ai-pill" }
                                    on:click=move |_| local_client.set(c)
                                >
                                    {c.label()}
                                </button>
                            }
                        }).collect_view()}
                    </div>

                    {move || {
                        let cfg = ai_config.get();
                        let exe = cfg
                            .as_ref()
                            .map(|c| c.runtime.executable_path.as_str())
                            .filter(|s| !s.is_empty())
                            .unwrap_or("cofestory-server");
                        let db = cfg
                            .as_ref()
                            .map(|c| c.runtime.db_path.as_str())
                            .filter(|s| !s.is_empty())
                            .unwrap_or("./data/cofestory.db");
                        let is_desktop = cfg.as_ref().is_some_and(|c| c.runtime.is_desktop_app);
                        let has_token = cfg
                            .as_ref()
                            .is_some_and(|c| c.runtime.has_remote_api_token);
                        let include_auth = !is_desktop && has_token;
                        let mcp_url = derive_pc_mcp_url(
                            &api.get(),
                            cfg.as_ref().and_then(|c| c.runtime.local_mcp_url.as_deref()),
                            &port_input.get(),
                        );
                        let openapi_url = format!("{}/api/openapi.json", mcp_url.trim_end_matches("/mcp"));

                        let (title, hint, snippet, copy_msg) = match local_client.get() {
                            LocalClient::ClaudeDesktop if is_desktop => (
                                "Claude Desktop — MCP (stdio)",
                                "claude_desktop_config.json 파일에 아래 설정을 붙여넣고 앱을 다시 시작하세요.",
                                build_stdio_mcp_snippet(exe, db),
                                "Claude Desktop MCP 설정을 복사했습니다.",
                            ),
                            LocalClient::ClaudeDesktop => (
                                "Claude Desktop — MCP (내부망 HTTP 브리지)",
                                "PC의 claude_desktop_config.json에 추가하고 앱을 다시 시작하세요. (Node.js 필요)",
                                build_mcp_remote_bridge_snippet(&mcp_url, has_token),
                                "Claude Desktop MCP 설정을 복사했습니다.",
                            ),
                            LocalClient::ChatGptDesktop if is_desktop => (
                                "ChatGPT Desktop — MCP (stdio)",
                                "ChatGPT Desktop의 MCP 설정에 아래 JSON을 추가하거나, 로컬 브리지를 켜서 OpenAPI 스펙을 연결하세요.",
                                build_stdio_mcp_snippet(exe, db),
                                "ChatGPT Desktop MCP 설정을 복사했습니다.",
                            ),
                            LocalClient::ChatGptDesktop => (
                                "ChatGPT Desktop — MCP (내부망 HTTP 브리지)",
                                "PC의 ChatGPT Desktop MCP 설정에 추가하거나 OpenAPI 스펙 URL을 연결하세요.",
                                build_mcp_remote_bridge_snippet(&mcp_url, has_token),
                                "ChatGPT Desktop MCP 설정을 복사했습니다.",
                            ),
                            LocalClient::GeminiCli => (
                                "Gemini CLI — MCP (HTTP / stdio)",
                                "~/.gemini/settings.json에 추가하세요. 로컬 MCP 브리지가 꺼져 있다면 stdio 방식을 사용할 수 있습니다.",
                                build_http_mcp_snippet(&mcp_url, "httpUrl", include_auth),
                                "Gemini CLI MCP 설정을 복사했습니다.",
                            ),
                            LocalClient::Antigravity => (
                                "Antigravity — MCP (HTTP)",
                                "Antigravity MCP 설정 파일(mcp_config.json)에 아래 내용을 추가하세요.",
                                build_http_mcp_snippet(&mcp_url, "serverUrl", include_auth),
                                "Antigravity MCP 설정을 복사했습니다.",
                            ),
                            LocalClient::LocalLlm => (
                                "로컬 LLM (LM Studio · Open WebUI · AnythingLLM)",
                                "LM Studio의 mcp.json에 붙여넣거나 Open WebUI 도구 서버에 OpenAPI URL을 등록하세요.",
                                format!(
                                    "{}\n\n// Open WebUI OpenAPI URL:\n// {openapi_url}",
                                    build_http_mcp_snippet(&mcp_url, "url", include_auth)
                                ),
                                "로컬 LLM MCP 설정을 복사했습니다.",
                            ),
                        };
                        let running = cfg.as_ref().is_some_and(|c| c.runtime.local_mcp_running);
                        let uses_http = matches!(
                            local_client.get(),
                            LocalClient::GeminiCli | LocalClient::Antigravity | LocalClient::LocalLlm
                        );
                        let needs_bridge_hint = is_desktop && !running && uses_http;
                        let snip_copy = snippet.clone();

                        view! {
                            <div class="copy-snippet-box">
                                <div class="row-between" style="gap: 0.5rem; flex-wrap: wrap;">
                                    <div class="row" style="gap: 0.35rem;">
                                        <span class="copy-snippet-label">{title}</span>
                                        <InfoTip
                                            id="tip-ai-snippet"
                                            label="클라이언트 설정 방법"
                                            text=hint
                                        />
                                    </div>
                                    <button
                                        type="button"
                                        class="btn btn-sm btn-primary"
                                        on:click=move |_| copy_snippet(snip_copy.clone(), copy_msg)
                                    >
                                        "복사"
                                    </button>
                                </div>
                                {include_auth.then(|| view! {
                                    <span class="hint">"<YOUR_COFESTORY_API_TOKEN>을 발급한 Bearer 토큰으로 바꾸세요."</span>
                                })}
                                {needs_bridge_hint.then(|| view! {
                                    <span class="hint-warn">"먼저 위의 로컬 MCP HTTP 브리지를 켜 주세요."</span>
                                })}
                                <pre class="copy-snippet-pre"><code>{snippet}</code></pre>
                            </div>
                        }
                    }}
                </div>
            </Show>

            // Tab 2: External / Cloud Clients
            <Show when=move || active_tab.get() == SettingsTab::ExternalCloud>
                <div class="sub-panel stack" style="gap: 0.85rem;" role="tabpanel" aria-labelledby="ai-tab-external">
                    <form
                        class="copy-snippet-box"
                        autocomplete="off"
                        on:submit=move |ev: leptos::ev::SubmitEvent| {
                            ev.prevent_default();
                            if url_saving.get_untracked() {
                                return;
                            }
                            let raw = remote_url_input.get_untracked();
                            let norm = match normalize_https_remote_origin(&raw) {
                                Ok(u) => u,
                                Err(_) => {
                                    on_notify.run((
                                        "외부 연결 주소는 https://로 시작해야 합니다.".to_string(),
                                        true,
                                    ));
                                    return;
                                }
                            };
                            let mut prefs = user_prefs.get_untracked();
                            prefs.remote_mcp_url = Some(norm.clone());
                            let client = api.get_untracked();
                            url_saving.set(true);
                            leptos::task::spawn_local(async move {
                                let res = client.save_user_preferences(&prefs).await;
                                let _ = url_saving.try_set(false);
                                match res {
                                    Ok(saved) => {
                                        let _ = remote_url_input.try_set(norm);
                                        let _ = user_prefs.try_set(saved);
                                        on_notify.run(("외부 HTTPS 주소를 저장했습니다.".to_string(), false));
                                    }
                                    Err(err) => on_notify.run((err, true)),
                                }
                            });
                        }
                    >
                        <div class="row" style="gap: 0.35rem;">
                            <label class="copy-snippet-label" for="mcp-public-https-url">
                                "공개 HTTPS 주소 (필수)"
                            </label>
                            <InfoTip
                                id="tip-ai-public-url"
                                label="공개 HTTPS 주소 설명"
                                text="외부 AI는 HTTPS로만 접속할 수 있습니다. 저장한 주소로 아래 연결 URL이 만들어집니다."
                            />
                        </div>
                        <div class="row" style="flex-wrap: wrap; gap: 0.45rem; align-items: stretch;">
                            <input
                                id="mcp-public-https-url"
                                type="url"
                                style="flex: 1 1 220px; min-width: 0; width: auto;"
                                autocomplete="off"
                                placeholder="https://coffee.example.com"
                                prop:value=move || remote_url_input.get()
                                on:input=move |ev| remote_url_input.set(event_target_value(&ev))
                            />
                            <button type="submit" class="btn btn-primary btn-sm" disabled=move || url_saving.get()>
                                "저장"
                            </button>
                            <Show when=move || user_prefs.get().remote_mcp_url.is_some()>
                                <button
                                    type="button"
                                    class="btn btn-sm"
                                    disabled=move || url_saving.get()
                                    on:click=move |_| {
                                        let mut prefs = user_prefs.get_untracked();
                                        prefs.remote_mcp_url = None;
                                        let client = api.get_untracked();
                                        url_saving.set(true);
                                        leptos::task::spawn_local(async move {
                                            let res = client.save_user_preferences(&prefs).await;
                                            let _ = url_saving.try_set(false);
                                            match res {
                                                Ok(saved) => {
                                                    let _ = remote_url_input.try_set(String::new());
                                                    let _ = user_prefs.try_set(saved);
                                                    on_notify.run(("외부 HTTPS 주소를 초기화했습니다.".to_string(), false));
                                                }
                                                Err(err) => on_notify.run((err, true)),
                                            }
                                        });
                                    }
                                >
                                    "초기화"
                                </button>
                            </Show>
                        </div>
                    </form>

                    // Bearer token management
                    <div class="copy-snippet-box">
                        <div class="row-between" style="flex-wrap: wrap; gap: 0.5rem;">
                            <div class="row" style="gap: 0.45rem; align-items: center; flex-wrap: wrap;">
                                <span class="copy-snippet-label">"Bearer 토큰"</span>
                                <InfoTip
                                    id="tip-ai-bearer"
                                    label="Bearer 토큰 설명"
                                    text="외부 AI 클라이언트의 인증에 사용합니다. 보안상 발급 직후 한 번만 표시되며, 재발급하면 이전 토큰은 사용할 수 없습니다."
                                />
                                {move || match ai_config.get().map(|c| c.runtime) {
                                    Some(rt) if rt.remote_token_from_env => view! {
                                        <span class="metric-chip positive">"환경변수 설정됨"</span>
                                    }.into_any(),
                                    Some(rt) if rt.has_remote_api_token => view! {
                                        <span class="metric-chip positive">"토큰 설정됨"</span>
                                    }.into_any(),
                                    _ => view! {
                                        <span class="metric-chip warn">"미설정 (발급 권장)"</span>
                                    }.into_any(),
                                }}
                            </div>
                            <div class="row" style="gap: 0.4rem; flex-wrap: wrap;">
                                <button
                                    id="btn-ai-gen-token"
                                    type="button"
                                    class="btn btn-sm"
                                    disabled=move || ai_busy.get()
                                    on:click=on_generate_token
                                >
                                    {move || if ai_config.get().is_some_and(|c| c.runtime.has_remote_api_token) { "토큰 재발급" } else { "토큰 생성" }}
                                </button>
                                <Show when=move || ai_config.get().is_some_and(|c| c.runtime.has_remote_api_token && !c.runtime.remote_token_from_env)>
                                    <button
                                        type="button"
                                        class="btn btn-sm btn-danger"
                                        disabled=move || ai_busy.get()
                                        on:click=on_delete_token
                                    >
                                        "삭제"
                                    </button>
                                </Show>
                            </div>
                        </div>
                        {move || generated_token_once.get().map(|tok| {
                            let tok_copy = tok.clone();
                            view! {
                                <div class="ai-token-once-box stack" style="gap: 0.4rem;">
                                    <span class="hint" style="margin: 0;">"한 번만 표시됩니다. 지금 복사해 보관하세요."</span>
                                    <div class="row" style="gap: 0.45rem; flex-wrap: wrap; align-items: center;">
                                        <code class="copy-snippet-inline" style="flex: 1 1 200px;">{tok}</code>
                                        <button
                                            type="button"
                                            class="btn btn-sm btn-primary"
                                            on:click=move |_| copy_snippet(tok_copy.clone(), "Bearer 토큰을 복사했습니다.")
                                        >
                                            "복사"
                                        </button>
                                        <button
                                            type="button"
                                            class="btn btn-sm"
                                            on:click=move |_| generated_token_once.set(None)
                                        >
                                            "닫기"
                                        </button>
                                    </div>
                                </div>
                            }
                        })}
                    </div>

                    // Client selector pills
                    <div class="ai-pill-bar" role="group" aria-label="외부 AI 클라이언트 선택">
                        {ExternalClient::all().into_iter().map(|c| {
                            view! {
                                <button
                                    type="button"
                                    class=move || if ext_client.get() == c { "ai-pill active" } else { "ai-pill" }
                                    on:click=move |_| ext_client.set(c)
                                >
                                    {c.label()}
                                </button>
                            }
                        }).collect_view()}
                    </div>

                    {move || {
                        let env_pub = ai_config
                            .get()
                            .and_then(|c| c.runtime.public_url_from_env);
                        let saved_url = user_prefs.get().remote_mcp_url;
                        let (origin, needs_https_hint) = derive_https_remote_origin(
                            &api.get(),
                            saved_url.as_deref(),
                            env_pub.as_deref(),
                        );
                        let mcp_url = format!("{origin}/mcp");
                        let openapi_url = format!("{origin}/api/openapi.json");
                        let mcp_copy = mcp_url.clone();
                        let oa_copy = openapi_url.clone();

                        view! {
                            <div class="copy-snippet-box">
                                {match ext_client.get() {
                                    ExternalClient::Claude => view! {
                                        <div class="row-between" style="gap: 0.5rem; flex-wrap: wrap;">
                                            <div class="row" style="gap: 0.4rem; align-items: center;">
                                                <span class="copy-snippet-label">"Claude 원격 MCP 커넥터 URL"</span>
                                                <InfoTip
                                                    id="tip-ai-ext-claude"
                                                    label="Claude 연결 방법"
                                                    text="claude.ai → 설정 → 커넥터 → '커스텀 커넥터 추가'에 붙여넣고 Bearer 토큰을 입력하세요."
                                                />
                                                <span class="metric-chip positive">"HTTPS 필수"</span>
                                            </div>
                                            <button type="button" class="btn btn-sm btn-primary" on:click=move |_| copy_snippet(mcp_copy.clone(), "원격 MCP URL을 복사했습니다.")>"복사"</button>
                                        </div>
                                        <code id="remote-mcp-url-value" class="copy-snippet-inline">{mcp_url}</code>
                                    }.into_any(),
                                    ExternalClient::ChatGpt => view! {
                                        <div class="row-between" style="gap: 0.5rem; flex-wrap: wrap;">
                                            <div class="row" style="gap: 0.4rem; align-items: center;">
                                                <span class="copy-snippet-label">"ChatGPT Actions — OpenAPI 3.1 URL"</span>
                                                <InfoTip
                                                    id="tip-ai-ext-chatgpt"
                                                    label="ChatGPT 연결 방법"
                                                    text="Custom GPT 편집 → Actions → 'Import from URL'에 붙여넣고 Authentication을 Bearer로 설정하세요."
                                                />
                                                <span class="metric-chip positive">"HTTPS 필수"</span>
                                            </div>
                                            <button type="button" class="btn btn-sm btn-primary" on:click=move |_| copy_snippet(oa_copy.clone(), "OpenAPI URL을 복사했습니다.")>"복사"</button>
                                        </div>
                                        <code id="openapi-url-value" class="copy-snippet-inline">{openapi_url}</code>
                                        <div class="row-between" style="gap: 0.5rem; flex-wrap: wrap; margin-top: 0.35rem;">
                                            <span class="copy-snippet-label" style="font-size: 0.78rem;">"MCP URL (Streamable HTTP 지원 시)"</span>
                                            <button type="button" class="btn btn-sm" on:click=move |_| copy_snippet(mcp_copy.clone(), "원격 MCP URL을 복사했습니다.")>"복사"</button>
                                        </div>
                                        <code class="copy-snippet-inline">{mcp_url}</code>
                                    }.into_any(),
                                    ExternalClient::Gemini => view! {
                                        <div class="row-between" style="gap: 0.5rem; flex-wrap: wrap;">
                                            <div class="row" style="gap: 0.4rem; align-items: center;">
                                                <span class="copy-snippet-label">"Gemini / MCP 확장 원격 URL"</span>
                                                <InfoTip
                                                    id="tip-ai-ext-gemini"
                                                    label="Gemini 연결 방법"
                                                    text="Gemini 앱은 직접 MCP URL 대신 '앱 내 어시스턴트 → Gemini' API 연동을 권장합니다. OpenAPI가 필요하면 아래 주소를 사용하세요."
                                                />
                                                <span class="metric-chip positive">"HTTPS 필수"</span>
                                            </div>
                                            <button type="button" class="btn btn-sm btn-primary" on:click=move |_| copy_snippet(mcp_copy.clone(), "원격 MCP URL을 복사했습니다.")>"복사"</button>
                                        </div>
                                        <code class="copy-snippet-inline">{mcp_url}</code>
                                        <div class="row-between" style="gap: 0.5rem; flex-wrap: wrap; margin-top: 0.25rem;">
                                            <span class="copy-snippet-label" style="font-size: 0.78rem;">"OpenAPI 3.1 URL"</span>
                                            <button type="button" class="btn btn-sm" on:click=move |_| copy_snippet(oa_copy.clone(), "OpenAPI URL을 복사했습니다.")>"복사"</button>
                                        </div>
                                        <code class="copy-snippet-inline">{openapi_url}</code>
                                    }.into_any(),
                                }}
                                {needs_https_hint.then(|| view! {
                                    <span class="hint-warn">"위에 공개 HTTPS 주소를 먼저 저장하세요."</span>
                                })}
                            </div>
                        }
                    }}

                    <details class="detail-disclosure">
                        <summary>"NAS / Docker HTTPS 설정 안내"</summary>
                        <div class="detail-disclosure-body stack" style="gap: 0.4rem; font-size: 0.85rem;">
                            <ul style="margin: 0; padding-inline-start: 1.2rem; display: flex; flex-direction: column; gap: 0.25rem;">
                                <li>"자체 TLS: COFESTORY_TLS_CERT_PATH, COFESTORY_TLS_KEY_PATH 지정"</li>
                                <li>"리버스 프록시(Caddy/Nginx/Cloudflare Tunnel): X-Forwarded-Proto: https 전달"</li>
                                <li>"인증: COFESTORY_API_TOKEN 환경변수 또는 위 '토큰 생성' 사용"</li>
                            </ul>
                        </div>
                    </details>
                </div>
            </Show>

            // Tab 3: In-App Assistant Providers
            <Show when=move || active_tab.get() == SettingsTab::InApp>
                <form class="sub-panel stack" style="gap: 0.85rem;" autocomplete="off" role="tabpanel" aria-labelledby="ai-tab-inapp" on:submit=on_save_provider>
                    <div class="ai-pill-bar" role="group" aria-label="앱 내 AI 제공자 선택">
                        {AiProvider::all().into_iter().map(|p| {
                            view! {
                                <button
                                    type="button"
                                    class=move || if selected_provider.get() == p { "ai-pill active" } else { "ai-pill" }
                                    on:click=move |_| on_select_provider(p)
                                >
                                    {move || ai_config.get().is_some_and(|c| c.is_provider_ready(p)).then(|| view! {
                                        <span class="ai-ready-dot" aria-hidden="true"></span>
                                    })}
                                    {p.short_label()}
                                </button>
                            }
                        }).collect_view()}
                    </div>

                    <Show when=move || selected_provider.get().is_local()>
                        <div class="row" style="flex-wrap: wrap; gap: 0.4rem; align-items: center;">
                            <span class="hint" style="margin: 0;">"빠른 설정:"</span>
                            <button
                                type="button"
                                class="btn btn-sm"
                                on:click=move |_| {
                                    local_base_url.set(DEFAULT_OLLAMA_BASE_URL.to_string());
                                    probe_result.set(None);
                                }
                            >
                                "Ollama"
                            </button>
                            <button
                                type="button"
                                class="btn btn-sm"
                                on:click=move |_| {
                                    local_base_url.set(DEFAULT_LMSTUDIO_BASE_URL.to_string());
                                    probe_result.set(None);
                                }
                            >
                                "LM Studio"
                            </button>
                        </div>

                        <div class="field">
                            <label for="ai-local-base-url">"OpenAI 호환 Base URL"</label>
                            <div class="row" style="gap: 0.45rem; flex-wrap: wrap; align-items: stretch;">
                                <input
                                    id="ai-local-base-url"
                                    type="url"
                                    style="flex: 1 1 220px; min-width: 0; width: auto;"
                                    autocomplete="off"
                                    placeholder="http://localhost:11434/v1"
                                    prop:value=move || local_base_url.get()
                                    on:input=move |ev| local_base_url.set(event_target_value(&ev))
                                />
                                <button
                                    id="btn-ai-probe-local"
                                    type="button"
                                    class="btn btn-sm"
                                    disabled=move || probe_busy.get()
                                    on:click=on_probe_local
                                >
                                    {move || if probe_busy.get() { "조회 중..." } else { "연결 테스트 · 모델 조회" }}
                                </button>
                            </div>
                        </div>

                        {move || probe_result.get().map(|pr| view! {
                            <div class="stack" style="gap: 0.4rem;">
                                <span class=if pr.reachable { "hint" } else { "hint-warn" }>{pr.message}</span>
                                {(!pr.models.is_empty()).then(|| view! {
                                    <div class="ai-pill-bar">
                                        {pr.models.into_iter().map(|m| {
                                            let m_click = m.clone();
                                            view! {
                                                <button
                                                    type="button"
                                                    class="ai-pill"
                                                    on:click=move |_| model_input.set(m_click.clone())
                                                >
                                                    {m}
                                                </button>
                                            }
                                        }).collect_view()}
                                    </div>
                                })}
                            </div>
                        })}
                    </Show>

                    <div class="field">
                        <div class="row" style="gap: 0.35rem;">
                            <label for="ai-api-key-input">
                                {move || if selected_provider.get().is_local() { "API 키 (선택)" } else { "API 키" }}
                            </label>
                            <InfoTip
                                id="tip-ai-api-key"
                                label="API 키 설명"
                                text="쓰기 전용이며 보안 저장소에만 보관됩니다. 로컬 LLM은 Open WebUI처럼 인증이 필요한 서버에서만 입력하세요."
                            />
                        </div>
                        <div class="row" style="gap: 0.45rem; flex-wrap: wrap; align-items: stretch;">
                            <input
                                id="ai-api-key-input"
                                type="password"
                                style="flex: 1 1 220px; min-width: 0; width: auto;"
                                autocomplete="new-password"
                                placeholder=move || {
                                    if ai_config.get().is_some_and(|c| c.has_key_for(selected_provider.get())) {
                                        "등록됨 (비워두면 기존 키 유지)"
                                    } else if selected_provider.get().is_local() {
                                        "Ollama/LM Studio는 비워두세요"
                                    } else {
                                        "API 키 입력"
                                    }
                                }
                                prop:value=move || api_key_input.get()
                                on:input=move |ev| api_key_input.set(event_target_value(&ev))
                            />
                            <button
                                id="btn-ai-fetch-models"
                                type="button"
                                class="btn btn-sm"
                                disabled=move || models_busy.get()
                                on:click=move |_| {
                                    let p = selected_provider.get_untracked();
                                    let k = api_key_input.get_untracked();
                                    let key_opt = (!k.trim().is_empty()).then(|| k.trim().to_string());
                                    let base_opt = p
                                        .is_local()
                                        .then(|| local_base_url.get_untracked().trim().to_string())
                                        .filter(|s| !s.is_empty());
                                    fetch_models(p, key_opt, base_opt, true);
                                }
                            >
                                {move || if models_busy.get() { "모델 조회 중..." } else { "키로 모델 조회" }}
                            </button>
                        </div>
                        {move || models_status.get().map(|(msg, is_err)| view! {
                            <span class=if is_err { "hint-warn" } else { "hint" }>{msg}</span>
                        })}
                    </div>

                    <div class="form-grid-2">
                        <div class="field">
                            <label for="ai-model-input">"모델명"</label>
                            <ComboBox
                                id="ai-model-input"
                                value=model_input
                                options=model_combo_options
                                placeholder="모델명 검색 또는 직접 입력..."
                            />
                        </div>
                        <div class="field">
                            <div class="row" style="gap: 0.35rem;">
                                <label for="ai-thinking-level">"추론 깊이 (Thinking)"</label>
                                <InfoTip
                                    id="tip-ai-thinking"
                                    label="추론 깊이 설명"
                                    text="높을수록 더 깊이 추론합니다. 지원하지 않는 모델은 자동으로 기본 모드로 동작합니다."
                                />
                            </div>
                            <select
                                id="ai-thinking-level"
                                prop:value=move || thinking_level.get().as_str()
                                on:change=move |ev| {
                                    if let Ok(lvl) = event_target_value(&ev).parse::<AiThinkingLevel>() {
                                        thinking_level.set(lvl);
                                    }
                                }
                            >
                                {AiThinkingLevel::all().into_iter().map(|lvl| view! {
                                    <option value=lvl.as_str() prop:selected=move || thinking_level.get() == lvl>
                                        {lvl.label_ko()}
                                    </option>
                                }).collect_view()}
                            </select>
                        </div>
                    </div>

                    <div class="row-between" style="flex-wrap: wrap; gap: 0.5rem;">
                        <div class="row" style="gap: 0.45rem; flex-wrap: wrap;">
                            <button id="btn-ai-save" type="submit" class="btn btn-primary btn-sm" disabled=move || ai_busy.get()>
                                {move || if ai_busy.get() { "저장 중..." } else { "설정 저장" }}
                            </button>
                            <Show when=move || ai_config.get().is_some_and(|c| c.has_key_for(selected_provider.get()))>
                                <button
                                    type="button"
                                    class="btn btn-danger btn-sm"
                                    disabled=move || ai_busy.get()
                                    on:click=move |_| {
                                        let client = api.get_untracked();
                                        let p = selected_provider.get_untracked();
                                        ai_busy.set(true);
                                        leptos::task::spawn_local(async move {
                                            let res = client.delete_ai_key(p).await;
                                            let _ = ai_busy.try_set(false);
                                            match res {
                                                Ok(cfg) => {
                                                    apply_config(cfg);
                                                    on_notify.run((format!("{} API 키를 삭제했습니다.", p.short_label()), false));
                                                }
                                                Err(err) => on_notify.run((err, true)),
                                            }
                                        });
                                    }
                                >
                                    "키 삭제"
                                </button>
                            </Show>
                        </div>
                        <button
                            id="btn-open-ai-assistant"
                            type="button"
                            class="btn btn-sm"
                            on:click=move |_| on_open_ai_assistant.run(())
                        >
                            "AI 어시스턴트 열기 →"
                        </button>
                    </div>
                </form>
            </Show>
        </div>
    }
}
