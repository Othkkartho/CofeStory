use std::sync::Arc;
use std::time::Duration;

use cofestory_core::{
    AiChatMessage, AiChatRequest, AiChatResponse, AiChatRole, AiConfigDto, AiProvider,
    AiRuntimeInfoDto, AiTokenGenerateResponse, AiToolAction, DEFAULT_LOCAL_MCP_PORT,
    DEFAULT_OLLAMA_BASE_URL, LocalLlmProbeRequest, LocalLlmProbeResponse, UpdateAiConfigRequest,
    normalize_local_llm_base_url, validate_local_mcp_port,
};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use zeroize::Zeroizing;

use crate::ai_tools::{cofestory_tool_specs, execute_cofestory_tool};
use crate::error::StorageError;
use crate::repository::StorageRepository;
use crate::secrets::{
    KEY_AI_ANTHROPIC_KEY, KEY_AI_GEMINI_KEY, KEY_AI_LOCAL_LLM_KEY, KEY_AI_OPENAI_KEY,
    KEY_AI_REMOTE_API_TOKEN, SecretStore,
};
use crate::sqlite::SqliteRepository;

const AI_SETTINGS_PREF_KEY: &str = "ai_config_v2";
const MAX_TOOL_ROUNDS: usize = 6;
const SYSTEM_PROMPT: &str = "You are CofeStory's coffee assistant. You help users look up, explain, register, and update pour-over recipes, coffee beans, brewing equipment, and brewing notes using the provided tools. Delete operations are intentionally unavailable. Respond concisely in Korean unless the user writes in another language. When you call a write tool, briefly summarize what was created or updated.";

/// Configurable API endpoints for cloud providers (allows offline mock testing).
#[derive(Debug, Clone)]
pub struct AiProviderEndpoints {
    pub anthropic_messages_url: String,
    pub gemini_api_base: String,
    pub openai_chat_url: String,
}

impl Default for AiProviderEndpoints {
    fn default() -> Self {
        Self {
            anthropic_messages_url: "https://api.anthropic.com/v1/messages".to_string(),
            gemini_api_base: "https://generativelanguage.googleapis.com/v1beta/models".to_string(),
            openai_chat_url: "https://api.openai.com/v1/chat/completions".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
struct StoredAiSettings {
    active_provider: AiProvider,
    local_llm_base_url: String,
    local_llm_model: String,
    anthropic_model: String,
    gemini_model: String,
    openai_model: String,
    read_only: bool,
    local_mcp_enabled: bool,
    local_mcp_port: u16,
}

impl Default for StoredAiSettings {
    fn default() -> Self {
        Self {
            active_provider: AiProvider::LocalLlm,
            local_llm_base_url: DEFAULT_OLLAMA_BASE_URL.to_string(),
            local_llm_model: AiProvider::LocalLlm.default_model().to_string(),
            anthropic_model: AiProvider::Anthropic.default_model().to_string(),
            gemini_model: AiProvider::Gemini.default_model().to_string(),
            openai_model: AiProvider::OpenAi.default_model().to_string(),
            read_only: false,
            local_mcp_enabled: false,
            local_mcp_port: DEFAULT_LOCAL_MCP_PORT,
        }
    }
}

impl StoredAiSettings {
    fn model_for(&self, provider: AiProvider) -> &str {
        match provider {
            AiProvider::LocalLlm => &self.local_llm_model,
            AiProvider::Anthropic => &self.anthropic_model,
            AiProvider::Gemini => &self.gemini_model,
            AiProvider::OpenAi => &self.openai_model,
        }
    }

    fn set_model_for(&mut self, provider: AiProvider, model: String) {
        let cleaned = if model.trim().is_empty() {
            provider.default_model().to_string()
        } else {
            model.trim().to_string()
        };
        match provider {
            AiProvider::LocalLlm => self.local_llm_model = cleaned,
            AiProvider::Anthropic => self.anthropic_model = cleaned,
            AiProvider::Gemini => self.gemini_model = cleaned,
            AiProvider::OpenAi => self.openai_model = cleaned,
        }
    }
}

/// Multi-provider in-app AI assistant & local/remote security config service.
pub struct AiService {
    repo: Arc<SqliteRepository>,
    secrets: Arc<dyn SecretStore>,
    endpoints: AiProviderEndpoints,
    http: reqwest::Client,
    probe_http: reqwest::Client,
}

impl AiService {
    pub fn new(
        repo: Arc<SqliteRepository>,
        secrets: Arc<dyn SecretStore>,
        endpoints: AiProviderEndpoints,
    ) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(90))
            .build()
            .unwrap_or_default();
        let probe_http = reqwest::Client::builder()
            .timeout(Duration::from_secs(5))
            .build()
            .unwrap_or_default();
        Self {
            repo,
            secrets,
            endpoints,
            http,
            probe_http,
        }
    }

    fn secret_key_for(provider: AiProvider) -> &'static str {
        match provider {
            AiProvider::LocalLlm => KEY_AI_LOCAL_LLM_KEY,
            AiProvider::Anthropic => KEY_AI_ANTHROPIC_KEY,
            AiProvider::Gemini => KEY_AI_GEMINI_KEY,
            AiProvider::OpenAi => KEY_AI_OPENAI_KEY,
        }
    }

