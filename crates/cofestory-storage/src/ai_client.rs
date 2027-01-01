use std::sync::Arc;
use std::time::Duration;

use cofestory_core::{
    AiAttachment, AiChatMessage, AiChatRequest, AiChatResponse, AiChatRole, AiConfigDto,
    AiModelOption, AiModelsRequest, AiModelsResponse, AiProvider, AiRuntimeInfoDto,
    AiThinkingLevel, AiTokenGenerateResponse, AiToolAction, DEFAULT_LOCAL_MCP_PORT,
    DEFAULT_OLLAMA_BASE_URL, LocalLlmProbeRequest, LocalLlmProbeResponse,
    MAX_AI_ATTACHMENTS_PER_MESSAGE, MAX_AI_TEXT_ATTACHMENT_CHARS, UpdateAiConfigRequest,
    normalize_local_llm_base_url, validate_local_mcp_port,
};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use zeroize::Zeroizing;

use crate::ai_tools::{ToolSpec, cofestory_tool_specs, execute_cofestory_tool};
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
    pub anthropic_models_url: String,
    pub gemini_api_base: String,
    pub openai_chat_url: String,
    pub openai_models_url: String,
}

impl Default for AiProviderEndpoints {
    fn default() -> Self {
        Self {
            anthropic_messages_url: "https://api.anthropic.com/v1/messages".to_string(),
            anthropic_models_url: "https://api.anthropic.com/v1/models".to_string(),
            gemini_api_base: "https://generativelanguage.googleapis.com/v1beta/models".to_string(),
            openai_chat_url: "https://api.openai.com/v1/chat/completions".to_string(),
            openai_models_url: "https://api.openai.com/v1/models".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
struct StoredAiSettings {
    active_provider: AiProvider,
    thinking_level: AiThinkingLevel,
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
            thinking_level: AiThinkingLevel::Auto,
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
            thinking_level: settings.thinking_level,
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
        if let Some(thinking_level) = req.thinking_level {
            settings.thinking_level = thinking_level;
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
        rand::rng().fill_bytes(&mut bytes);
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

    /// Fetches available models for a local or cloud AI provider using the supplied or stored API key.
    pub async fn list_models(
        &self,
        req: AiModelsRequest,
    ) -> Result<AiModelsResponse, StorageError> {
        let settings = self.load_settings().await?;
        let key_override = req
            .api_key
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| Zeroizing::new(s.to_string()));

        match req.provider {
            AiProvider::LocalLlm => {
                let base_url = req
                    .base_url
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToOwned::to_owned)
                    .unwrap_or(settings.local_llm_base_url);
                let pr = self
                    .probe_local_llm(LocalLlmProbeRequest {
                        base_url,
                        api_key: key_override.map(|k| k.to_string()),
                    })
                    .await?;
                let models = pr
                    .models
                    .into_iter()
                    .map(|id| AiModelOption {
                        id,
                        display_name: None,
                    })
                    .collect();
                Ok(AiModelsResponse {
                    ok: pr.reachable,
                    models,
                    message: pr.message,
                })
            }
            AiProvider::Anthropic => {
                let Some(api_key) = key_override.or_else(|| {
                    self.secrets
                        .get(KEY_AI_ANTHROPIC_KEY)
                        .ok()
                        .flatten()
                        .filter(|v| !v.trim().is_empty())
                }) else {
                    return Ok(AiModelsResponse {
                        ok: false,
                        models: Vec::new(),
                        message: "Claude API 키를 먼저 입력해 주세요.".to_string(),
                    });
                };
                let resp = match self
                    .http
                    .get(&self.endpoints.anthropic_models_url)
                    .timeout(Duration::from_secs(15))
                    .header("x-api-key", api_key.as_str())
                    .header("anthropic-version", "2023-06-01")
                    .send()
                    .await
                {
                    Ok(r) => r,
                    Err(e) => {
                        return Ok(AiModelsResponse {
                            ok: false,
                            models: Vec::new(),
                            message: format!("Claude 모델 목록 조회 실패: {e}"),
                        });
                    }
                };
                let status = resp.status();
                let val: Value = match resp.json().await {
                    Ok(v) => v,
                    Err(e) => {
                        return Ok(AiModelsResponse {
                            ok: false,
                            models: Vec::new(),
                            message: format!("Claude 응답 파싱 실패: {e}"),
                        });
                    }
                };
                if !status.is_success() {
                    let msg = val
                        .pointer("/error/message")
                        .and_then(Value::as_str)
                        .unwrap_or("API 오류");
                    return Ok(AiModelsResponse {
                        ok: false,
                        models: Vec::new(),
                        message: format!("Claude 모델 조회 실패 ({status}): {msg}"),
                    });
                }
                let mut models: Vec<AiModelOption> = val
                    .get("data")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|m| {
                                let id = m.get("id").and_then(Value::as_str)?.trim().to_string();
                                if id.is_empty() {
                                    return None;
                                }
                                let display_name = m
                                    .get("display_name")
                                    .and_then(Value::as_str)
                                    .map(str::trim)
                                    .filter(|s| !s.is_empty() && *s != id)
                                    .map(ToOwned::to_owned);
                                Some(AiModelOption { id, display_name })
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                models.sort_by(|a, b| a.id.cmp(&b.id));
                let message = if models.is_empty() {
                    "조회된 Claude 모델이 없습니다. 모델명을 직접 입력해 주세요.".to_string()
                } else {
                    format!("사용 가능한 Claude 모델 {}개를 불러왔습니다.", models.len())
                };
                Ok(AiModelsResponse {
                    ok: true,
                    models,
                    message,
                })
            }
            AiProvider::Gemini => {
                let Some(api_key) = key_override.or_else(|| {
                    self.secrets
                        .get(KEY_AI_GEMINI_KEY)
                        .ok()
                        .flatten()
                        .filter(|v| !v.trim().is_empty())
                }) else {
                    return Ok(AiModelsResponse {
                        ok: false,
                        models: Vec::new(),
                        message: "Gemini API 키를 먼저 입력해 주세요.".to_string(),
                    });
                };
                let url = format!(
                    "{}?key={}&pageSize=100",
                    self.endpoints.gemini_api_base.trim_end_matches('/'),
                    api_key.as_str()
                );
                let resp = match self
                    .http
                    .get(&url)
                    .timeout(Duration::from_secs(15))
                    .send()
                    .await
                {
                    Ok(r) => r,
                    Err(e) => {
                        return Ok(AiModelsResponse {
                            ok: false,
                            models: Vec::new(),
                            message: format!("Gemini 모델 목록 조회 실패: {e}"),
                        });
                    }
                };
                let status = resp.status();
                let val: Value = match resp.json().await {
                    Ok(v) => v,
                    Err(e) => {
                        return Ok(AiModelsResponse {
                            ok: false,
                            models: Vec::new(),
                            message: format!("Gemini 응답 파싱 실패: {e}"),
                        });
                    }
                };
                if !status.is_success() {
                    let msg = val
                        .pointer("/error/message")
                        .and_then(Value::as_str)
                        .unwrap_or("API 오류");
                    return Ok(AiModelsResponse {
                        ok: false,
                        models: Vec::new(),
                        message: format!("Gemini 모델 조회 실패 ({status}): {msg}"),
                    });
                }
                let mut models: Vec<AiModelOption> = val
                    .get("models")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|m| {
                                let supports_gen = m
                                    .get("supportedGenerationMethods")
                                    .and_then(Value::as_array)
                                    .is_none_or(|methods| {
                                        methods
                                            .iter()
                                            .any(|v| v.as_str() == Some("generateContent"))
                                    });
                                if !supports_gen {
                                    return None;
                                }
                                let raw_name = m.get("name").and_then(Value::as_str)?.trim();
                                let id = raw_name
                                    .strip_prefix("models/")
                                    .unwrap_or(raw_name)
                                    .trim()
                                    .to_string();
                                if id.is_empty() {
                                    return None;
                                }
                                let display_name = m
                                    .get("displayName")
                                    .and_then(Value::as_str)
                                    .map(str::trim)
                                    .filter(|s| !s.is_empty() && *s != id)
                                    .map(ToOwned::to_owned);
                                Some(AiModelOption { id, display_name })
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                models.sort_by(|a, b| a.id.cmp(&b.id));
                let message = if models.is_empty() {
                    "조회된 Gemini 모델이 없습니다. 모델명을 직접 입력해 주세요.".to_string()
                } else {
                    format!("사용 가능한 Gemini 모델 {}개를 불러왔습니다.", models.len())
                };
                Ok(AiModelsResponse {
                    ok: true,
                    models,
                    message,
                })
            }
            AiProvider::OpenAi => {
                let Some(api_key) = key_override.or_else(|| {
                    self.secrets
                        .get(KEY_AI_OPENAI_KEY)
                        .ok()
                        .flatten()
                        .filter(|v| !v.trim().is_empty())
                }) else {
                    return Ok(AiModelsResponse {
                        ok: false,
                        models: Vec::new(),
                        message: "OpenAI API 키를 먼저 입력해 주세요.".to_string(),
                    });
                };
                let resp = match self
                    .http
                    .get(&self.endpoints.openai_models_url)
                    .timeout(Duration::from_secs(15))
                    .bearer_auth(api_key.as_str())
                    .send()
                    .await
                {
                    Ok(r) => r,
                    Err(e) => {
                        return Ok(AiModelsResponse {
                            ok: false,
                            models: Vec::new(),
                            message: format!("OpenAI 모델 목록 조회 실패: {e}"),
                        });
                    }
                };
                let status = resp.status();
                let val: Value = match resp.json().await {
                    Ok(v) => v,
                    Err(e) => {
                        return Ok(AiModelsResponse {
                            ok: false,
                            models: Vec::new(),
                            message: format!("OpenAI 응답 파싱 실패: {e}"),
                        });
                    }
                };
                if !status.is_success() {
                    let msg = val
                        .pointer("/error/message")
                        .and_then(Value::as_str)
                        .unwrap_or("API 오류");
                    return Ok(AiModelsResponse {
                        ok: false,
                        models: Vec::new(),
                        message: format!("OpenAI 모델 조회 실패 ({status}): {msg}"),
                    });
                }
                let all_ids: Vec<String> = val
                    .get("data")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|m| {
                                m.get("id")
                                    .and_then(Value::as_str)
                                    .map(str::trim)
                                    .filter(|s| !s.is_empty())
                                    .map(ToOwned::to_owned)
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let non_chat_prefixes = [
                    "text-embedding-",
                    "whisper-",
                    "tts-",
                    "dall-e-",
                    "omni-moderation-",
                    "text-moderation-",
                    "babbage-",
                    "davinci-",
                    "sora-",
                    "gpt-image-",
                ];
                let filtered: Vec<String> = all_ids
                    .iter()
                    .filter(|id| {
                        let lower = id.to_ascii_lowercase();
                        !non_chat_prefixes.iter().any(|p| lower.starts_with(p))
                    })
                    .cloned()
                    .collect();
                let mut ids = if filtered.is_empty() {
                    all_ids
                } else {
                    filtered
                };
                ids.sort_by(|a, b| b.cmp(a));
                ids.dedup();
                let models: Vec<AiModelOption> = ids
                    .into_iter()
                    .map(|id| AiModelOption {
                        id,
                        display_name: None,
                    })
                    .collect();
                let message = if models.is_empty() {
                    "조회된 OpenAI 모델이 없습니다. 모델명을 직접 입력해 주세요.".to_string()
                } else {
                    format!("사용 가능한 OpenAI 모델 {}개를 불러왔습니다.", models.len())
                };
                Ok(AiModelsResponse {
                    ok: true,
                    models,
                    message,
                })
            }
        }
    }

    pub async fn chat(&self, req: AiChatRequest) -> Result<AiChatResponse, StorageError> {
        validate_chat_attachments(&req.messages)?;
        let settings = self.load_settings().await?;
        let provider = req.provider.unwrap_or(settings.active_provider);
        let model = req
            .model
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| settings.model_for(provider).to_string());
        let thinking_level = req.thinking_level.unwrap_or(settings.thinking_level);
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
                    thinking_level,
                    &req.messages,
                    read_only,
                    true,
                    "로컬 LLM",
                )
                .await?
            }
            AiProvider::Anthropic => {
                let api_key = self.require_key(provider)?;
                self.run_anthropic(&api_key, &model, thinking_level, &req.messages, read_only)
                    .await?
            }
            AiProvider::Gemini => {
                let api_key = self.require_key(provider)?;
                self.run_gemini(&api_key, &model, thinking_level, &req.messages, read_only)
                    .await?
            }
            AiProvider::OpenAi => {
                let api_key = self.require_key(provider)?;
                self.run_openai_compat(
                    &self.endpoints.openai_chat_url,
                    Some(&api_key),
                    &model,
                    thinking_level,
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
        thinking_level: AiThinkingLevel,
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
        let mut messages = Vec::with_capacity(input_messages.len());
        for m in input_messages {
            let role = match m.role {
                AiChatRole::User => "user",
                AiChatRole::Assistant => "assistant",
            };
            if m.attachments.is_empty() {
                messages.push(json!({ "role": role, "content": m.content }));
            } else {
                let mut blocks = Vec::new();
                let combined_text = build_combined_user_text(&m.content, &m.attachments);
                if !combined_text.trim().is_empty() {
                    blocks.push(json!({ "type": "text", "text": combined_text }));
                }
                for att in &m.attachments {
                    if att.text_content.is_some() {
                        continue;
                    }
                    if att.is_image() {
                        if let Some((mime, b64)) = att.parse_data_url_base64() {
                            blocks.push(json!({
                                "type": "image",
                                "source": {
                                    "type": "base64",
                                    "media_type": mime,
                                    "data": b64
                                }
                            }));
                        }
                    } else if att.is_pdf() {
                        if let Some((_mime, b64)) = att.parse_data_url_base64() {
                            blocks.push(json!({
                                "type": "document",
                                "source": {
                                    "type": "base64",
                                    "media_type": "application/pdf",
                                    "data": b64
                                }
                            }));
                        }
                    } else {
                        return Err(StorageError::Ai(format!(
                            "Claude에서 지원하지 않는 첨부 파일 형식입니다: '{}' ({}). 이미지, PDF 또는 텍스트 파일을 첨부해 주세요.",
                            att.name, att.mime_type
                        )));
                    }
                }
                if blocks.is_empty() {
                    blocks.push(json!({ "type": "text", "text": "첨부된 내용을 확인해 주세요." }));
                }
                messages.push(json!({ "role": role, "content": blocks }));
            }
        }
        let mut actions = Vec::new();
        let mut use_thinking = matches!(
            thinking_level,
            AiThinkingLevel::Low | AiThinkingLevel::Medium | AiThinkingLevel::High
        );
        let thinking_budget: u64 = match thinking_level {
            AiThinkingLevel::Low => 1024,
            AiThinkingLevel::Medium => 4096,
            AiThinkingLevel::High => 8192,
            AiThinkingLevel::Auto | AiThinkingLevel::Off => 0,
        };
        let system = if read_only {
            format!(
                "{SYSTEM_PROMPT}\n(Note: Read-only mode is active. Only read tools are available.)"
            )
        } else {
            SYSTEM_PROMPT.to_string()
        };

        let mut round = 0usize;
        while round < MAX_TOOL_ROUNDS {
            let mut body = json!({
                "model": model,
                "max_tokens": if use_thinking { thinking_budget + 2048 } else { 2048 },
                "system": system,
                "tools": tools,
                "messages": messages
            });
            if use_thinking && let Some(obj) = body.as_object_mut() {
                obj.insert(
                    "thinking".to_string(),
                    json!({
                        "type": "enabled",
                        "budget_tokens": thinking_budget
                    }),
                );
            }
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
                if use_thinking && is_thinking_unsupported_error(status.as_u16(), msg) {
                    use_thinking = false;
                    continue;
                }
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
            round += 1;
        }

        Err(StorageError::Ai(
            "도구 호출 반복 한도를 초과했습니다.".to_string(),
        ))
    }

    async fn run_gemini(
        &self,
        api_key: &str,
        model: &str,
        thinking_level: AiThinkingLevel,
        input_messages: &[AiChatMessage],
        read_only: bool,
    ) -> Result<(String, Vec<AiToolAction>), StorageError> {
        let declarations: Vec<Value> = cofestory_tool_specs(read_only)
            .iter()
            .map(gemini_function_declaration)
            .collect();
        let mut contents = Vec::with_capacity(input_messages.len());
        for m in input_messages {
            let role = match m.role {
                AiChatRole::User => "user",
                AiChatRole::Assistant => "model",
            };
            let mut parts = Vec::new();
            let combined_text = build_combined_user_text(&m.content, &m.attachments);
            if !combined_text.trim().is_empty() || m.attachments.is_empty() {
                parts.push(json!({ "text": combined_text }));
            }
            for att in &m.attachments {
                if att.text_content.is_some() {
                    continue;
                }
                if att.is_image() || att.is_pdf() {
                    if let Some((mime, b64)) = att.parse_data_url_base64() {
                        parts.push(json!({
                            "inlineData": {
                                "mimeType": mime,
                                "data": b64
                            }
                        }));
                    }
                } else {
                    return Err(StorageError::Ai(format!(
                        "Gemini에서 지원하지 않는 첨부 파일 형식입니다: '{}' ({}). 이미지, PDF 또는 텍스트 파일을 첨부해 주세요.",
                        att.name, att.mime_type
                    )));
                }
            }
            if parts.is_empty() {
                parts.push(json!({ "text": "첨부된 내용을 확인해 주세요." }));
            }
            contents.push(json!({ "role": role, "parts": parts }));
        }
        let mut actions = Vec::new();
        let url = format!(
            "{}/{model}:generateContent?key={api_key}",
            self.endpoints.gemini_api_base.trim_end_matches('/')
        );
        let gemini_budget: Option<u64> = match thinking_level {
            AiThinkingLevel::Auto => None,
            AiThinkingLevel::Off => Some(0),
            AiThinkingLevel::Low => Some(1024),
            AiThinkingLevel::Medium => Some(4096),
            AiThinkingLevel::High => Some(8192),
        };
        let mut use_thinking = gemini_budget.is_some();
        let system = if read_only {
            format!(
                "{SYSTEM_PROMPT}\n(Note: Read-only mode is active. Only read tools are available.)"
            )
        } else {
            SYSTEM_PROMPT.to_string()
        };

        let mut round = 0usize;
        while round < MAX_TOOL_ROUNDS {
            let mut body = json!({
                "systemInstruction": { "parts": [{ "text": system }] },
                "tools": [{ "functionDeclarations": declarations }],
                "contents": contents
            });
            if use_thinking
                && let Some(budget) = gemini_budget
                && let Some(obj) = body.as_object_mut()
            {
                obj.insert(
                    "generationConfig".to_string(),
                    json!({
                        "thinkingConfig": {
                            "thinkingBudget": budget
                        }
                    }),
                );
            }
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
                if use_thinking && is_thinking_unsupported_error(status.as_u16(), msg) {
                    use_thinking = false;
                    continue;
                }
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
            round += 1;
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
        thinking_level: AiThinkingLevel,
        input_messages: &[AiChatMessage],
        read_only: bool,
        is_local: bool,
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
        let mut has_images = false;
        for m in input_messages {
            let role = match m.role {
                AiChatRole::User => "user",
                AiChatRole::Assistant => "assistant",
            };
            let has_binary = m.attachments.iter().any(|a| a.text_content.is_none());
            if !has_binary {
                let text = build_combined_user_text(&m.content, &m.attachments);
                messages.push(json!({ "role": role, "content": text }));
                continue;
            }
            let mut parts = Vec::new();
            let text = build_combined_user_text(&m.content, &m.attachments);
            if !text.trim().is_empty() {
                parts.push(json!({ "type": "text", "text": text }));
            }
            for att in &m.attachments {
                if att.text_content.is_some() {
                    continue;
                }
                if att.is_image() {
                    if let Some(data_url) = att.data_url.as_deref() {
                        has_images = true;
                        parts.push(json!({
                            "type": "image_url",
                            "image_url": { "url": data_url }
                        }));
                    }
                } else if !is_local && att.is_pdf() {
                    if let Some(data_url) = att.data_url.as_deref() {
                        parts.push(json!({
                            "type": "file",
                            "file": {
                                "filename": att.name,
                                "file_data": data_url
                            }
                        }));
                    }
                } else if is_local {
                    return Err(StorageError::Ai(format!(
                        "로컬 LLM은 '{}' ({}) 같은 바이너리 파일을 직접 처리할 수 없습니다. 텍스트 파일(.txt, .md, .csv, .json 등) 또는 Vision 지원 모델용 이미지를 첨부하거나 클라우드 AI(Claude/Gemini/ChatGPT)를 사용해 주세요.",
                        att.name, att.mime_type
                    )));
                } else {
                    return Err(StorageError::Ai(format!(
                        "{provider_label}에서 지원하지 않는 첨부 파일 형식입니다: '{}' ({}). 이미지, PDF 또는 텍스트 파일을 첨부해 주세요.",
                        att.name, att.mime_type
                    )));
                }
            }
            if parts.is_empty() {
                parts.push(json!({ "type": "text", "text": "첨부된 내용을 확인해 주세요." }));
            }
            messages.push(json!({ "role": role, "content": parts }));
        }
        let mut actions = Vec::new();
        let mut use_tools = true;
        let reasoning_effort: Option<&'static str> = match thinking_level {
            AiThinkingLevel::Low => Some("low"),
            AiThinkingLevel::Medium => Some("medium"),
            AiThinkingLevel::High => Some("high"),
            AiThinkingLevel::Auto | AiThinkingLevel::Off => None,
        };
        let mut use_reasoning = reasoning_effort.is_some();

        let mut round = 0usize;
        while round < MAX_TOOL_ROUNDS {
            let mut body = if use_tools {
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
            if use_reasoning
                && let Some(effort) = reasoning_effort
                && let Some(obj) = body.as_object_mut()
            {
                obj.insert("reasoning_effort".to_string(), json!(effort));
            }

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
                let status_u16 = status.as_u16();
                if is_local
                    && use_tools
                    && round == 0
                    && status_u16 == 400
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
                if use_reasoning && is_thinking_unsupported_error(status_u16, msg) {
                    use_reasoning = false;
                    continue;
                }
                if has_images
                    && is_local
                    && (is_local_vision_unsupported_error(status_u16, msg)
                        || matches!(status_u16, 400 | 422))
                {
                    return Err(StorageError::Ai(format!(
                        "선택한 로컬 LLM 모델('{model}')이 이미지 입력(Vision)을 지원하지 않거나 이미지 요청을 처리하지 못했습니다. Qwen2.5-VL, Gemma 3, LLaVA, Llama 3.2 Vision 등 멀티모달 모델로 변경하거나 이미지를 제외하고 다시 시도해 주세요. (서버 응답: {msg})"
                    )));
                }
                if has_images && !is_local && is_local_vision_unsupported_error(status_u16, msg) {
                    return Err(StorageError::Ai(format!(
                        "선택한 {provider_label} 모델('{model}')이 이미지 입력을 지원하지 않습니다. Vision 지원 모델로 변경하거나 이미지를 제외하고 다시 시도해 주세요. (서버 응답: {msg})"
                    )));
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
            round += 1;
        }

        Err(StorageError::Ai(
            "도구 호출 반복 한도를 초과했습니다.".to_string(),
        ))
    }
}

/// Builds a Gemini `functionDeclarations` entry, omitting `parameters` for zero-argument tools.
fn gemini_function_declaration(spec: &ToolSpec) -> Value {
    let mut declaration = json!({
        "name": spec.name,
        "description": spec.description
    });
    if let Some(params) = sanitize_schema_for_gemini(&spec.input_schema)
        && let Some(obj) = declaration.as_object_mut()
    {
        obj.insert("parameters".to_string(), params);
    }
    declaration
}

fn gemini_scalar_type(json_type: &str) -> Option<&'static str> {
    match json_type {
        "string" => Some("STRING"),
        "number" => Some("NUMBER"),
        "integer" => Some("INTEGER"),
        "boolean" => Some("BOOLEAN"),
        "array" => Some("ARRAY"),
        "object" => Some("OBJECT"),
        _ => None,
    }
}

/// Converts a JSON Schema into the OpenAPI-style subset accepted by Gemini `generateContent`.
///
/// Gemini's `type` is a single enum value, so `["string", "null"]` becomes `STRING` with
/// `nullable: true`. Unsupported keywords are dropped. Returns `None` for non-object input and
/// for `OBJECT` schemas without any properties, which Gemini rejects.
fn sanitize_schema_for_gemini(schema: &Value) -> Option<Value> {
    let source = schema.as_object()?;
    let mut out = serde_json::Map::new();
    let mut nullable = source.get("nullable").and_then(Value::as_bool) == Some(true);

    let json_type = match source.get("type") {
        Some(Value::String(t)) => Some(t.as_str()),
        Some(Value::Array(types)) => {
            let mut names = types.iter().filter_map(Value::as_str);
            nullable |= names.clone().any(|t| t == "null");
            names.find(|t| *t != "null")
        }
        _ => None,
    };
    let gemini_type = json_type.and_then(gemini_scalar_type);
    if let Some(t) = gemini_type {
        out.insert("type".to_string(), json!(t));
    }

    for key in ["description", "format"] {
        if let Some(value) = source.get(key) {
            out.insert(key.to_string(), value.clone());
        }
    }

    if let Some(values) = source.get("enum").and_then(Value::as_array) {
        nullable |= values.iter().any(Value::is_null);
        let strings: Vec<Value> = values.iter().filter(|v| v.is_string()).cloned().collect();
        if !strings.is_empty() {
            out.insert("enum".to_string(), Value::Array(strings));
        }
    }

    let properties: serde_json::Map<String, Value> = source
        .get("properties")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter_map(|(name, child)| Some((name.clone(), sanitize_schema_for_gemini(child)?)))
        .collect();
    if properties.is_empty() {
        if gemini_type == Some("OBJECT") {
            return None;
        }
    } else {
        let required: Vec<Value> = source
            .get("required")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|name| name.as_str().is_some_and(|n| properties.contains_key(n)))
            .cloned()
            .collect();
        if !required.is_empty() {
            out.insert("required".to_string(), Value::Array(required));
        }
        out.insert("properties".to_string(), Value::Object(properties));
    }

    if let Some(items) = source.get("items").and_then(sanitize_schema_for_gemini) {
        out.insert("items".to_string(), items);
    }
    if nullable {
        out.insert("nullable".to_string(), json!(true));
    }
    Some(Value::Object(out))
}

fn validate_chat_attachments(messages: &[AiChatMessage]) -> Result<(), StorageError> {
    for msg in messages {
        if msg.attachments.len() > MAX_AI_ATTACHMENTS_PER_MESSAGE {
            return Err(StorageError::Ai(format!(
                "한 메시지에 첨부할 수 있는 파일은 최대 {MAX_AI_ATTACHMENTS_PER_MESSAGE}개입니다."
            )));
        }
        for att in &msg.attachments {
            att.validate()?;
        }
    }
    Ok(())
}

fn build_combined_user_text(content: &str, attachments: &[AiAttachment]) -> String {
    let extra = format_text_attachments(attachments);
    if extra.is_empty() {
        content.to_string()
    } else if content.trim().is_empty() {
        extra.trim_start().to_string()
    } else {
        format!("{content}{extra}")
    }
}

fn format_text_attachments(attachments: &[AiAttachment]) -> String {
    let mut out = String::new();
    for att in attachments {
        if let Some(ref text) = att.text_content {
            let total_chars = text.chars().count();
            let snippet: String = if total_chars > MAX_AI_TEXT_ATTACHMENT_CHARS {
                let mut s: String = text.chars().take(MAX_AI_TEXT_ATTACHMENT_CHARS).collect();
                s.push_str("\n... (파일이 길어 일부만 포함됨)");
                s
            } else {
                text.clone()
            };
            out.push_str(&format!(
                "\n\n[첨부 파일: {} ({})]\n{}\n[/첨부 파일]",
                att.name, att.mime_type, snippet
            ));
        }
    }
    out
}

fn is_local_vision_unsupported_error(status: u16, msg: &str) -> bool {
    if !matches!(status, 400 | 404 | 415 | 422 | 500) {
        return false;
    }
    let lower = msg.to_ascii_lowercase();
    [
        "vision",
        "image",
        "multimodal",
        "mmproj",
        "expected string",
        "content must be a string",
        "cannot unmarshal array",
        "invalid content",
        "unsupported media",
        "does not support",
        "not support",
    ]
    .iter()
    .any(|kw| lower.contains(kw))
}

fn is_thinking_unsupported_error(status: u16, msg: &str) -> bool {
    if status != 400 {
        return false;
    }
    let lower = msg.to_ascii_lowercase();
    [
        "thinking",
        "budget_tokens",
        "reasoning_effort",
        "reasoning",
        "unknown field",
        "unrecognized",
    ]
    .iter()
    .any(|kw| lower.contains(kw))
}

#[cfg(test)]
mod tests {
    use super::*;

    const GEMINI_TYPES: [&str; 6] = ["STRING", "NUMBER", "INTEGER", "BOOLEAN", "ARRAY", "OBJECT"];

    /// Walks `source` and its sanitized form together so that silently dropped nodes also fail.
    fn assert_gemini_schema(path: &str, source: &Value, schema: &Value) {
        let ty = schema["type"]
            .as_str()
            .unwrap_or_else(|| panic!("{path}: type must be a scalar, got {}", schema["type"]));
        assert!(GEMINI_TYPES.contains(&ty), "{path}: unexpected type {ty}");

        if let Some(values) = schema.get("enum") {
            let values = values.as_array().unwrap();
            assert!(!values.is_empty(), "{path}: empty enum");
            assert!(values.iter().all(Value::is_string), "{path}: {values:?}");
        }

        let source_nullable = source["type"]
            .as_array()
            .is_some_and(|types| types.contains(&json!("null")));
        assert_eq!(
            schema.get("nullable"),
            source_nullable.then_some(&json!(true)),
            "{path}: nullable"
        );
        assert_eq!(
            schema.get("description"),
            source.get("description"),
            "{path}: description"
        );
        assert_eq!(
            schema.get("required"),
            source.get("required"),
            "{path}: required"
        );

        if ty == "OBJECT" {
            let props = schema["properties"].as_object().unwrap();
            let source_props = source["properties"].as_object().unwrap();
            assert!(!props.is_empty(), "{path}: empty properties");
            assert_eq!(props.len(), source_props.len(), "{path}: dropped property");
            for (name, child) in props {
                assert_gemini_schema(&format!("{path}.{name}"), &source_props[name], child);
            }
        }
        if ty == "ARRAY" {
            assert_gemini_schema(&format!("{path}[]"), &source["items"], &schema["items"]);
        }
    }

    fn declaration(name: &str) -> Value {
        let specs = cofestory_tool_specs(false);
        gemini_function_declaration(specs.iter().find(|s| s.name == name).unwrap())
    }

    #[test]
    fn gemini_declarations_are_valid_for_every_tool() {
        for read_only in [false, true] {
            let specs = cofestory_tool_specs(read_only);
            assert!(!specs.is_empty());
            for spec in &specs {
                let decl = gemini_function_declaration(spec);
                assert_eq!(decl["name"], spec.name);
                assert_eq!(decl["description"], spec.description);
                match decl.get("parameters") {
                    Some(params) => assert_gemini_schema(spec.name, &spec.input_schema, params),
                    None => assert_eq!(spec.name, "list_roasteries"),
                }
            }
        }
    }

    #[test]
    fn gemini_nullable_update_fields_use_scalar_types() {
        for (tool, field, expected) in [
            ("update_bean", "roastery", "STRING"),
            ("update_bean", "roast_level", "STRING"),
            ("update_brewing_note", "actual_micron", "INTEGER"),
            ("update_equipment", "dripper_shape", "STRING"),
        ] {
            let decl = declaration(tool);
            let schema = &decl["parameters"]["properties"][field];
            assert_eq!(schema["type"], expected, "{tool}.{field}");
            assert_eq!(schema["nullable"], true, "{tool}.{field}");
        }
        assert_eq!(
            declaration("update_equipment")["parameters"]["properties"]["dripper_shape"]["enum"],
            json!(["cone", "flat_bottom", "hybrid"])
        );
    }

    #[test]
    fn gemini_zero_argument_tool_omits_parameters() {
        let decl = declaration("list_roasteries");
        assert_eq!(decl["name"], "list_roasteries");
        assert!(decl.get("parameters").is_none());
    }

    #[test]
    fn sanitize_schema_drops_unsupported_keys_and_filters_required() {
        let schema = json!({
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "title": "Demo",
            "type": "object",
            "additionalProperties": false,
            "required": ["when", "empty", "missing"],
            "properties": {
                "when": { "type": "string", "format": "date-time", "default": "x" },
                "empty": { "type": "object", "properties": {} },
                "invalid": true,
                // A property named like a schema keyword must be treated as a property.
                "type": { "type": ["null", "string"], "enum": [null] },
                "tags": {
                    "type": "array",
                    "items": { "type": "string", "enum": ["a", 1, null], "title": "Tag" }
                }
            }
        });
        assert_eq!(
            sanitize_schema_for_gemini(&schema),
            Some(json!({
                "type": "OBJECT",
                "required": ["when"],
                "properties": {
                    "when": { "type": "STRING", "format": "date-time" },
                    "type": { "type": "STRING", "nullable": true },
                    "tags": {
                        "type": "ARRAY",
                        "items": { "type": "STRING", "enum": ["a"], "nullable": true }
                    }
                }
            }))
        );
    }

    #[test]
    fn sanitize_schema_returns_none_without_usable_object() {
        for schema in [
            json!(null),
            json!("string"),
            json!(["object"]),
            json!({ "type": "object" }),
            json!({ "type": "object", "properties": {} }),
        ] {
            assert_eq!(sanitize_schema_for_gemini(&schema), None, "{schema}");
        }
    }
}
