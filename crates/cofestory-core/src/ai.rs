use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::error::CoreError;

/// Default loopback TCP port for the desktop app's optional local MCP HTTP + OpenAPI bridge.
pub const DEFAULT_LOCAL_MCP_PORT: u16 = 37210;

/// Default OpenAI-compatible base URL for Ollama.
pub const DEFAULT_OLLAMA_BASE_URL: &str = "http://localhost:11434/v1";

/// Default OpenAI-compatible base URL for LM Studio.
pub const DEFAULT_LMSTUDIO_BASE_URL: &str = "http://localhost:1234/v1";

/// Maximum number of attachments allowed per chat message.
pub const MAX_AI_ATTACHMENTS_PER_MESSAGE: usize = 5;

/// Maximum raw file size (in bytes) allowed for a single AI attachment (15 MiB).
pub const MAX_AI_ATTACHMENT_BYTES: usize = 15 * 1024 * 1024;

/// Maximum characters included from a single text file attachment.
pub const MAX_AI_TEXT_ATTACHMENT_CHARS: usize = 60_000;

/// Reasoning / thinking depth requested for supported AI models.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiThinkingLevel {
    #[default]
    Auto,
    Off,
    Low,
    Medium,
    High,
}

impl AiThinkingLevel {
    pub const fn all() -> [Self; 5] {
        [Self::Auto, Self::Off, Self::Low, Self::Medium, Self::High]
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Off => "off",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }

    pub const fn label_ko(self) -> &'static str {
        match self {
            Self::Auto => "자동 (모델 기본값)",
            Self::Off => "끄기 (Off)",
            Self::Low => "낮음 (Low)",
            Self::Medium => "보통 (Medium)",
            Self::High => "높음 (High)",
        }
    }

    pub const fn short_label_ko(self) -> &'static str {
        match self {
            Self::Auto => "Thinking: 자동",
            Self::Off => "Thinking: 끄기",
            Self::Low => "Thinking: 낮음",
            Self::Medium => "Thinking: 보통",
            Self::High => "Thinking: 높음",
        }
    }
}

impl fmt::Display for AiThinkingLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for AiThinkingLevel {
    type Err = CoreError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "auto" | "default" | "" => Ok(Self::Auto),
            "off" | "none" | "disabled" => Ok(Self::Off),
            "low" | "minimal" => Ok(Self::Low),
            "medium" | "med" => Ok(Self::Medium),
            "high" => Ok(Self::High),
            other => Err(CoreError::InvalidAiThinkingLevel {
                value: other.to_string(),
            }),
        }
    }
}

/// Supported LLM providers for the in-app AI assistant.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiProvider {
    #[default]
    LocalLlm,
    Anthropic,
    Gemini,
    OpenAi,
}

impl AiProvider {
    pub const fn all() -> [Self; 4] {
        [Self::LocalLlm, Self::Anthropic, Self::Gemini, Self::OpenAi]
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::LocalLlm => "local_llm",
            Self::Anthropic => "anthropic",
            Self::Gemini => "gemini",
            Self::OpenAi => "openai",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::LocalLlm => "로컬 LLM (Ollama · LM Studio)",
            Self::Anthropic => "Claude (Anthropic)",
            Self::Gemini => "Gemini (Google)",
            Self::OpenAi => "ChatGPT (OpenAI)",
        }
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            Self::LocalLlm => "로컬 LLM",
            Self::Anthropic => "Claude",
            Self::Gemini => "Gemini",
            Self::OpenAi => "ChatGPT",
        }
    }

    pub const fn default_model(self) -> &'static str {
        match self {
            Self::LocalLlm => "llama3.2",
            Self::Anthropic => "claude-sonnet-4-20250514",
            Self::Gemini => "gemini-2.5-flash",
            Self::OpenAi => "gpt-4o-mini",
        }
    }

    pub const fn requires_api_key(self) -> bool {
        !matches!(self, Self::LocalLlm)
    }

    pub const fn is_local(self) -> bool {
        matches!(self, Self::LocalLlm)
    }
}