    async fn load_settings(&self) -> Result<StoredAiSettings, StorageError> {
        match self.repo.load_pref_json(AI_SETTINGS_PREF_KEY).await? {
            Some(raw) => Ok(serde_json::from_str(&raw).unwrap_or_default()),
            None => Ok(StoredAiSettings::default()),
        }
    }

    async fn save_settings(&self, settings: &StoredAiSettings) -> Result<(), StorageError> {
        let json = serde_json::to_string(settings)?;
        self.repo.save_pref_json(AI_SETTINGS_PREF_KEY, &json).await
    }

    fn has_secret(&self, key: &str) -> bool {
        self.secrets
            .get(key)
            .ok()
            .flatten()
            .is_some_and(|v| !v.trim().is_empty())
    }

    pub async fn is_read_only(&self) -> bool {
        self.load_settings().await.is_ok_and(|s| s.read_only)
    }

    pub async fn local_mcp_settings(&self) -> (bool, u16) {
        self.load_settings()
            .await
            .map(|s| (s.local_mcp_enabled, s.local_mcp_port))
            .unwrap_or((false, DEFAULT_LOCAL_MCP_PORT))
    }

    pub fn has_stored_remote_api_token(&self) -> bool {
        self.has_secret(KEY_AI_REMOTE_API_TOKEN)
    }

    /// Resolves the active remote Bearer token: environment variable overrides secret store.
    pub fn effective_remote_api_token(
        &self,
        env_override: Option<&str>,
    ) -> Option<Zeroizing<String>> {
        if let Some(env_tok) = env_override.map(str::trim).filter(|s| !s.is_empty()) {
            return Some(Zeroizing::new(env_tok.to_string()));
        }
        self.secrets
            .get(KEY_AI_REMOTE_API_TOKEN)
            .ok()
            .flatten()
            .filter(|v| !v.trim().is_empty())
    }

    pub async fn get_config(&self, runtime: AiRuntimeInfoDto) -> Result<AiConfigDto, StorageError> {
        let settings = self.load_settings().await?;
        let active_model = settings.model_for(settings.active_provider).to_string();
        Ok(AiConfigDto {
            active_provider: settings.active_provider,
            model: active_model,
            local_llm_base_url: settings.local_llm_base_url,
            local_llm_model: settings.local_llm_model,
            anthropic_model: settings.anthropic_model,
            gemini_model: settings.gemini_model,
            openai_model: settings.openai_model,
            has_anthropic_key: self.has_secret(KEY_AI_ANTHROPIC_KEY),
            has_gemini_key: self.has_secret(KEY_AI_GEMINI_KEY),
            has_openai_key: self.has_secret(KEY_AI_OPENAI_KEY),
            has_local_llm_key: self.has_secret(KEY_AI_LOCAL_LLM_KEY),
            read_only: settings.read_only,
            local_mcp_enabled: settings.local_mcp_enabled,
            local_mcp_port: settings.local_mcp_port,
            secret_storage_backend: self.secrets.backend_label().to_string(),
            runtime,
        })
    }

