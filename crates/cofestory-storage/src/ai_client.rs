use std::sync::Arc;
use std::time::Duration;

use cofestory_core::{
    AiChatRequest, AiChatResponse, AiChatRole, AiConfigDto, AiProvider, AiToolAction,
    UpdateAiConfigRequest,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::ai_tools::{cofestory_tool_specs, execute_cofestory_tool};
use crate::error::StorageError;
use crate::repository::StorageRepository;
use crate::secrets::{KEY_AI_ANTHROPIC_KEY, KEY_AI_GEMINI_KEY, KEY_AI_OPENAI_KEY, SecretStore};
use crate::sqlite::SqliteRepository;

const AI_SETTINGS_PREF_KEY: &str = "ai_config_v1";
const MAX_TOOL_ROUNDS: usize = 6;
const SYSTEM_PROMPT: &str = "You are CofeStory's coffee assistant. You help users look up, explain, and register pour-over recipes, coffee beans, brewing equipment, and brewing notes using the provided tools. Respond concisely in Korean unless the user writes in another language. When you call a mutation tool, briefly summarize what was saved.";

/// Configurable API endpoints for each supported provider (allows offline mock testing).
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
struct StoredAiSettings {
    active_provider: AiProvider,
    model: Option<String>,
}

impl Default for StoredAiSettings {
    fn default() -> Self {
        Self {
            active_provider: AiProvider::Anthropic,
            model: None,
        }
    }
}

/// Multi-provider in-app AI assistant service using OS/encrypted secret storage for API keys.
pub struct AiService {
    repo: Arc<SqliteRepository>,
    secrets: Arc<dyn SecretStore>,
    endpoints: AiProviderEndpoints,
    http: reqwest::Client,
}

impl AiService {
    pub fn new(
        repo: Arc<SqliteRepository>,
        secrets: Arc<dyn SecretStore>,
        endpoints: AiProviderEndpoints,
    ) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(60))
            .build()
            .unwrap_or_default();
        Self {
            repo,
            secrets,
            endpoints,
            http,
        }
    }

    fn secret_key_for(provider: AiProvider) -> &'static str {
        match provider {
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

    fn has_key(&self, provider: AiProvider) -> bool {
        self.secrets
            .get(Self::secret_key_for(provider))
            .ok()
            .flatten()
            .is_some_and(|v| !v.trim().is_empty())
    }

    pub async fn get_config(&self) -> Result<AiConfigDto, StorageError> {
        let settings = self.load_settings().await?;
        let model = settings
            .model
            .filter(|m| !m.trim().is_empty())
            .unwrap_or_else(|| settings.active_provider.default_model().to_string());
        Ok(AiConfigDto {
            active_provider: settings.active_provider,
            model,
            has_anthropic_key: self.has_key(AiProvider::Anthropic),
            has_gemini_key: self.has_key(AiProvider::Gemini),
            has_openai_key: self.has_key(AiProvider::OpenAi),
            secret_storage_backend: self.secrets.backend_label().to_string(),
        })
    }

    pub async fn update_config(
        &self,
        req: UpdateAiConfigRequest,
    ) -> Result<AiConfigDto, StorageError> {
        if let Some(key) = req
            .api_key
            .as_deref()
            .map(str::trim)
            .filter(|k| !k.is_empty())
        {
            let target = req.key_provider.unwrap_or(req.active_provider);
            self.secrets.set(Self::secret_key_for(target), key)?;
        }
        let model = req
            .model
            .map(|m| m.trim().to_string())
            .filter(|m| !m.is_empty());
        self.save_settings(&StoredAiSettings {
            active_provider: req.active_provider,
            model,
        })
        .await?;
        self.get_config().await
    }

    pub async fn delete_api_key(&self, provider: AiProvider) -> Result<AiConfigDto, StorageError> {
        self.secrets.delete(Self::secret_key_for(provider))?;
        self.get_config().await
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
            .or_else(|| {
                settings
                    .model
                    .filter(|m| !m.trim().is_empty() && provider == settings.active_provider)
            })
            .unwrap_or_else(|| provider.default_model().to_string());

        let api_key = self
            .secrets
            .get(Self::secret_key_for(provider))?
            .filter(|k| !k.trim().is_empty())
            .ok_or_else(|| {
                StorageError::SecretStore(format!(
                    "{} API 키가 설정되지 않았습니다. 설정 화면에서 API 키를 입력해 주세요.",
                    provider.label()
                ))
            })?;

        let (reply, tool_actions) = match provider {
            AiProvider::Anthropic => self.run_anthropic(&api_key, &model, &req.messages).await?,
            AiProvider::Gemini => self.run_gemini(&api_key, &model, &req.messages).await?,
            AiProvider::OpenAi => self.run_openai(&api_key, &model, &req.messages).await?,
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

    async fn run_anthropic(
        &self,
        api_key: &str,
        model: &str,
        input_messages: &[cofestory_core::AiChatMessage],
    ) -> Result<(String, Vec<AiToolAction>), StorageError> {
        let tools: Vec<Value> = cofestory_tool_specs()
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

        for _ in 0..MAX_TOOL_ROUNDS {
            let body = json!({
                "model": model,
                "max_tokens": 2048,
                "system": SYSTEM_PROMPT,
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
                let out = execute_cofestory_tool(&self.repo, tu_name, tu_input).await;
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
        input_messages: &[cofestory_core::AiChatMessage],
    ) -> Result<(String, Vec<AiToolAction>), StorageError> {
        let declarations: Vec<Value> = cofestory_tool_specs()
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

        for _ in 0..MAX_TOOL_ROUNDS {
            let body = json!({
                "systemInstruction": { "parts": [{ "text": SYSTEM_PROMPT }] },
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
                let out = execute_cofestory_tool(&self.repo, fn_name, fn_args).await;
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

    async fn run_openai(
        &self,
        api_key: &str,
        model: &str,
        input_messages: &[cofestory_core::AiChatMessage],
    ) -> Result<(String, Vec<AiToolAction>), StorageError> {
        let tools: Vec<Value> = cofestory_tool_specs()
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
        let mut messages = vec![json!({ "role": "system", "content": SYSTEM_PROMPT })];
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

        for _ in 0..MAX_TOOL_ROUNDS {
            let body = json!({
                "model": model,
                "messages": messages,
                "tools": tools
            });
            let resp = self
                .http
                .post(&self.endpoints.openai_chat_url)
                .bearer_auth(api_key)
                .json(&body)
                .send()
                .await
                .map_err(|e| StorageError::Ai(format!("OpenAI 요청 실패: {e}")))?;
            let status = resp.status();
            let val: Value = resp
                .json()
                .await
                .map_err(|e| StorageError::Ai(format!("OpenAI 응답 파싱 실패: {e}")))?;
            if !status.is_success() {
                let msg = val
                    .pointer("/error/message")
                    .and_then(Value::as_str)
                    .unwrap_or("API error");
                return Err(StorageError::Ai(format!("OpenAI 오류 ({status}): {msg}")));
            }

            let Some(assistant_msg) = val.pointer("/choices/0/message").cloned() else {
                return Err(StorageError::Ai(
                    "OpenAI 응답 메시지가 비어 있습니다.".into(),
                ));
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
                let args_str = tc
                    .pointer("/function/arguments")
                    .and_then(Value::as_str)
                    .unwrap_or("{}");
                let args_val: Value = serde_json::from_str(args_str).unwrap_or(json!({}));
                let out = execute_cofestory_tool(&self.repo, fn_name, &args_val).await;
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