impl fmt::Display for AiProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for AiProvider {
    type Err = CoreError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "local_llm" | "local" | "ollama" | "lmstudio" | "lm_studio" => Ok(Self::LocalLlm),
            "anthropic" | "claude" => Ok(Self::Anthropic),
            "gemini" | "google" => Ok(Self::Gemini),
            "openai" | "chatgpt" | "gpt" => Ok(Self::OpenAi),
            other => Err(CoreError::InvalidAiProvider {
                value: other.to_string(),
            }),
        }
    }
}

/// Live runtime metadata describing the active CofeStory host for AI snippet generation.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AiRuntimeInfoDto {
    pub executable_path: String,
    pub db_path: String,
    pub is_desktop_app: bool,
    pub local_mcp_running: bool,
    pub local_mcp_url: Option<String>,
    pub local_mcp_error: Option<String>,
    pub has_remote_api_token: bool,
    pub remote_token_from_env: bool,
    pub tls_enabled: bool,
    pub public_url_from_env: Option<String>,
}

/// Sanitized AI configuration DTO returned to the UI (never exposes API keys or bearer tokens).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiConfigDto {
    pub active_provider: AiProvider,
    pub model: String,
    #[serde(default)]
    pub thinking_level: AiThinkingLevel,
    pub local_llm_base_url: String,
    pub local_llm_model: String,
    pub anthropic_model: String,
    pub gemini_model: String,
    pub openai_model: String,
    pub has_anthropic_key: bool,
    pub has_gemini_key: bool,
    pub has_openai_key: bool,
    pub has_local_llm_key: bool,
    pub read_only: bool,
    pub local_mcp_enabled: bool,
    pub local_mcp_port: u16,
    pub secret_storage_backend: String,
    #[serde(default)]
    pub runtime: AiRuntimeInfoDto,
}

impl AiConfigDto {
    pub fn has_key_for(&self, provider: AiProvider) -> bool {
        match provider {
            AiProvider::LocalLlm => self.has_local_llm_key,
            AiProvider::Anthropic => self.has_anthropic_key,
            AiProvider::Gemini => self.has_gemini_key,
            AiProvider::OpenAi => self.has_openai_key,
        }
    }

    pub fn is_provider_ready(&self, provider: AiProvider) -> bool {
        match provider {
            AiProvider::LocalLlm => {
                !self.local_llm_base_url.trim().is_empty()
                    && !self.local_llm_model.trim().is_empty()
            }
            AiProvider::Anthropic | AiProvider::Gemini | AiProvider::OpenAi => {
                self.has_key_for(provider)
            }
        }
    }

    pub fn model_for(&self, provider: AiProvider) -> &str {
        match provider {
            AiProvider::LocalLlm => &self.local_llm_model,
            AiProvider::Anthropic => &self.anthropic_model,
            AiProvider::Gemini => &self.gemini_model,
            AiProvider::OpenAi => &self.openai_model,
        }
    }
}

/// Write-only partial update request for AI configuration, local MCP bridge, and secrets.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UpdateAiConfigRequest {
    #[serde(default)]
    pub active_provider: Option<AiProvider>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub thinking_level: Option<AiThinkingLevel>,
    #[serde(default)]
    pub local_llm_base_url: Option<String>,
    #[serde(default)]
    pub api_key: Option<String>,
    #[serde(default)]
    pub key_provider: Option<AiProvider>,
    #[serde(default)]
    pub read_only: Option<bool>,
    #[serde(default)]
    pub local_mcp_enabled: Option<bool>,
    #[serde(default)]
    pub local_mcp_port: Option<u16>,
}

/// One-time response containing a newly generated remote Bearer token and refreshed config DTO.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiTokenGenerateResponse {
    pub token: String,
    pub config: AiConfigDto,
}

/// Request to test connectivity and list models from an OpenAI-compatible local LLM server.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LocalLlmProbeRequest {
    pub base_url: String,
    #[serde(default)]
    pub api_key: Option<String>,
}

/// Result of probing an OpenAI-compatible or Ollama local LLM server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalLlmProbeResponse {
    pub reachable: bool,
    #[serde(default)]
    pub models: Vec<String>,
    pub message: String,
}

/// Role of a message inside an in-app AI assistant conversation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiChatRole {
    User,
    Assistant,
}

