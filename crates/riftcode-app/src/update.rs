use chrono::Utc;
use iced::Task;
use riftcode_agent::{AgentEvent, TurnConfig, run_turn};
use riftcode_core::{
    AccessMode, ChangeStatus, ChatMessage, Project, SplitMode, ThemeMode, Thread, delete_api_key,
    get_api_key, git, revert_file_change, set_api_key,
};
use tokio::sync::watch;

use crate::state::{AppState, LiveTurn, MainScreen, Message};

pub fn update(state: &mut AppState, message: Message) -> Task<Message> {
    match message {
        Message::AnimTick(now) => {
            let streaming = !state.live_turns.is_empty();
            state.motion.tick(now, streaming);
            Task::none()
        }
        Message::CopyText(txt) => {
            state.status_banner = Some("Copied to clipboard.".to_string());
            let copy_task = iced::clipboard::write(txt);
            let clear_task = Task::perform(
                async {
                    tokio::time::sleep(std::time::Duration::from_millis(2200)).await;
                },
                |()| Message::DismissBanner,
            );
            Task::batch([copy_task, clear_task])
        }
        Message::ToggleSidebar => {
            state.config.sidebar_visible = !state.config.sidebar_visible;
            state
                .motion
                .sidebar
                .set_target(if state.config.sidebar_visible {
                    1.0
                } else {
                    0.0
                });
            let _ = state.config.save();
            Task::none()
        }
        Message::ToggleSearch => {
            state.search_open = !state.search_open;
            state
                .motion
                .search_bar
                .set_target(if state.search_open { 1.0 } else { 0.0 });
            if !state.search_open {
                state.search_query.clear();
            }
            Task::none()
        }
        Message::NavBack => {
            if state.nav_cursor > 0 {
                state.nav_cursor -= 1;
                if let Some(id) = state.nav_history.get(state.nav_cursor).cloned() {
                    if !state.open_tabs.contains(&id) {
                        state.open_tabs.push(id.clone());
                    }
                    state.active_thread_id = Some(id);
                    state.screen = MainScreen::Workspace;
                    state.refresh_branch_label();
                }
            }
            Task::none()
        }
        Message::NavForward => {
            if state.nav_cursor + 1 < state.nav_history.len() {
                state.nav_cursor += 1;
                if let Some(id) = state.nav_history.get(state.nav_cursor).cloned() {
                    if !state.open_tabs.contains(&id) {
                        state.open_tabs.push(id.clone());
                    }
                    state.active_thread_id = Some(id);
                    state.screen = MainScreen::Workspace;
                    state.refresh_branch_label();
                }
            }
            Task::none()
        }
        Message::ToggleTheme => {
            state.config.theme = match state.config.theme {
                ThemeMode::Dark => ThemeMode::Light,
                ThemeMode::Light => ThemeMode::Dark,
            };
            let _ = state.config.save();
            Task::none()
        }
        Message::OpenSettings => {
            state.screen = MainScreen::Settings;
            Task::none()
        }
        Message::CloseSettings => {
            state.screen = MainScreen::Workspace;
            Task::none()
        }
        Message::DismissBanner => {
            state.status_banner = None;
            state.error_banner = None;
            Task::none()
        }
        Message::NewThread => {
            let project_id = state
                .active_thread()
                .and_then(|t| t.project_id.clone())
                .or_else(|| state.projects.first().map(|p| p.id.clone()));
            let thread = Thread::new(
                project_id,
                "New chat",
                state.config.default_provider_id.clone(),
                state.config.default_model_id.clone(),
                state.config.default_access_mode,
                state.config.default_reasoning_effort,
            );
            if let Some(ref s) = state.store {
                let _ = s.upsert_thread(&thread);
            }
            let id = thread.id.clone();
            state.messages.insert(id.clone(), Vec::new());
            state.file_changes.insert(id.clone(), Vec::new());
            state.threads.insert(0, thread);
            if !state.open_tabs.contains(&id) {
                state.open_tabs.push(id.clone());
            }
            state.push_nav(&id);
            state.active_thread_id = Some(id);
            state.screen = MainScreen::Workspace;
            state.refresh_branch_label();
            Task::none()
        }
        Message::NewWorktreeThread => {
            let Some(proj) = state
                .active_thread()
                .and_then(|t| t.project_id.as_deref())
                .and_then(|pid| state.projects.iter().find(|p| p.id == pid))
                .or_else(|| state.projects.first())
                .cloned()
            else {
                state.error_banner = Some(
                    "Open a Git project folder first to create an isolated worktree.".to_string(),
                );
                return Task::none();
            };

            let path = std::path::PathBuf::from(&proj.root_path);
            if !git::is_git_repo(&path) {
                state.error_banner =
                    Some("The active project folder is not a Git repository.".to_string());
                return Task::none();
            }

            match git::create_worktree(&path, "task") {
                Ok((wt_path, branch)) => {
                    let mut thread = Thread::new(
                        Some(proj.id),
                        format!("Worktree · {branch}"),
                        state.config.default_provider_id.clone(),
                        state.config.default_model_id.clone(),
                        state.config.default_access_mode,
                        state.config.default_reasoning_effort,
                    );
                    thread.worktree_path = Some(wt_path.to_string_lossy().to_string());
                    thread.worktree_branch = Some(branch.clone());
                    if let Some(ref s) = state.store {
                        let _ = s.upsert_thread(&thread);
                    }
                    let id = thread.id.clone();
                    state.messages.insert(id.clone(), Vec::new());
                    state.file_changes.insert(id.clone(), Vec::new());
                    state.threads.insert(0, thread);
                    state.open_tabs.push(id.clone());
                    state.push_nav(&id);
                    state.active_thread_id = Some(id);
                    state.screen = MainScreen::Workspace;
                    state.status_banner =
                        Some(format!("Created isolated Git worktree on branch {branch}"));
                    state.refresh_branch_label();
                }
                Err(e) => {
                    state.error_banner = Some(format!("Failed to create worktree: {e}"));
                }
            }
            Task::none()
        }
        Message::OpenFolderDialog => Task::perform(
            async {
                rfd::AsyncFileDialog::new()
                    .set_title("Open Project Folder")
                    .pick_folder()
                    .await
                    .map(|h| h.path().to_path_buf())
            },
            Message::FolderPicked,
        ),
        Message::FolderPicked(Some(folder)) => {
            let name = folder
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("project")
                .to_string();
            let is_git = git::is_git_repo(&folder);
            let root_str = folder.to_string_lossy().to_string();
            let proj =
                if let Some(existing) = state.projects.iter().find(|p| p.root_path == root_str) {
                    existing.clone()
                } else {
                    let p = Project::new(name.clone(), root_str.clone(), is_git);
                    if let Some(ref s) = state.store {
                        let _ = s.upsert_project(&p);
                    }
                    state.projects.insert(0, p.clone());
                    p
                };

            if let Some(t) = state
                .active_thread_id
                .clone()
                .and_then(|id| state.thread_mut(&id))
            {
                t.project_id = Some(proj.id.clone());
                t.updated_at = Utc::now();
                let copy = t.clone();
                if let Some(ref s) = state.store {
                    let _ = s.upsert_thread(&copy);
                }
            }
            state.status_banner = Some(format!(
                "Workspace set to {name}{}",
                if is_git { " (Git repo)" } else { "" }
            ));
            state.error_banner = None;
            state.refresh_branch_label();
            Task::none()
        }
        Message::FolderPicked(None) => Task::none(),
        Message::SelectThread(id) => {
            if !state.open_tabs.contains(&id) {
                state.open_tabs.push(id.clone());
            }
            state.push_nav(&id);
            state.active_thread_id = Some(id);
            state.screen = MainScreen::Workspace;
            state.refresh_branch_label();
            Task::none()
        }
        Message::CloseTab(id) => {
            state.open_tabs.retain(|t| t != &id);
            if state.active_thread_id.as_deref() == Some(id.as_str()) {
                state.active_thread_id = state.open_tabs.last().cloned();
            }
            if state.secondary_thread_id.as_deref() == Some(id.as_str()) {
                state.secondary_thread_id = None;
                state.split_mode = SplitMode::Single;
            }
            state.refresh_branch_label();
            Task::none()
        }
        Message::DeleteThread(id) => {
            if let Some(live) = state.live_turns.remove(&id)
                && let Some(tx) = live.cancel_tx
            {
                let _ = tx.send(true);
            }
            if let Some(ref s) = state.store {
                let _ = s.delete_thread(&id);
            }
            state.threads.retain(|t| t.id != id);
            state.open_tabs.retain(|t| t != &id);
            state.nav_history.retain(|t| t != &id);
            if state.nav_cursor >= state.nav_history.len() {
                state.nav_cursor = state.nav_history.len().saturating_sub(1);
            }
            state.messages.remove(&id);
            state.file_changes.remove(&id);
            if state.active_thread_id.as_deref() == Some(id.as_str()) {
                state.active_thread_id = state.threads.first().map(|t| t.id.clone());
                if let Some(ref next) = state.active_thread_id
                    && !state.open_tabs.contains(next)
                {
                    state.open_tabs.push(next.clone());
                }
            }
            if state.secondary_thread_id.as_deref() == Some(id.as_str()) {
                state.secondary_thread_id = None;
                state.split_mode = SplitMode::Single;
            }
            state.refresh_branch_label();
            Task::none()
        }
        Message::SetSplitMode(mode) => {
            state.split_mode = mode;
            if mode == SplitMode::SplitRight && state.secondary_thread_id.is_none() {
                state.secondary_thread_id = state
                    .threads
                    .iter()
                    .find(|t| Some(t.id.as_str()) != state.active_thread_id.as_deref())
                    .map(|t| t.id.clone())
                    .or_else(|| state.active_thread_id.clone());
            }
            Task::none()
        }
        Message::ToggleDiffPane => {
            state.show_diff_pane = !state.show_diff_pane;
            state
                .motion
                .diff_drawer
                .set_target(if state.show_diff_pane { 1.0 } else { 0.0 });
            if state.show_diff_pane {
                refresh_git_diff(state);
            }
            Task::none()
        }
        Message::SearchChanged(q) => {
            state.search_query = q;
            Task::none()
        }
        Message::ComposerChanged(val) => {
            state.composer_draft = val;
            Task::none()
        }
        Message::SecondaryComposerChanged(val) => {
            state.secondary_draft = val;
            Task::none()
        }
        Message::QuickPrompt(prompt) => {
            state.composer_draft = prompt;
            dispatch_turn(state, state.active_thread_id.clone(), false)
        }
        Message::SendPrompt => dispatch_turn(state, state.active_thread_id.clone(), false),
        Message::SendSecondaryPrompt => {
            dispatch_turn(state, state.secondary_thread_id.clone(), true)
        }
        Message::StopTurn(thread_id) => {
            if let Some(live) = state.live_turns.get(&thread_id)
                && let Some(ref tx) = live.cancel_tx
            {
                let _ = tx.send(true);
            }
            state.status_banner = Some("Stopping active turn…".to_string());
            Task::none()
        }
        Message::SelectModel(choice) => {
            if let Some(id) = state.active_thread_id.clone()
                && let Some(t) = state.thread_mut(&id)
            {
                t.provider_id = choice.provider_id.clone();
                t.model_id = choice.model_id.clone();
                t.updated_at = Utc::now();
                let copy = t.clone();
                if let Some(ref s) = state.store {
                    let _ = s.upsert_thread(&copy);
                }
            }
            state.config.default_provider_id = choice.provider_id;
            state.config.default_model_id = choice.model_id;
            let _ = state.config.save();
            Task::none()
        }
        Message::SelectAccessMode(mode) => {
            if mode != AccessMode::Plan {
                state.previous_access_mode = mode;
            }
            if let Some(id) = state.active_thread_id.clone()
                && let Some(t) = state.thread_mut(&id)
            {
                t.access_mode = mode;
                t.updated_at = Utc::now();
                let copy = t.clone();
                if let Some(ref s) = state.store {
                    let _ = s.upsert_thread(&copy);
                }
            }
            Task::none()
        }
        Message::TogglePlanMode => {
            let prev = state.previous_access_mode;
            let mut new_prev = prev;
            if let Some(id) = state.active_thread_id.clone()
                && let Some(t) = state.thread_mut(&id)
            {
                if t.access_mode == AccessMode::Plan {
                    t.access_mode = prev;
                } else {
                    new_prev = t.access_mode;
                    t.access_mode = AccessMode::Plan;
                }
                t.updated_at = Utc::now();
                let copy = t.clone();
                if let Some(ref s) = state.store {
                    let _ = s.upsert_thread(&copy);
                }
            }
            state.previous_access_mode = new_prev;
            Task::none()
        }
        Message::SelectReasoningEffort(effort) => {
            if let Some(id) = state.active_thread_id.clone()
                && let Some(t) = state.thread_mut(&id)
            {
                t.reasoning_effort = effort;
                t.updated_at = Utc::now();
                let copy = t.clone();
                if let Some(ref s) = state.store {
                    let _ = s.upsert_thread(&copy);
                }
            }
            Task::none()
        }
        Message::RespondApproval {
            thread_id,
            decision,
        } => {
            if let Some(live) = state.live_turns.get_mut(&thread_id)
                && let Some((_, ref mut sender_opt)) = live.pending_approval
                && let Some(tx) = sender_opt.take()
            {
                let _ = tx.send(decision);
                live.pending_approval = None;
            }
            Task::none()
        }
        Message::ToggleToolOutput(id) => {
            if !state.expanded_tools.remove(&id) {
                state.expanded_tools.insert(id);
            }
            Task::none()
        }
        Message::ToggleReasoning(id) => {
            if !state.expanded_reasoning.remove(&id) {
                state.expanded_reasoning.insert(id);
            }
            Task::none()
        }
        Message::SelectFileChange(id) => {
            state.selected_change_id = Some(id);
            state.show_diff_pane = true;
            state.motion.diff_drawer.set_target(1.0);
            Task::none()
        }
        Message::KeepChange(change_id) => {
            if let Some(tid) = state.active_thread_id.clone()
                && let Some(list) = state.file_changes.get_mut(&tid)
                && let Some(ch) = list.iter_mut().find(|c| c.id == change_id)
            {
                ch.status = ChangeStatus::Kept;
                if let Some(ref s) = state.store {
                    let _ = s.update_file_change_status(&change_id, ChangeStatus::Kept);
                }
                state.status_banner = Some(format!("Kept changes to {}", ch.file_path));
            }
            Task::none()
        }
        Message::RevertChange(change_id) => {
            let Some(thread) = state.active_thread().cloned() else {
                return Task::none();
            };
            let root = state.workspace_root_for_thread(&thread);
            if let Some(list) = state.file_changes.get_mut(&thread.id)
                && let Some(ch) = list.iter_mut().find(|c| c.id == change_id)
            {
                match revert_file_change(&root, ch) {
                    Ok(()) => {
                        ch.status = ChangeStatus::Reverted;
                        if let Some(ref s) = state.store {
                            let _ = s.update_file_change_status(&change_id, ChangeStatus::Reverted);
                        }
                        state.status_banner = Some(format!("Reverted {}", ch.file_path));
                        refresh_git_diff(state);
                    }
                    Err(e) => {
                        state.error_banner = Some(format!("Revert failed: {e}"));
                    }
                }
            }
            Task::none()
        }
        Message::RevertAllChanges => {
            let Some(thread) = state.active_thread().cloned() else {
                return Task::none();
            };
            let root = state.workspace_root_for_thread(&thread);
            let mut reverted = 0usize;
            if let Some(list) = state.file_changes.get_mut(&thread.id) {
                for ch in list.iter_mut() {
                    if ch.status == ChangeStatus::Reverted {
                        continue;
                    }
                    if revert_file_change(&root, ch).is_ok() {
                        ch.status = ChangeStatus::Reverted;
                        if let Some(ref s) = state.store {
                            let _ = s.update_file_change_status(&ch.id, ChangeStatus::Reverted);
                        }
                        reverted += 1;
                    }
                }
            }
            if reverted > 0 {
                state.status_banner = Some(format!("Undid {reverted} file change(s)."));
                refresh_git_diff(state);
            }
            Task::none()
        }
        Message::RefreshGitDiff => {
            refresh_git_diff(state);
            Task::none()
        }
        Message::SelectSettingsProvider(pid) => {
            state.endpoint_url_input = state
                .config
                .provider(&pid)
                .map(|p| p.base_url.clone())
                .unwrap_or_default();
            state.selected_provider_id = pid;
            state.api_key_input.clear();
            Task::none()
        }
        Message::ApiKeyInputChanged(v) => {
            state.api_key_input = v;
            Task::none()
        }
        Message::SaveApiKey => {
            let pid = state.selected_provider_id.clone();
            match set_api_key(&pid, &state.api_key_input) {
                Ok(()) => {
                    state.api_key_input.clear();
                    state.error_banner = None;
                    state.status_banner = Some(format!("Saved API key for {pid} in OS keyring."));
                }
                Err(e) => {
                    state.error_banner = Some(format!("Could not save key to OS keyring: {e}"));
                }
            }
            Task::none()
        }
        Message::ClearApiKey => {
            let pid = state.selected_provider_id.clone();
            match delete_api_key(&pid) {
                Ok(()) => {
                    state.status_banner = Some(format!("Cleared keyring API key for {pid}."));
                }
                Err(e) => {
                    state.error_banner = Some(e);
                }
            }
            Task::none()
        }
        Message::EndpointUrlChanged(v) => {
            state.endpoint_url_input = v;
            Task::none()
        }
        Message::SaveEndpointUrl => {
            let pid = state.selected_provider_id.clone();
            let url = state.endpoint_url_input.trim().to_string();
            let updated_name = state.config.provider_mut(&pid).map(|p| {
                p.base_url = url;
                p.name.clone()
            });
            if let Some(name) = updated_name {
                let _ = state.config.save();
                state.status_banner = Some(format!("Updated endpoint URL for {name}"));
            }
            Task::none()
        }
        Message::ToggleProviderEnabled(pid) => {
            if let Some(p) = state.config.provider_mut(&pid) {
                p.enabled = !p.enabled;
                let _ = state.config.save();
            }
            Task::none()
        }
        Message::CustomModelIdChanged(v) => {
            state.custom_model_id_input = v;
            Task::none()
        }
        Message::CustomModelNameChanged(v) => {
            state.custom_model_name_input = v;
            Task::none()
        }
        Message::AddCustomModel => {
            let id = state.custom_model_id_input.trim().to_string();
            let name = if state.custom_model_name_input.trim().is_empty() {
                id.clone()
            } else {
                state.custom_model_name_input.trim().to_string()
            };
            if !id.is_empty() {
                let pid = state.selected_provider_id.clone();
                if state.config.add_custom_model(&pid, &id, &name) {
                    let _ = state.config.save();
                    state.custom_model_id_input.clear();
                    state.custom_model_name_input.clear();
                    state.status_banner = Some(format!("Added custom model `{id}`."));
                } else {
                    state.error_banner =
                        Some(format!("Model `{id}` already exists on this provider."));
                }
            }
            Task::none()
        }
        Message::ToggleModelVisibility {
            provider_id,
            model_id,
        } => {
            if let Some(p) = state.config.provider_mut(&provider_id)
                && let Some(m) = p.models.iter_mut().find(|m| m.id == model_id)
            {
                m.visible = !m.visible;
                let _ = state.config.save();
            }
            Task::none()
        }
        Message::ToggleModelFavorite {
            provider_id,
            model_id,
        } => {
            if let Some(p) = state.config.provider_mut(&provider_id)
                && let Some(m) = p.models.iter_mut().find(|m| m.id == model_id)
            {
                m.favorite = !m.favorite;
                let _ = state.config.save();
            }
            Task::none()
        }
        Message::ToggleAutoCheckpoints(val) => {
            state.config.auto_git_checkpoints = val;
            let _ = state.config.save();
            Task::none()
        }
        Message::SetDefaultAccessMode(mode) => {
            state.config.default_access_mode = mode;
            let _ = state.config.save();
            Task::none()
        }
        Message::SetDefaultReasoning(effort) => {
            state.config.default_reasoning_effort = effort;
            let _ = state.config.save();
            Task::none()
        }
        Message::AgentStreamEvent(slot) => {
            if let Ok(mut guard) = slot.lock()
                && let Some(ev) = guard.take()
            {
                apply_agent_event(state, ev);
            }
            Task::none()
        }
    }
}

