use std::path::PathBuf;

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

use crate::types::{AccessMode, ModelInfo, ProviderProtocol, ReasoningEffort, ThemeMode};

/// Configured AI backend or local CLI agent harness.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderConfig {
    pub id: String,
    pub name: String,
    pub protocol: ProviderProtocol,
    pub base_url: String,
    /// Optional environment variable checked if no OS keyring entry is present.
    pub api_key_env: Option<String>,
    /// For `ProviderProtocol::CliHarness`, executable name or absolute path (e.g. "claude", "codex", "opencode").
    pub cli_command: Option<String>,
    /// Default CLI flags appended before the prompt.
    pub cli_args: Vec<String>,
    pub enabled: bool,
    pub models: Vec<ModelInfo>,
}

/// Persisted application configuration (stored as JSON alongside SQLite db).
/// API keys are NEVER stored in this file — they live in the OS keyring or env vars.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub theme: ThemeMode,
    pub default_provider_id: String,
    pub default_model_id: String,
    pub default_access_mode: AccessMode,
    pub default_reasoning_effort: ReasoningEffort,
    pub max_agent_steps: usize,
    pub command_timeout_secs: u64,
    pub sidebar_visible: bool,
    pub auto_git_checkpoints: bool,
    pub providers: Vec<ProviderConfig>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            theme: ThemeMode::Dark,
            default_provider_id: "openai".to_string(),
            default_model_id: "gpt-4.1".to_string(),
            default_access_mode: AccessMode::AskFirst,
            default_reasoning_effort: ReasoningEffort::Medium,
            max_agent_steps: 24,
            command_timeout_secs: 120,
            sidebar_visible: true,
            auto_git_checkpoints: true,
            providers: default_providers(),
        }
    }
}

impl AppConfig {
    pub fn data_dir() -> PathBuf {
        if let Ok(custom) = std::env::var("RIFTCODE_HOME")
            && !custom.trim().is_empty()
        {
            return PathBuf::from(custom);
        }
        ProjectDirs::from("dev", "rifit3", "riftcode")
            .map(|d| d.data_local_dir().to_path_buf())
            .unwrap_or_else(|| PathBuf::from(".riftcode"))
    }

    pub fn config_path() -> PathBuf {
        Self::data_dir().join("config.json")
    }

    pub fn db_path() -> PathBuf {
        Self::data_dir().join("riftcode.db")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        match std::fs::read_to_string(&path) {
            Ok(raw) => serde_json::from_str::<AppConfig>(&raw).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let dir = Self::data_dir();
        std::fs::create_dir_all(&dir).map_err(|e| format!("create data dir: {e}"))?;
        let path = Self::config_path();
        let json =
            serde_json::to_string_pretty(self).map_err(|e| format!("serialize config: {e}"))?;
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, json).map_err(|e| format!("write temp config: {e}"))?;
        std::fs::rename(&tmp, &path).map_err(|e| format!("commit config: {e}"))?;
        Ok(())
    }

    pub fn provider(&self, id: &str) -> Option<&ProviderConfig> {
        self.providers.iter().find(|p| p.id == id)
    }

    pub fn provider_mut(&mut self, id: &str) -> Option<&mut ProviderConfig> {
        self.providers.iter_mut().find(|p| p.id == id)
    }

    pub fn all_visible_models(&self) -> Vec<(String, String, ModelInfo)> {
        let mut out = Vec::new();
        for p in &self.providers {
            if !p.enabled {
                continue;
            }
            for m in &p.models {
                if m.visible {
                    out.push((p.id.clone(), p.name.clone(), m.clone()));
                }
            }
        }
        out.sort_by_key(|(_, _, m)| !m.favorite);
        out
    }

    pub fn add_custom_model(
        &mut self,
        provider_id: &str,
        model_id: &str,
        display_name: &str,
    ) -> bool {
        if let Some(p) = self.provider_mut(provider_id) {
            if p.models.iter().any(|m| m.id == model_id) {
                return false;
            }
            p.models.push(ModelInfo {
                id: model_id.to_string(),
                display_name: display_name.to_string(),
                provider_id: provider_id.to_string(),
                supports_reasoning: true,
                context_window: 128_000,
                favorite: false,
                visible: true,
            });
            return true;
        }
        false
    }
}