    pub async fn update_config(
        &self,
        req: UpdateAiConfigRequest,
        runtime: AiRuntimeInfoDto,
    ) -> Result<AiConfigDto, StorageError> {
        let mut settings = self.load_settings().await?;
        let target_provider = req.active_provider.unwrap_or(settings.active_provider);

        if let Some(p) = req.active_provider {
            settings.active_provider = p;
        }
        if let Some(model) = req.model {
            settings.set_model_for(target_provider, model);
        }
        if let Some(base_url) = req.local_llm_base_url {
            settings.local_llm_base_url = normalize_local_llm_base_url(&base_url)?;
        }
        if let Some(read_only) = req.read_only {
            settings.read_only = read_only;
        }
        if let Some(enabled) = req.local_mcp_enabled {
            settings.local_mcp_enabled = enabled;
        }
        if let Some(port) = req.local_mcp_port {
            settings.local_mcp_port = validate_local_mcp_port(port)?;
        }
        if let Some(key) = req
            .api_key
            .as_deref()
            .map(str::trim)
            .filter(|k| !k.is_empty())
        {
            let key_target = req.key_provider.unwrap_or(target_provider);
            self.secrets.set(Self::secret_key_for(key_target), key)?;
        }

        self.save_settings(&settings).await?;
        self.get_config(runtime).await
    }

    pub async fn delete_api_key(
        &self,
        provider: AiProvider,
        runtime: AiRuntimeInfoDto,
    ) -> Result<AiConfigDto, StorageError> {
        self.secrets.delete(Self::secret_key_for(provider))?;
        self.get_config(runtime).await
    }

