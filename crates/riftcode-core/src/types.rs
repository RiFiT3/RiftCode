use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Permission boundary for agent tool calls within a thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AccessMode {
    /// Read-only exploration and planning; mutating tools and shell commands are blocked.
    Plan,
    /// Prompt the user before file writes, edits, and shell command execution.
    #[default]
    AskFirst,
    /// Automatically approve workspace edits; prompt before running shell commands.
    AutoEdit,
    /// Allow file edits and shell commands without prompting.
    FullAccess,
}

impl AccessMode {
    pub const ALL: &'static [AccessMode] = &[
        AccessMode::Plan,
        AccessMode::AskFirst,
        AccessMode::AutoEdit,
        AccessMode::FullAccess,
    ];

    pub fn label(self) -> &'static str {
        match self {
            AccessMode::Plan => "Plan only",
            AccessMode::AskFirst => "Ask first",
            AccessMode::AutoEdit => "Auto edit",
            AccessMode::FullAccess => "Full access",
        }
    }

    pub fn as_db(self) -> &'static str {
        match self {
            AccessMode::Plan => "plan",
            AccessMode::AskFirst => "ask_first",
            AccessMode::AutoEdit => "auto_edit",
            AccessMode::FullAccess => "full_access",
        }
    }

    pub fn from_db(s: &str) -> Self {
        match s {
            "plan" => AccessMode::Plan,
            "auto_edit" => AccessMode::AutoEdit,
            "full_access" => AccessMode::FullAccess,
            _ => AccessMode::AskFirst,
        }
    }

    /// True if the tool action is blocked outright in this mode.
    pub fn is_blocked(self, is_mutating: bool, is_shell: bool) -> bool {
        self == AccessMode::Plan && (is_mutating || is_shell)
    }

    /// True if the user must explicitly approve before running this action.
    pub fn needs_approval(self, is_mutating: bool, is_shell: bool) -> bool {
        match self {
            AccessMode::Plan => false, // blocked before approval
            AccessMode::AskFirst => is_mutating || is_shell,
            AccessMode::AutoEdit => is_shell,
            AccessMode::FullAccess => false,
        }
    }
}

impl std::fmt::Display for AccessMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}

/// Reasoning / thinking budget hint passed to reasoning-capable providers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ReasoningEffort {
    Low,
    #[default]
    Medium,
    High,
}

impl ReasoningEffort {
    pub const ALL: &'static [ReasoningEffort] = &[
        ReasoningEffort::Low,
        ReasoningEffort::Medium,
        ReasoningEffort::High,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ReasoningEffort::Low => "Low",
            ReasoningEffort::Medium => "Medium",
            ReasoningEffort::High => "High",
        }
    }

    pub fn as_api_value(self) -> &'static str {
        match self {
            ReasoningEffort::Low => "low",
            ReasoningEffort::Medium => "medium",
            ReasoningEffort::High => "high",
        }
    }

    pub fn from_db(s: &str) -> Self {
        match s {
            "low" => ReasoningEffort::Low,
            "high" => ReasoningEffort::High,
            _ => ReasoningEffort::Medium,
        }
    }
}

impl std::fmt::Display for ReasoningEffort {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}

/// Wire protocol family spoken by a provider endpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ProviderProtocol {
    /// OpenAI `/v1/chat/completions` compatible (OpenAI, DeepSeek, OpenRouter, Ollama, Groq, vLLM, etc.).
    #[default]
    OpenAiCompat,
    /// Anthropic `/v1/messages` API.
    Anthropic,
    /// Google Gemini `generateContent` / `streamGenerateContent` REST API.
    Gemini,
    /// Local CLI coding agent harness spawned as a subprocess (claude, codex, opencode, aider).
    CliHarness,
}

impl ProviderProtocol {
    pub const ALL: &'static [ProviderProtocol] = &[
        ProviderProtocol::OpenAiCompat,
        ProviderProtocol::Anthropic,
        ProviderProtocol::Gemini,
        ProviderProtocol::CliHarness,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ProviderProtocol::OpenAiCompat => "OpenAI-Compatible",
            ProviderProtocol::Anthropic => "Anthropic Messages",
            ProviderProtocol::Gemini => "Google Gemini",
            ProviderProtocol::CliHarness => "Local CLI Harness",
        }
    }
}

impl std::fmt::Display for ProviderProtocol {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}

/// A tracked project folder (may be a Git repository or plain directory).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub root_path: String,
    pub is_git_repo: bool,
    pub created_at: DateTime<Utc>,
}

impl Project {
    pub fn new(name: impl Into<String>, root_path: impl Into<String>, is_git_repo: bool) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            name: name.into(),
            root_path: root_path.into(),
            is_git_repo,
            created_at: Utc::now(),
        }
    }
}