fn dispatch_turn(
    state: &mut AppState,
    target_thread_id: Option<String>,
    is_secondary: bool,
) -> Task<Message> {
    let prompt = if is_secondary {
        state.secondary_draft.trim().to_string()
    } else {
        state.composer_draft.trim().to_string()
    };
    if prompt.is_empty() {
        return Task::none();
    }

    let Some(thread_id) = target_thread_id else {
        return Task::none();
    };
    if state.live_turns.contains_key(&thread_id) {
        state.status_banner = Some("A turn is already running in this thread.".to_string());
        return Task::none();
    }

    let Some(thread) = state.thread_by_id(&thread_id).cloned() else {
        return Task::none();
    };
    let Some(provider) = state.config.provider(&thread.provider_id).cloned() else {
        state.error_banner = Some(format!(
            "Provider `{}` not found. Pick another model.",
            thread.provider_id
        ));
        return Task::none();
    };

    if is_secondary {
        state.secondary_draft.clear();
    } else {
        state.composer_draft.clear();
    }
    state.error_banner = None;

    let user_msg = ChatMessage::user(&thread_id, &prompt);
    if let Some(ref s) = state.store {
        let _ = s.append_message(&user_msg);
    }
    let history = {
        let list = state.messages.entry(thread_id.clone()).or_default();
        list.push(user_msg);
        list.clone()
    };

    if let Some(t) = state.thread_mut(&thread_id)
        && t.title == "New chat"
    {
        let title: String = prompt
            .lines()
            .next()
            .unwrap_or("New chat")
            .chars()
            .take(42)
            .collect();
        t.title = title;
        t.updated_at = Utc::now();
        let copy = t.clone();
        if let Some(ref s) = state.store {
            let _ = s.upsert_thread(&copy);
        }
    }

    let workspace_root = state.workspace_root_for_thread(&thread);
    let api_key = get_api_key(&provider);
    let (cancel_tx, cancel_rx) = watch::channel(false);

    state.live_turns.insert(
        thread_id.clone(),
        LiveTurn {
            text: String::new(),
            reasoning: String::new(),
            active_tools: Vec::new(),
            cancel_tx: Some(cancel_tx),
            pending_approval: None,
        },
    );

    let cfg = TurnConfig {
        thread_id,
        workspace_root,
        provider,
        api_key,
        model_id: thread.model_id,
        access_mode: thread.access_mode,
        reasoning_effort: thread.reasoning_effort,
        max_steps: state.config.max_agent_steps,
        command_timeout_secs: state.config.command_timeout_secs,
        auto_git_checkpoints: state.config.auto_git_checkpoints,
        history,
    };

    let event_tx = state.event_tx.clone();
    tokio::spawn(async move {
        run_turn(cfg, event_tx, cancel_rx).await;
    });

    Task::none()
}