/// Single model option returned by provider model discovery APIs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiModelOption {
    pub id: String,
    #[serde(default)]
    pub display_name: Option<String>,
}

/// Request to fetch available models for a cloud or local LLM provider.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiModelsRequest {
    pub provider: AiProvider,
    #[serde(default)]
    pub api_key: Option<String>,
    #[serde(default)]
    pub base_url: Option<String>,
}

/// Response returned after querying a provider's available models endpoint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiModelsResponse {
    pub ok: bool,
    #[serde(default)]
    pub models: Vec<AiModelOption>,
    pub message: String,
}

/// Image or file attachment sent with a user message in the in-app AI assistant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiAttachment {
    pub name: String,
    pub mime_type: String,
    #[serde(default)]
    pub text_content: Option<String>,
    #[serde(default)]
    pub data_url: Option<String>,
    #[serde(default)]
    pub size_bytes: usize,
}

impl AiAttachment {
    pub fn is_image(&self) -> bool {
        self.mime_type
            .trim()
            .to_ascii_lowercase()
            .starts_with("image/")
    }

    pub fn is_pdf(&self) -> bool {
        self.mime_type
            .trim()
            .eq_ignore_ascii_case("application/pdf")
    }

    /// Parses a `data:<mime>;base64,<payload>` URL into `(mime, base64_payload)`.
    pub fn parse_data_url_base64(&self) -> Option<(&str, &str)> {
        let raw = self.data_url.as_deref()?.trim();
        let rest = raw.strip_prefix("data:")?;
        let (meta, payload) = rest.split_once(',')?;
        let mime = meta.strip_suffix(";base64")?;
        if mime.is_empty() || payload.is_empty() {
            return None;
        }
        Some((mime, payload))
    }

    /// Validates attachment filename, size limit, and payload presence.
    pub fn validate(&self) -> Result<(), CoreError> {
        if self.name.trim().is_empty() {
            return Err(CoreError::InvalidAiAttachment {
                reason: "attachment name must not be empty".to_string(),
            });
        }
        if self.size_bytes > MAX_AI_ATTACHMENT_BYTES {
            return Err(CoreError::InvalidAiAttachment {
                reason: format!(
                    "attachment '{}' exceeds max size ({} bytes)",
                    self.name, MAX_AI_ATTACHMENT_BYTES
                ),
            });
        }
        let has_text = self.text_content.as_deref().is_some_and(|s| !s.is_empty());
        let has_data = self.parse_data_url_base64().is_some();
        if !has_text && !has_data {
            return Err(CoreError::InvalidAiAttachment {
                reason: format!(
                    "attachment '{}' must contain text_content or a base64 data_url",
                    self.name
                ),
            });
        }
        Ok(())
    }
}

/// Single chat turn sent to or returned from the AI assistant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiChatMessage {
    pub role: AiChatRole,
    pub content: String,
    #[serde(default)]
    pub attachments: Vec<AiAttachment>,
}

/// Summary of a CofeStory tool action executed during an AI assistant turn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiToolAction {
    pub tool_name: String,
    pub summary: String,
    pub mutated: bool,
    pub is_error: bool,
}

/// Request payload for an in-app AI assistant chat turn.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiChatRequest {
    pub messages: Vec<AiChatMessage>,
    #[serde(default)]
    pub provider: Option<AiProvider>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub thinking_level: Option<AiThinkingLevel>,
}

/// Response returned after completing an in-app AI assistant turn (including tool calls).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiChatResponse {
    pub provider: AiProvider,
    pub model: String,
    pub reply: String,
    #[serde(default)]
    pub tool_actions: Vec<AiToolAction>,
    #[serde(default)]
    pub mutated: bool,
}

/// Validates and normalizes an external remote MCP / OpenAPI origin as `https://...` without trailing slash.
pub fn normalize_https_remote_origin(raw: &str) -> Result<String, CoreError> {
    let trimmed = raw.trim().trim_end_matches('/');
    let rest = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("HTTPS://"))
        .ok_or_else(|| CoreError::InvalidAiUrl {
            value: raw.to_string(),
        })?;
    let host_part = rest.split('/').next().unwrap_or("").trim();
    if host_part.is_empty() || rest.chars().any(char::is_whitespace) {
        return Err(CoreError::InvalidAiUrl {
            value: raw.to_string(),
        });
    }
    Ok(format!("https://{rest}"))
}

