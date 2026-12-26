use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::Instant;

use riftcode_agent::AgentEvent;
use riftcode_core::{
    AccessMode, AppConfig, ApprovalDecision, ChatMessage, FileChange, PendingApproval, Project,
    ReasoningEffort, SplitMode, Store, ThemeMode, Thread, ToolCallRecord,
};
use tokio::sync::{mpsc, oneshot, watch};

use crate::anim::UiMotion;

/// Picker option representing a provider + model pair.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelChoice {
    pub provider_id: String,
    pub provider_name: String,
    pub model_id: String,
    pub display_name: String,
}

impl std::fmt::Display for ModelChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.display_name)
    }
}

/// Active top-level view in the main area.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MainScreen {
    #[default]
    Workspace,
    Settings,
}

/// Live streaming buffers for an in-flight turn.
#[derive(Debug, Default)]
pub struct LiveTurn {
    pub text: String,
    pub reasoning: String,
    pub active_tools: Vec<ToolCallRecord>,
    pub cancel_tx: Option<watch::Sender<bool>>,
    pub pending_approval: Option<(PendingApproval, Option<oneshot::Sender<ApprovalDecision>>)>,
}

/// Shared state for the native Elm-architecture RiftCode app.
pub struct AppState {
    pub config: AppConfig,
    pub store: Option<Store>,
    pub projects: Vec<Project>,
    pub threads: Vec<Thread>,
    pub messages: HashMap<String, Vec<ChatMessage>>,
    pub file_changes: HashMap<String, Vec<FileChange>>,
    pub live_turns: HashMap<String, LiveTurn>,
    pub expanded_tools: HashSet<String>,
    pub expanded_reasoning: HashSet<String>,

    // Navigation & Split View
    pub open_tabs: Vec<String>,
    pub active_thread_id: Option<String>,
    pub secondary_thread_id: Option<String>,
    pub nav_history: Vec<String>,
    pub nav_cursor: usize,
    pub split_mode: SplitMode,
    pub show_diff_pane: bool,
    pub search_open: bool,
    pub screen: MainScreen,

    // Smooth 60fps animation engine (0% CPU when idle!)
    pub motion: UiMotion,

    // Inputs & UI state
    pub search_query: String,
    pub composer_draft: String,
    pub secondary_draft: String,
    pub status_banner: Option<String>,
    pub error_banner: Option<String>,
    pub selected_change_id: Option<String>,
    pub git_diff_snapshot: Option<String>,
    pub git_branch_label: Option<String>,
    pub previous_access_mode: AccessMode,

    // Settings state
    pub selected_provider_id: String,
    pub api_key_input: String,
    pub endpoint_url_input: String,
    pub custom_model_id_input: String,
    pub custom_model_name_input: String,

    // Async event bus (bridged into iced Subscription)
    pub event_tx: mpsc::UnboundedSender<AgentEvent>,
    pub event_rx: Option<mpsc::UnboundedReceiver<AgentEvent>>,
}

#[derive(Debug, Clone)]
pub enum Message {
    // Motion & clipboard
    AnimTick(Instant),
    CopyText(String),

    // Navigation & layout
    ToggleSidebar,
    ToggleSearch,
    NavBack,
    NavForward,
    ToggleTheme,
    OpenSettings,
    CloseSettings,
    NewThread,
    NewWorktreeThread,
    OpenFolderDialog,
    FolderPicked(Option<PathBuf>),
    SelectThread(String),
    CloseTab(String),
    DeleteThread(String),
    SetSplitMode(SplitMode),
    ToggleDiffPane,
    SearchChanged(String),

    // Composer & turn controls
    ComposerChanged(String),
    SecondaryComposerChanged(String),
    SendPrompt,
    SendSecondaryPrompt,
    QuickPrompt(String),
    StopTurn(String),
    SelectModel(ModelChoice),
    SelectAccessMode(AccessMode),
    TogglePlanMode,
    SelectReasoningEffort(ReasoningEffort),

    // Tool approvals & disclosures
    RespondApproval {
        thread_id: String,
        decision: ApprovalDecision,
    },
    ToggleToolOutput(String),
    ToggleReasoning(String),

    // Diff inspector actions
    SelectFileChange(String),
    KeepChange(String),
    RevertChange(String),
    RevertAllChanges,
    RefreshGitDiff,

    // Settings actions
    SelectSettingsProvider(String),
    ApiKeyInputChanged(String),
    SaveApiKey,
    ClearApiKey,
    EndpointUrlChanged(String),
    SaveEndpointUrl,
    ToggleProviderEnabled(String),
    CustomModelIdChanged(String),
    CustomModelNameChanged(String),
    AddCustomModel,
    ToggleModelVisibility {
        provider_id: String,
        model_id: String,
    },
    ToggleModelFavorite {
        provider_id: String,
        model_id: String,
    },
    ToggleAutoCheckpoints(bool),
    SetDefaultAccessMode(AccessMode),
    SetDefaultReasoning(ReasoningEffort),

    // Agent event stream
    AgentStreamEvent(std::sync::Arc<std::sync::Mutex<Option<AgentEvent>>>),
    DismissBanner,
}