fn apply_agent_event(state: &mut AppState, ev: AgentEvent) {
    match ev {
        AgentEvent::TextDelta { thread_id, delta } => {
            if let Some(live) = state.live_turns.get_mut(&thread_id) {
                live.text.push_str(&delta);
            }
        }
        AgentEvent::ReasoningDelta { thread_id, delta } => {
            if let Some(live) = state.live_turns.get_mut(&thread_id) {
                live.reasoning.push_str(&delta);
            }
        }
        AgentEvent::ToolUpdated { thread_id, record } => {
            if let Some(live) = state.live_turns.get_mut(&thread_id) {
                if let Some(existing) = live.active_tools.iter_mut().find(|r| r.id == record.id) {
                    *existing = record;
                } else {
                    live.active_tools.push(record);
                }
            }
        }
        AgentEvent::ApprovalNeeded {
            thread_id,
            request,
            responder,
        } => {
            if let Some(live) = state.live_turns.get_mut(&thread_id) {
                live.pending_approval = Some((request, Some(responder)));
            }
        }
        AgentEvent::FileChanged { thread_id, change } => {
            if let Some(ref s) = state.store {
                let _ = s.record_file_change(&change);
            }
            state.selected_change_id = Some(change.id.clone());
            state
                .file_changes
                .entry(thread_id)
                .or_default()
                .insert(0, change);
            state.show_diff_pane = true;
            state.motion.diff_drawer.set_target(1.0);
        }
        AgentEvent::AssistantCommitted { thread_id, message } => {
            if let Some(ref s) = state.store {
                let _ = s.append_message(&message);
            }
            state
                .messages
                .entry(thread_id.clone())
                .or_default()
                .push(message);
            if let Some(live) = state.live_turns.get_mut(&thread_id) {
                live.text.clear();
                live.reasoning.clear();
            }
        }
        AgentEvent::ToolResultCommitted { thread_id, message } => {
            if let Some(ref s) = state.store {
                let _ = s.append_message(&message);
            }
            state.messages.entry(thread_id).or_default().push(message);
        }
        AgentEvent::CheckpointCreated { commit_hash, .. } => {
            let short = &commit_hash[..commit_hash.len().min(7)];
            state.status_banner = Some(format!("Saved Git checkpoint {short}"));
        }
        AgentEvent::TurnFinished {
            thread_id,
            elapsed_ms,
        } => {
            state.live_turns.remove(&thread_id);
            state.status_banner = Some(format!("Worked for {:.1}s", elapsed_ms as f64 / 1000.0));
        }
        AgentEvent::TurnError { thread_id, error } => {
            state.live_turns.remove(&thread_id);
            state.error_banner = Some(error);
        }
    }
}

fn refresh_git_diff(state: &mut AppState) {
    state.git_diff_snapshot = state.active_thread().and_then(|t| {
        let root = state.workspace_root_for_thread(t);
        if git::is_git_repo(&root) {
            git::working_diff(&root)
                .ok()
                .filter(|d| !d.trim().is_empty())
        } else {
            None
        }
    });
}