fn model(
    provider_id: &str,
    id: &str,
    display_name: &str,
    reasoning: bool,
    ctx: u32,
    fav: bool,
) -> ModelInfo {
    ModelInfo {
        id: id.to_string(),
        display_name: display_name.to_string(),
        provider_id: provider_id.to_string(),
        supports_reasoning: reasoning,
        context_window: ctx,
        favorite: fav,
        visible: true,
    }
}

pub fn default_providers() -> Vec<ProviderConfig> {
    vec![
        ProviderConfig {
            id: "openai".to_string(),
            name: "OpenAI".to_string(),
            protocol: ProviderProtocol::OpenAiCompat,
            base_url: "https://api.openai.com/v1".to_string(),
            api_key_env: Some("OPENAI_API_KEY".to_string()),
            cli_command: None,
            cli_args: Vec::new(),
            enabled: true,
            models: vec![
                model("openai", "gpt-4.1", "GPT-4.1", false, 1_000_000, true),
                model(
                    "openai",
                    "gpt-4.1-mini",
                    "GPT-4.1 Mini",
                    false,
                    1_000_000,
                    false,
                ),
                model("openai", "o3", "o3", true, 200_000, false),
                model("openai", "o4-mini", "o4-mini", true, 200_000, false),
            ],
        },
        ProviderConfig {
            id: "anthropic".to_string(),
            name: "Anthropic".to_string(),
            protocol: ProviderProtocol::Anthropic,
            base_url: "https://api.anthropic.com".to_string(),
            api_key_env: Some("ANTHROPIC_API_KEY".to_string()),
            cli_command: None,
            cli_args: Vec::new(),
            enabled: true,
            models: vec![
                model(
                    "anthropic",
                    "claude-sonnet-4-20250514",
                    "Claude Sonnet 4",
                    true,
                    200_000,
                    true,
                ),
                model(
                    "anthropic",
                    "claude-opus-4-20250514",
                    "Claude Opus 4",
                    true,
                    200_000,
                    false,
                ),
                model(
                    "anthropic",
                    "claude-3-5-haiku-20241022",
                    "Claude Haiku 3.5",
                    false,
                    200_000,
                    false,
                ),
            ],
        },
        ProviderConfig {
            id: "gemini".to_string(),
            name: "Google Gemini".to_string(),
            protocol: ProviderProtocol::Gemini,
            base_url: "https://generativelanguage.googleapis.com".to_string(),
            api_key_env: Some("GEMINI_API_KEY".to_string()),
            cli_command: None,
            cli_args: Vec::new(),
            enabled: true,
            models: vec![
                model(
                    "gemini",
                    "gemini-2.5-pro",
                    "Gemini 2.5 Pro",
                    true,
                    1_048_576,
                    true,
                ),
                model(
                    "gemini",
                    "gemini-2.5-flash",
                    "Gemini 2.5 Flash",
                    true,
                    1_048_576,
                    false,
                ),
            ],
        },
        ProviderConfig {
            id: "deepseek".to_string(),
            name: "DeepSeek".to_string(),
            protocol: ProviderProtocol::OpenAiCompat,
            base_url: "https://api.deepseek.com/v1".to_string(),
            api_key_env: Some("DEEPSEEK_API_KEY".to_string()),
            cli_command: None,
            cli_args: Vec::new(),
            enabled: true,
            models: vec![
                model(
                    "deepseek",
                    "deepseek-chat",
                    "DeepSeek Chat",
                    false,
                    128_000,
                    false,
                ),
                model(
                    "deepseek",
                    "deepseek-reasoner",
                    "DeepSeek Reasoner",
                    true,
                    128_000,
                    false,
                ),
            ],
        },
        ProviderConfig {
            id: "openrouter".to_string(),
            name: "OpenRouter".to_string(),
            protocol: ProviderProtocol::OpenAiCompat,
            base_url: "https://openrouter.ai/api/v1".to_string(),
            api_key_env: Some("OPENROUTER_API_KEY".to_string()),
            cli_command: None,
            cli_args: Vec::new(),
            enabled: true,
            models: vec![
                model(
                    "openrouter",
                    "deepseek/deepseek-chat-v3-0324:free",
                    "DeepSeek V3 (Free)",
                    false,
                    128_000,
                    true,
                ),
                model(
                    "openrouter",
                    "qwen/qwen3-coder:free",
                    "Qwen3 Coder (Free)",
                    true,
                    128_000,
                    false,
                ),
                model(
                    "openrouter",
                    "meta-llama/llama-3.3-70b-instruct:free",
                    "Llama 3.3 70B (Free)",
                    false,
                    128_000,
                    false,
                ),
                model(
                    "openrouter",
                    "anthropic/claude-sonnet-4",
                    "Claude Sonnet 4 (OR)",
                    true,
                    200_000,
                    false,
                ),
            ],
        },
        ProviderConfig {
            id: "groq".to_string(),
            name: "Groq (Free tier)".to_string(),
            protocol: ProviderProtocol::OpenAiCompat,
            base_url: "https://api.groq.com/openai/v1".to_string(),
            api_key_env: Some("GROQ_API_KEY".to_string()),
            cli_command: None,
            cli_args: Vec::new(),
            enabled: true,
            models: vec![
                model(
                    "groq",
                    "llama-3.3-70b-versatile",
                    "Llama 3.3 70B (Groq)",
                    false,
                    128_000,
                    false,
                ),
                model(
                    "groq",
                    "qwen-qwq-32b",
                    "QwQ 32B Reasoning (Groq)",
                    true,
                    128_000,
                    false,
                ),
            ],
        },
        ProviderConfig {
            id: "ollama".to_string(),
            name: "Ollama (Local)".to_string(),
            protocol: ProviderProtocol::OpenAiCompat,
            base_url: "http://127.0.0.1:11434/v1".to_string(),
            api_key_env: None,
            cli_command: None,
            cli_args: Vec::new(),
            enabled: true,
            models: vec![
                model(
                    "ollama",
                    "qwen2.5-coder:7b",
                    "Qwen 2.5 Coder 7B (Local)",
                    false,
                    32_768,
                    false,
                ),
                model(
                    "ollama",
                    "deepseek-coder-v2:16b",
                    "DeepSeek Coder V2 16B",
                    false,
                    64_000,
                    false,
                ),
                model(
                    "ollama",
                    "llama3.2:latest",
                    "Llama 3.2 (Local)",
                    false,
                    128_000,
                    false,
                ),
            ],
        },
        ProviderConfig {
            id: "custom".to_string(),
            name: "Custom Endpoint".to_string(),
            protocol: ProviderProtocol::OpenAiCompat,
            base_url: "http://127.0.0.1:8080/v1".to_string(),
            api_key_env: Some("RIFTCODE_CUSTOM_API_KEY".to_string()),
            cli_command: None,
            cli_args: Vec::new(),
            enabled: false,
            models: vec![model(
                "custom",
                "local-model",
                "Custom Local Model",
                false,
                64_000,
                false,
            )],
        },
        ProviderConfig {
            id: "cli-claude".to_string(),
            name: "Claude Code CLI".to_string(),
            protocol: ProviderProtocol::CliHarness,
            base_url: String::new(),
            api_key_env: None,
            cli_command: Some("claude".to_string()),
            cli_args: vec!["--print".to_string()],
            enabled: true,
            models: vec![model(
                "cli-claude",
                "claude-cli",
                "Claude Code (local CLI)",
                true,
                200_000,
                false,
            )],
        },
        ProviderConfig {
            id: "cli-codex".to_string(),
            name: "Codex CLI".to_string(),
            protocol: ProviderProtocol::CliHarness,
            base_url: String::new(),
            api_key_env: None,
            cli_command: Some("codex".to_string()),
            cli_args: vec!["exec".to_string()],
            enabled: true,
            models: vec![model(
                "cli-codex",
                "codex-cli",
                "Codex (local CLI)",
                true,
                200_000,
                false,
            )],
        },
        ProviderConfig {
            id: "cli-opencode".to_string(),
            name: "OpenCode CLI".to_string(),
            protocol: ProviderProtocol::CliHarness,
            base_url: String::new(),
            api_key_env: None,
            cli_command: Some("opencode".to_string()),
            cli_args: vec!["run".to_string()],
            enabled: true,
            models: vec![model(
                "cli-opencode",
                "opencode-cli",
                "OpenCode (local CLI)",
                true,
                128_000,
                false,
            )],
        },
    ]
}