    /// Generates a fresh 256-bit random Bearer token for remote MCP / OpenAPI authentication.
    pub async fn generate_remote_api_token(
        &self,
        mut runtime: AiRuntimeInfoDto,
    ) -> Result<AiTokenGenerateResponse, StorageError> {
        let mut bytes = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut bytes);
        let mut token = String::with_capacity(10 + 64);
        token.push_str("cofestory_");
        for b in bytes {
            use std::fmt::Write;
            let _ = write!(&mut token, "{b:02x}");
        }
        self.secrets.set(KEY_AI_REMOTE_API_TOKEN, &token)?;
        runtime.has_remote_api_token = true;
        let config = self.get_config(runtime).await?;
        Ok(AiTokenGenerateResponse { token, config })
    }

    pub async fn delete_remote_api_token(
        &self,
        mut runtime: AiRuntimeInfoDto,
    ) -> Result<AiConfigDto, StorageError> {
        self.secrets.delete(KEY_AI_REMOTE_API_TOKEN)?;
        runtime.has_remote_api_token = runtime.remote_token_from_env;
        self.get_config(runtime).await
    }

    /// Probes an OpenAI-compatible local LLM endpoint (`/models`, with Ollama `/api/tags` fallback).
    pub async fn probe_local_llm(
        &self,
        req: LocalLlmProbeRequest,
    ) -> Result<LocalLlmProbeResponse, StorageError> {
        let base = normalize_local_llm_base_url(&req.base_url)?;
        let api_key = req
            .api_key
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| Zeroizing::new(s.to_string()))
            .or_else(|| {
                self.secrets
                    .get(KEY_AI_LOCAL_LLM_KEY)
                    .ok()
                    .flatten()
                    .filter(|v| !v.trim().is_empty())
            });

        let models_url = format!("{base}/models");
        let mut builder = self.probe_http.get(&models_url);
        if let Some(ref key) = api_key {
            builder = builder.bearer_auth(key.as_str());
        }

        if let Ok(resp) = builder.send().await
            && resp.status().is_success()
            && let Ok(val) = resp.json::<Value>().await
        {
            let models: Vec<String> = val
                .get("data")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|m| m.get("id").and_then(Value::as_str).map(ToOwned::to_owned))
                        .collect()
                })
                .unwrap_or_default();
            let message = if models.is_empty() {
                "연결되었지만 반환된 모델 목록이 없습니다. 모델명을 직접 입력해 주세요.".to_string()
            } else {
                format!("연결 성공! 모델 {}개를 찾았습니다.", models.len())
            };
            return Ok(LocalLlmProbeResponse {
                reachable: true,
                models,
                message,
            });
        }

        // Ollama native fallback (`<origin>/api/tags`)
        let origin = base.strip_suffix("/v1").unwrap_or(&base);
        let ollama_tags_url = format!("{origin}/api/tags");
        if let Ok(resp) = self.probe_http.get(&ollama_tags_url).send().await
            && resp.status().is_success()
            && let Ok(val) = resp.json::<Value>().await
        {
            let models: Vec<String> = val
                .get("models")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|m| {
                            m.get("name").and_then(Value::as_str).map(ToOwned::to_owned)
                        })
                        .collect()
                })
                .unwrap_or_default();
            return Ok(LocalLlmProbeResponse {
                reachable: true,
                message: format!("Ollama 연결 성공! 모델 {}개를 찾았습니다.", models.len()),
                models,
            });
        }

        Ok(LocalLlmProbeResponse {
            reachable: false,
            models: Vec::new(),
            message: format!(
                "'{base}'에 연결할 수 없습니다. Ollama / LM Studio 서버가 실행 중인지 확인해 주세요."
            ),
        })
    }

    pub async fn chat(&self, req: AiChatRequest) -> Result<AiChatResponse, StorageError> {
        let settings = self.load_settings().await?;
        let provider = req.provider.unwrap_or(settings.active_provider);
        let model = req
            .model
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| settings.model_for(provider).to_string());
        let read_only = settings.read_only;

        let (reply, tool_actions) = match provider {
            AiProvider::LocalLlm => {
                let api_key = self
                    .secrets
                    .get(KEY_AI_LOCAL_LLM_KEY)?
                    .filter(|k| !k.trim().is_empty());
                let chat_url = format!(
                    "{}/chat/completions",
                    settings.local_llm_base_url.trim_end_matches('/')
                );
                self.run_openai_compat(
                    &chat_url,
                    api_key.as_deref().map(String::as_str),
                    &model,
                    &req.messages,
                    read_only,
                    true,
                    "로컬 LLM",
                )
                .await?
            }
            AiProvider::Anthropic => {
                let api_key = self.require_key(provider)?;
                self.run_anthropic(&api_key, &model, &req.messages, read_only)
                    .await?
            }
            AiProvider::Gemini => {
                let api_key = self.require_key(provider)?;
                self.run_gemini(&api_key, &model, &req.messages, read_only)
                    .await?
            }
            AiProvider::OpenAi => {
                let api_key = self.require_key(provider)?;
                self.run_openai_compat(
                    &self.endpoints.openai_chat_url,
                    Some(&api_key),
                    &model,
                    &req.messages,
                    read_only,
                    false,
                    "OpenAI",
                )
                .await?
            }
        };
        let mutated = tool_actions.iter().any(|a| a.mutated);

        Ok(AiChatResponse {
            provider,
            model,
            reply,
            tool_actions,
            mutated,
        })
    }

    fn require_key(&self, provider: AiProvider) -> Result<Zeroizing<String>, StorageError> {
        self.secrets
            .get(Self::secret_key_for(provider))?
            .filter(|k| !k.trim().is_empty())
            .ok_or_else(|| {
                StorageError::SecretStore(format!(
                    "{} API 키가 설정되지 않았습니다. 설정 → AI 연동에서 API 키를 입력해 주세요.",
                    provider.label()
                ))
            })
    }

    async fn build_compact_context(&self) -> String {
        let recipes = self.repo.list_recipes().await.unwrap_or_default();
        let beans = self.repo.list_beans().await.unwrap_or_default();
        let equipment = self.repo.list_equipment(None).await.unwrap_or_default();

        let r_lines: Vec<String> = recipes
            .iter()
            .take(15)
            .map(|r| {
                format!(
                    "- {} ({}, {}g / {}g)",
                    r.name,
                    r.dripper,
                    r.ref_coffee_g,
                    r.ref_total_water_g()
                )
            })
            .collect();
        let b_lines: Vec<String> = beans
            .iter()
            .filter(|b| !b.is_archived)
            .take(15)
            .map(|b| {
                let roaster = b.roastery.as_deref().unwrap_or("-");
                format!("- {} ({roaster})", b.name)
            })
            .collect();
        let e_lines: Vec<String> = equipment
            .iter()
            .take(15)
            .map(|e| format!("- [{}] {}", e.kind.label_ko(), e.name))
            .collect();

        format!(
            "\n\n[현재 CofeStory 데이터 요약 (도구 호출 미지원 모델용)]\n레시피:\n{}\n원두:\n{}\n기물:\n{}",
            if r_lines.is_empty() {
                "- 없음".to_string()
            } else {
                r_lines.join("\n")
            },
            if b_lines.is_empty() {
                "- 없음".to_string()
            } else {
                b_lines.join("\n")
            },
            if e_lines.is_empty() {
                "- 없음".to_string()
            } else {
                e_lines.join("\n")
            },
        )
    }

    async fn run_anthropic(
        &self,
        api_key: &str,
        model: &str,
        input_messages: &[AiChatMessage],
        read_only: bool,
    ) -> Result<(String, Vec<AiToolAction>), StorageError> {
        let tools: Vec<Value> = cofestory_tool_specs(read_only)
            .into_iter()
            .map(|s| {
                json!({
                    "name": s.name,
                    "description": s.description,
                    "input_schema": s.input_schema
                })
            })
            .collect();
        let mut messages: Vec<Value> = input_messages
            .iter()
            .map(|m| {
                json!({
                    "role": match m.role {
                        AiChatRole::User => "user",
                        AiChatRole::Assistant => "assistant",
                    },
                    "content": m.content
                })
            })
            .collect();
        let mut actions = Vec::new();
        let system = if read_only {
            format!(
                "{SYSTEM_PROMPT}\n(Note: Read-only mode is active. Only read tools are available.)"
            )
        } else {
            SYSTEM_PROMPT.to_string()
        };

        for _ in 0..MAX_TOOL_ROUNDS {
            let body = json!({
                "model": model,
                "max_tokens": 2048,
                "system": system,
                "tools": tools,
                "messages": messages
            });
            let resp = self
                .http
                .post(&self.endpoints.anthropic_messages_url)
                .header("x-api-key", api_key)
                .header("anthropic-version", "2023-06-01")
                .json(&body)
                .send()
                .await
                .map_err(|e| StorageError::Ai(format!("Anthropic 요청 실패: {e}")))?;
            let status = resp.status();
            let val: Value = resp
                .json()
                .await
                .map_err(|e| StorageError::Ai(format!("Anthropic 응답 파싱 실패: {e}")))?;
            if !status.is_success() {
                let msg = val
                    .pointer("/error/message")
                    .and_then(Value::as_str)
                    .unwrap_or("API error");
                return Err(StorageError::Ai(format!(
                    "Anthropic 오류 ({status}): {msg}"
                )));
            }

            let content = val
                .get("content")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let tool_uses: Vec<Value> = content
                .iter()
                .filter(|b| b.get("type").and_then(Value::as_str) == Some("tool_use"))
                .cloned()
                .collect();

            if tool_uses.is_empty() {
                let text = content
                    .iter()
                    .filter(|b| b.get("type").and_then(Value::as_str) == Some("text"))
                    .filter_map(|b| b.get("text").and_then(Value::as_str))
                    .collect::<Vec<_>>()
                    .join("\n");
                return Ok((text, actions));
            }

            messages.push(json!({ "role": "assistant", "content": content }));
            let mut results = Vec::new();
            for tu in tool_uses {
                let tu_id = tu
                    .get("id")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                let tu_name = tu.get("name").and_then(Value::as_str).unwrap_or_default();
                let tu_input = tu.get("input").unwrap_or(&Value::Null);
                let out = execute_cofestory_tool(&self.repo, read_only, tu_name, tu_input).await;
                actions.push(AiToolAction {
                    tool_name: out.tool_name.clone(),
                    summary: out.summary.clone(),
                    mutated: out.mutated,
                    is_error: out.is_error,
                });
                results.push(json!({
                    "type": "tool_result",
                    "tool_use_id": tu_id,
                    "content": serde_json::to_string(&out.result_json).unwrap_or_default(),
                    "is_error": out.is_error
                }));
            }
            messages.push(json!({ "role": "user", "content": results }));
        }

        Err(StorageError::Ai(
            "도구 호출 반복 한도를 초과했습니다.".to_string(),
        ))
    }

    async fn run_gemini(
        &self,
        api_key: &str,
        model: &str,
        input_messages: &[AiChatMessage],
        read_only: bool,
    ) -> Result<(String, Vec<AiToolAction>), StorageError> {
        let declarations: Vec<Value> = cofestory_tool_specs(read_only)
            .into_iter()
            .map(|s| {
                json!({
                    "name": s.name,
                    "description": s.description,
                    "parameters": s.input_schema
                })
            })
            .collect();
        let mut contents: Vec<Value> = input_messages
            .iter()
            .map(|m| {
                json!({
                    "role": match m.role {
                        AiChatRole::User => "user",
                        AiChatRole::Assistant => "model",
                    },
                    "parts": [{ "text": m.content }]
                })
            })
            .collect();
        let mut actions = Vec::new();
        let url = format!(
            "{}/{model}:generateContent?key={api_key}",
            self.endpoints.gemini_api_base.trim_end_matches('/')
        );
        let system = if read_only {
            format!(
                "{SYSTEM_PROMPT}\n(Note: Read-only mode is active. Only read tools are available.)"
            )
        } else {
            SYSTEM_PROMPT.to_string()
        };

        for _ in 0..MAX_TOOL_ROUNDS {
            let body = json!({
                "systemInstruction": { "parts": [{ "text": system }] },
                "tools": [{ "functionDeclarations": declarations }],
                "contents": contents
            });
            let resp = self
                .http
                .post(&url)
                .json(&body)
                .send()
                .await
                .map_err(|e| StorageError::Ai(format!("Gemini 요청 실패: {e}")))?;
            let status = resp.status();
            let val: Value = resp
                .json()
                .await
                .map_err(|e| StorageError::Ai(format!("Gemini 응답 파싱 실패: {e}")))?;
            if !status.is_success() {
                let msg = val
                    .pointer("/error/message")
                    .and_then(Value::as_str)
                    .unwrap_or("API error");
                return Err(StorageError::Ai(format!("Gemini 오류 ({status}): {msg}")));
            }

            let parts = val
                .pointer("/candidates/0/content/parts")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let calls: Vec<Value> = parts
                .iter()
                .filter_map(|p| p.get("functionCall").cloned())
                .collect();

            if calls.is_empty() {
                let text = parts
                    .iter()
                    .filter_map(|p| p.get("text").and_then(Value::as_str))
                    .collect::<Vec<_>>()
                    .join("\n");
                return Ok((text, actions));
            }

            contents.push(json!({ "role": "model", "parts": parts }));
            let mut fn_responses = Vec::new();
            for call in calls {
                let fn_name = call.get("name").and_then(Value::as_str).unwrap_or_default();
                let fn_args = call.get("args").unwrap_or(&Value::Null);
                let out = execute_cofestory_tool(&self.repo, read_only, fn_name, fn_args).await;
                actions.push(AiToolAction {
                    tool_name: out.tool_name.clone(),
                    summary: out.summary.clone(),
                    mutated: out.mutated,
                    is_error: out.is_error,
                });
                fn_responses.push(json!({
                    "functionResponse": {
                        "name": fn_name,
                        "response": out.result_json
                    }
                }));
            }
            contents.push(json!({ "role": "user", "parts": fn_responses }));
        }

        Err(StorageError::Ai(
            "도구 호출 반복 한도를 초과했습니다.".to_string(),
        ))
    }

    #[allow(clippy::too_many_arguments)]
    async fn run_openai_compat(
        &self,
        url: &str,
        api_key: Option<&str>,
        model: &str,
        input_messages: &[AiChatMessage],
        read_only: bool,
        allow_no_tools_fallback: bool,
        provider_label: &str,
    ) -> Result<(String, Vec<AiToolAction>), StorageError> {
        let tools: Vec<Value> = cofestory_tool_specs(read_only)
            .into_iter()
            .map(|s| {
                json!({
                    "type": "function",
                    "function": {
                        "name": s.name,
                        "description": s.description,
                        "parameters": s.input_schema
                    }
                })
            })
            .collect();
        let system = if read_only {
            format!(
                "{SYSTEM_PROMPT}\n(Note: Read-only mode is active. Only read tools are available.)"
            )
        } else {
            SYSTEM_PROMPT.to_string()
        };
        let mut messages = vec![json!({ "role": "system", "content": system })];
        for m in input_messages {
            messages.push(json!({
                "role": match m.role {
                    AiChatRole::User => "user",
                    AiChatRole::Assistant => "assistant",
                },
                "content": m.content
            }));
        }
        let mut actions = Vec::new();
        let mut use_tools = true;

        for round in 0..MAX_TOOL_ROUNDS {
            let body = if use_tools {
                json!({
                    "model": model,
                    "messages": messages,
                    "tools": tools
                })
            } else {
                json!({
                    "model": model,
                    "messages": messages
                })
            };

            let mut req_builder = self.http.post(url).json(&body);
            if let Some(key) = api_key.map(str::trim).filter(|k| !k.is_empty()) {
                req_builder = req_builder.bearer_auth(key);
            }
            let resp = req_builder
                .send()
                .await
                .map_err(|e| StorageError::Ai(format!("{provider_label} 요청 실패: {e}")))?;
            let status = resp.status();
            let val: Value = resp
                .json()
                .await
                .map_err(|e| StorageError::Ai(format!("{provider_label} 응답 파싱 실패: {e}")))?;
            if !status.is_success() {
                let msg = val
                    .pointer("/error/message")
                    .and_then(Value::as_str)
                    .unwrap_or("API error");
                if allow_no_tools_fallback
                    && use_tools
                    && round == 0
                    && status.as_u16() == 400
                    && msg.to_ascii_lowercase().contains("tool")
                {
                    let extra = self.build_compact_context().await;
                    if let Some(sys_msg) = messages.first_mut().and_then(Value::as_object_mut)
                        && let Some(prev) = sys_msg.get("content").and_then(Value::as_str)
                    {
                        sys_msg.insert("content".into(), Value::String(format!("{prev}{extra}")));
                    }
                    use_tools = false;
                    continue;
                }
                return Err(StorageError::Ai(format!(
                    "{provider_label} 오류 ({status}): {msg}"
                )));
            }

            let Some(assistant_msg) = val.pointer("/choices/0/message").cloned() else {
                return Err(StorageError::Ai(format!(
                    "{provider_label} 응답 메시지가 비어 있습니다."
                )));
            };
            let tool_calls = assistant_msg
                .get("tool_calls")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();

            if tool_calls.is_empty() {
                let text = assistant_msg
                    .get("content")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                return Ok((text, actions));
            }

            messages.push(assistant_msg);
            for tc in tool_calls {
                let tc_id = tc
                    .get("id")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                let fn_name = tc
                    .pointer("/function/name")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                // OpenAI returns a JSON string; some local LLM servers return a JSON object directly.
                let args_val: Value = match tc.pointer("/function/arguments") {
                    Some(Value::String(s)) => serde_json::from_str(s).unwrap_or_else(|_| json!({})),
                    Some(Value::Object(map)) => Value::Object(map.clone()),
                    _ => json!({}),
                };
                let out = execute_cofestory_tool(&self.repo, read_only, fn_name, &args_val).await;
                actions.push(AiToolAction {
                    tool_name: out.tool_name.clone(),
                    summary: out.summary.clone(),
                    mutated: out.mutated,
                    is_error: out.is_error,
                });
                messages.push(json!({
                    "role": "tool",
                    "tool_call_id": tc_id,
                    "content": serde_json::to_string(&out.result_json).unwrap_or_default()
                }));
            }
        }

        Err(StorageError::Ai(
            "도구 호출 반복 한도를 초과했습니다.".to_string(),
        ))
    }
}
