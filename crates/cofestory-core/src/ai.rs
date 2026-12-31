use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::error::CoreError;

/// Supported LLM providers for the built-in AI assistant (in-app API mode).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiProvider {
    #[default]
    Anthropic,
    Gemini,
    OpenAi,
}

impl AiProvider {
    pub const fn all() -> [Self; 3] {
        [Self::Anthropic, Self::Gemini, Self::OpenAi]
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Anthropic => "anthropic",
            Self::Gemini => "gemini",
            Self::OpenAi => "openai",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Anthropic => "Claude (Anthropic)",
            Self::Gemini => "Gemini (Google)",
            Self::OpenAi => "ChatGPT (OpenAI)",
        }
    }

    pub const fn default_model(self) -> &'static str {
        match self {
            Self::Anthropic => "claude-sonnet-4-20250514",
            Self::Gemini => "gemini-2.5-flash",
            Self::OpenAi => "gpt-4o-mini",
        }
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
            "anthropic" | "claude" => Ok(Self::Anthropic),
            "gemini" | "google" => Ok(Self::Gemini),
            "openai" | "chatgpt" | "gpt" => Ok(Self::OpenAi),
            other => Err(CoreError::InvalidAiProvider {
                value: other.to_string(),
            }),
        }
    }
}

/// Sanitized AI configuration DTO returned to the UI (never exposes API keys).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiConfigDto {
    pub active_provider: AiProvider,
    pub model: String,
    pub has_anthropic_key: bool,
    pub has_gemini_key: bool,
    pub has_openai_key: bool,
    pub secret_storage_backend: String,
}

impl AiConfigDto {
    pub fn has_key_for(&self, provider: AiProvider) -> bool {
        match provider {
            AiProvider::Anthropic => self.has_anthropic_key,
            AiProvider::Gemini => self.has_gemini_key,
            AiProvider::OpenAi => self.has_openai_key,
        }
    }
}

/// Write-only request to update active AI provider, optional model override, and optional API key.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UpdateAiConfigRequest {
    pub active_provider: AiProvider,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub api_key: Option<String>,
    #[serde(default)]
    pub key_provider: Option<AiProvider>,
}

/// Role of a message inside an in-app AI assistant conversation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiChatRole {
    User,
    Assistant,
}

/// Single chat turn sent to or returned from the AI assistant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiChatMessage {
    pub role: AiChatRole,
    pub content: String,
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