/// Validates and normalizes a local/custom OpenAI-compatible LLM base URL (`http://` or `https://`).
pub fn normalize_local_llm_base_url(raw: &str) -> Result<String, CoreError> {
    let trimmed = raw.trim().trim_end_matches('/');
    let (scheme, rest) = if let Some(r) = trimmed
        .strip_prefix("http://")
        .or_else(|| trimmed.strip_prefix("HTTP://"))
    {
        ("http://", r)
    } else if let Some(r) = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("HTTPS://"))
    {
        ("https://", r)
    } else {
        return Err(CoreError::InvalidAiUrl {
            value: raw.to_string(),
        });
    };
    let host_part = rest.split('/').next().unwrap_or("").trim();
    if host_part.is_empty() || rest.chars().any(char::is_whitespace) {
        return Err(CoreError::InvalidAiUrl {
            value: raw.to_string(),
        });
    }
    Ok(format!("{scheme}{rest}"))
}

/// Validates a loopback TCP port for the desktop local MCP HTTP bridge.
pub fn validate_local_mcp_port(port: u16) -> Result<u16, CoreError> {
    if port < 1024 {
        return Err(CoreError::InvalidLocalMcpPort { port });
    }
    Ok(port)
}

fn json_escape_str(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 2);
    out.push('"');
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Formats a ready-to-paste `mcpServers.cofestory` stdio JSON snippet for local desktop AI clients.
pub fn build_stdio_mcp_snippet(command: &str, db_path: &str) -> String {
    let cmd = json_escape_str(command.trim());
    let db = json_escape_str(db_path.trim());
    format!(
        "{{\n  \"mcpServers\": {{\n    \"cofestory\": {{\n      \"command\": {cmd},\n      \"args\": [\"--mcp\", \"--db\", {db}]\n    }}\n  }}\n}}"
    )
}

/// Formats a ready-to-paste HTTP MCP JSON snippet using client-specific URL field name
/// (`"httpUrl"` for Gemini CLI, `"serverUrl"` for Antigravity, `"url"` for LM Studio / generic).
pub fn build_http_mcp_snippet(url: &str, url_key: &str, include_auth_header: bool) -> String {
    let key = json_escape_str(url_key.trim());
    let val = json_escape_str(url.trim());
    if include_auth_header {
        format!(
            "{{\n  \"mcpServers\": {{\n    \"cofestory\": {{\n      {key}: {val},\n      \"headers\": {{\n        \"Authorization\": \"Bearer <YOUR_COFESTORY_API_TOKEN>\"\n      }}\n    }}\n  }}\n}}"
        )
    } else {
        format!(
            "{{\n  \"mcpServers\": {{\n    \"cofestory\": {{\n      {key}: {val}\n    }}\n  }}\n}}"
        )
    }
}

/// Formats a `mcpServers.cofestory` snippet using `npx -y mcp-remote` so stdio-only
/// desktop clients (e.g., Claude Desktop / ChatGPT Desktop) can connect to a NAS/remote HTTP(S) MCP URL.
pub fn build_mcp_remote_bridge_snippet(url: &str, include_auth_header: bool) -> String {
    let trimmed = url.trim();
    let mut args = vec![
        json_escape_str("-y"),
        json_escape_str("mcp-remote"),
        json_escape_str(trimmed),
    ];
    if trimmed.to_ascii_lowercase().starts_with("http://") {
        args.push(json_escape_str("--allow-http"));
    }
    if include_auth_header {
        args.push(json_escape_str("--header"));
        args.push(json_escape_str(
            "Authorization: Bearer <YOUR_COFESTORY_API_TOKEN>",
        ));
    }
    let args_json = args.join(",\n        ");
    format!(
        "{{\n  \"mcpServers\": {{\n    \"cofestory\": {{\n      \"command\": \"npx\",\n      \"args\": [\n        {args_json}\n      ]\n    }}\n  }}\n}}"
    )
}