impl AppState {
    pub fn new() -> (Self, iced::Task<Message>) {
        let config = AppConfig::load();
        let store = Store::open(&AppConfig::db_path()).ok();
        let mut projects = Vec::new();
        let mut threads = Vec::new();
        let mut messages = HashMap::new();
        let mut file_changes = HashMap::new();

        if let Some(ref s) = store {
            projects = s.list_projects().unwrap_or_default();
            threads = s.list_threads().unwrap_or_default();
            for t in &threads {
                messages.insert(t.id.clone(), s.load_messages(&t.id).unwrap_or_default());
                file_changes.insert(t.id.clone(), s.list_file_changes(&t.id).unwrap_or_default());
            }
        }

        if threads.is_empty() {
            let initial = Thread::new(
                projects.first().map(|p| p.id.clone()),
                "New chat",
                config.default_provider_id.clone(),
                config.default_model_id.clone(),
                config.default_access_mode,
                config.default_reasoning_effort,
            );
            if let Some(ref s) = store {
                let _ = s.upsert_thread(&initial);
            }
            messages.insert(initial.id.clone(), Vec::new());
            file_changes.insert(initial.id.clone(), Vec::new());
            threads.push(initial);
        }

        let active_id = threads.first().map(|t| t.id.clone());
        let open_tabs = active_id.iter().cloned().collect();
        let nav_history = active_id.iter().cloned().collect();
        let selected_provider_id = config
            .providers
            .first()
            .map(|p| p.id.clone())
            .unwrap_or_default();
        let endpoint_url_input = config
            .provider(&selected_provider_id)
            .map(|p| p.base_url.clone())
            .unwrap_or_default();

        let sidebar_open = config.sidebar_visible;
        let previous_access_mode = if config.default_access_mode == AccessMode::Plan {
            AccessMode::AskFirst
        } else {
            config.default_access_mode
        };
        let (event_tx, event_rx) = mpsc::unbounded_channel();

        let mut state = Self {
            config,
            store,
            projects,
            threads,
            messages,
            file_changes,
            live_turns: HashMap::new(),
            expanded_tools: HashSet::new(),
            expanded_reasoning: HashSet::new(),
            open_tabs,
            active_thread_id: active_id,
            secondary_thread_id: None,
            nav_history,
            nav_cursor: 0,
            split_mode: SplitMode::Single,
            show_diff_pane: false,
            search_open: false,
            screen: MainScreen::Workspace,
            motion: UiMotion::new(sidebar_open),
            search_query: String::new(),
            composer_draft: String::new(),
            secondary_draft: String::new(),
            status_banner: None,
            error_banner: None,
            selected_change_id: None,
            git_diff_snapshot: None,
            git_branch_label: None,
            previous_access_mode,
            selected_provider_id,
            api_key_input: String::new(),
            endpoint_url_input,
            custom_model_id_input: String::new(),
            custom_model_name_input: String::new(),
            event_tx,
            event_rx: Some(event_rx),
        };
        state.refresh_branch_label();
        (state, iced::Task::none())
    }

    pub fn is_animating(&self) -> bool {
        self.motion.is_running(!self.live_turns.is_empty())
    }

    pub fn active_thread(&self) -> Option<&Thread> {
        let id = self.active_thread_id.as_deref()?;
        self.threads.iter().find(|t| t.id == id)
    }

    pub fn thread_by_id(&self, id: &str) -> Option<&Thread> {
        self.threads.iter().find(|t| t.id == id)
    }

    pub fn thread_mut(&mut self, id: &str) -> Option<&mut Thread> {
        self.threads.iter_mut().find(|t| t.id == id)
    }

    pub fn push_nav(&mut self, thread_id: &str) {
        if self.nav_history.get(self.nav_cursor).map(String::as_str) == Some(thread_id) {
            return;
        }
        if self.nav_cursor + 1 < self.nav_history.len() {
            self.nav_history.truncate(self.nav_cursor + 1);
        }
        self.nav_history.push(thread_id.to_string());
        if self.nav_history.len() > 32 {
            self.nav_history.remove(0);
        }
        self.nav_cursor = self.nav_history.len().saturating_sub(1);
    }

    pub fn workspace_root_for_thread(&self, thread: &Thread) -> PathBuf {
        if let Some(wt) = &thread.worktree_path {
            let p = PathBuf::from(wt);
            if p.exists() {
                return p;
            }
        }
        if let Some(pid) = &thread.project_id
            && let Some(proj) = self.projects.iter().find(|p| &p.id == pid)
        {
            return PathBuf::from(&proj.root_path);
        }
        std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
    }

    pub fn workspace_name_for_thread(&self, thread: &Thread) -> String {
        if let Some(pid) = &thread.project_id
            && let Some(proj) = self.projects.iter().find(|p| &p.id == pid)
        {
            return proj.name.clone();
        }
        self.workspace_root_for_thread(thread)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("workspace")
            .to_string()
    }

    pub fn refresh_branch_label(&mut self) {
        self.git_branch_label = self.active_thread().and_then(|t| {
            if let Some(b) = &t.worktree_branch {
                return Some(b.clone());
            }
            let root = self.workspace_root_for_thread(t);
            riftcode_core::git::current_branch(&root)
        });
    }

    pub fn model_choices(&self) -> Vec<ModelChoice> {
        self.config
            .all_visible_models()
            .into_iter()
            .map(|(provider_id, provider_name, m)| ModelChoice {
                provider_id,
                provider_name,
                model_id: m.id,
                display_name: m.display_name,
            })
            .collect()
    }

    pub fn current_model_choice(&self, thread: &Thread) -> Option<ModelChoice> {
        self.model_choices()
            .into_iter()
            .find(|c| c.provider_id == thread.provider_id && c.model_id == thread.model_id)
    }

    pub fn theme_mode(&self) -> ThemeMode {
        self.config.theme
    }
}