/// A persistent conversation thread bound to a project and optionally a Git worktree.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Thread {
    pub id: String,
    pub project_id: Option<String>,
    pub title: String,
    pub provider_id: String,
    pub model_id: String,
    pub access_mode: AccessMode,
    pub reasoning_effort: ReasoningEffort,
    pub worktree_path: Option<String>,
    pub worktree_branch: Option<String>,
    pub pinned: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Thread {
    pub fn new(
        project_id: Option<String>,
        title: impl Into<String>,
        provider_id: impl Into<String>,
        model_id: impl Into<String>,
        access_mode: AccessMode,
        reasoning_effort: ReasoningEffort,
    ) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4().to_string(),
            project_id,
            title: title.into(),
            provider_id: provider_id.into(),
            model_id: model_id.into(),
            access_mode,
            reasoning_effort,
            worktree_path: None,
            worktree_branch: None,
            pinned: false,
            created_at: now,
            updated_at: now,
        }
    }
}

/// Role of a message inside a thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MessageRole {
    System,
    User,
    Assistant,
    Tool,
}

impl MessageRole {
    pub fn as_db(self) -> &'static str {
        match self {
            MessageRole::System => "system",
            MessageRole::User => "user",
            MessageRole::Assistant => "assistant",
            MessageRole::Tool => "tool",
        }
    }

    pub fn from_db(s: &str) -> Self {
        match s {
            "system" => MessageRole::System,
            "assistant" => MessageRole::Assistant,
            "tool" => MessageRole::Tool,
            _ => MessageRole::User,
        }
    }
}

/// Structured tool invocation requested by a model.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCallRecord {
    pub id: String,
    pub name: String,
    pub arguments_json: String,
    pub status: ToolStatus,
    pub output: String,
    pub diff_stats: Option<DiffStats>,
    pub duration_ms: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolStatus {
    PendingApproval,
    Running,
    Succeeded,
    Denied,
    Blocked,
    Failed,
}

impl ToolStatus {
    pub fn label(self) -> &'static str {
        match self {
            ToolStatus::PendingApproval => "Needs approval",
            ToolStatus::Running => "Running",
            ToolStatus::Succeeded => "Done",
            ToolStatus::Denied => "Denied",
            ToolStatus::Blocked => "Blocked",
            ToolStatus::Failed => "Failed",
        }
    }
}

/// Summary statistics for a file diff.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct DiffStats {
    pub additions: usize,
    pub deletions: usize,
}

/// Recorded file edit produced during a turn (supports Keep / Undo).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileChange {
    pub id: String,
    pub thread_id: String,
    pub file_path: String,
    pub old_content: Option<String>,
    pub new_content: String,
    pub unified_diff: String,
    pub stats: DiffStats,
    pub status: ChangeStatus,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeStatus {
    PendingReview,
    Kept,
    Reverted,
}

/// Persisted message inside a thread.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub id: String,
    pub thread_id: String,
    pub role: MessageRole,
    pub content: String,
    pub reasoning: Option<String>,
    pub tool_calls: Vec<ToolCallRecord>,
    pub tool_call_id: Option<String>,
    pub elapsed_ms: Option<u64>,
    pub created_at: DateTime<Utc>,
}

impl ChatMessage {
    pub fn user(thread_id: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            thread_id: thread_id.into(),
            role: MessageRole::User,
            content: content.into(),
            reasoning: None,
            tool_calls: Vec::new(),
            tool_call_id: None,
            elapsed_ms: None,
            created_at: Utc::now(),
        }
    }

    pub fn assistant(thread_id: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            thread_id: thread_id.into(),
            role: MessageRole::Assistant,
            content: content.into(),
            reasoning: None,
            tool_calls: Vec::new(),
            tool_call_id: None,
            elapsed_ms: None,
            created_at: Utc::now(),
        }
    }

    pub fn tool_result(
        thread_id: impl Into<String>,
        tool_call_id: impl Into<String>,
        content: impl Into<String>,
    ) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            thread_id: thread_id.into(),
            role: MessageRole::Tool,
            content: content.into(),
            reasoning: None,
            tool_calls: Vec::new(),
            tool_call_id: Some(tool_call_id.into()),
            elapsed_ms: None,
            created_at: Utc::now(),
        }
    }
}

/// Interactive decision returned when an approval bar is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApprovalDecision {
    AllowOnce,
    AllowAllInThread,
    Deny,
}

/// Pending user approval request emitted by the agent loop.
#[derive(Debug, Clone)]
pub struct PendingApproval {
    pub tool_call_id: String,
    pub tool_name: String,
    pub summary: String,
    pub arguments_pretty: String,
    pub preview_diff: Option<String>,
}

/// Model descriptor in the local model catalog.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelInfo {
    pub id: String,
    pub display_name: String,
    pub provider_id: String,
    pub supports_reasoning: bool,
    pub context_window: u32,
    pub favorite: bool,
    pub visible: bool,
}

/// Split-view arrangement for open tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SplitMode {
    #[default]
    Single,
    SplitRight,
    SplitBottom,
}

/// UI appearance mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
}
