pub mod config;
pub mod diff;
pub mod git;
pub mod secrets;
pub mod store;
pub mod tools;
pub mod types;

pub use config::{AppConfig, ProviderConfig};
pub use diff::{DiffLine, DiffLineKind, parse_unified_diff, unified_diff};
pub use secrets::{KeyStatus, api_key_status, delete_api_key, get_api_key, set_api_key};
pub use store::Store;
pub use tools::{
    ToolExecution, ToolSpec, execute_tool, inspect_tool, revert_file_change, tool_definitions,
};
pub use types::{
    AccessMode, ApprovalDecision, ChangeStatus, ChatMessage, DiffStats, FileChange, MessageRole,
    ModelInfo, PendingApproval, Project, ProviderProtocol, ReasoningEffort, SplitMode, ThemeMode,
    Thread, ToolCallRecord, ToolStatus,
};
