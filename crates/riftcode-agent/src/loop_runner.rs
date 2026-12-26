use std::path::{Path, PathBuf};
use std::time::Instant;

use riftcode_core::{
    AccessMode, ApprovalDecision, ChatMessage, FileChange, PendingApproval, ProviderConfig,
    ProviderProtocol, ReasoningEffort, ToolCallRecord, ToolStatus, execute_tool, git, inspect_tool,
};
use serde_json::Value;
use tokio::sync::{mpsc, oneshot, watch};

use crate::client::{CompletionRequest, StreamChunk, build_http_client, stream_completion};
use crate::harness::run_cli_harness;

/// Events emitted by a running agent turn to the native GUI or headless CLI.
#[derive(Debug)]
pub enum AgentEvent {
    TextDelta {
        thread_id: String,
        delta: String,
    },
    ReasoningDelta {
        thread_id: String,
        delta: String,
    },
    ToolUpdated {
        thread_id: String,
        record: ToolCallRecord,
    },
    ApprovalNeeded {
        thread_id: String,
        request: PendingApproval,
        responder: oneshot::Sender<ApprovalDecision>,
    },
    FileChanged {
        thread_id: String,
        change: FileChange,
    },
    AssistantCommitted {
        thread_id: String,
        message: ChatMessage,
    },
    ToolResultCommitted {
        thread_id: String,
        message: ChatMessage,
    },
    CheckpointCreated {
        thread_id: String,
        commit_hash: String,
    },
    TurnFinished {
        thread_id: String,
        elapsed_ms: u64,
    },
    TurnError {
        thread_id: String,
        error: String,
    },
}

/// Parameters required to execute one user-agent turn.
pub struct TurnConfig {
    pub thread_id: String,
    pub workspace_root: PathBuf,
    pub provider: ProviderConfig,
    pub api_key: Option<String>,
    pub model_id: String,
    pub access_mode: AccessMode,
    pub reasoning_effort: ReasoningEffort,
    pub max_steps: usize,
    pub command_timeout_secs: u64,
    pub auto_git_checkpoints: bool,
    pub history: Vec<ChatMessage>,
}

pub fn default_system_prompt(workspace_root: &Path, access_mode: AccessMode) -> String {
    let mode_hint = match access_mode {
        AccessMode::Plan => {
            "You are in PLAN ONLY mode. Inspect files and propose a clear plan; do NOT attempt edits or shell commands."
        }
        AccessMode::AskFirst => {
            "You are in ASK FIRST mode. The user reviews and approves file edits and shell commands before they execute."
        }
        AccessMode::AutoEdit => {
            "You are in AUTO EDIT mode. File edits apply automatically; shell commands ask for user approval."
        }
        AccessMode::FullAccess => {
            "You are in FULL ACCESS mode. You may inspect, edit, and run verification commands cleanly."
        }
    };
    format!(
        "You are RiftCode, a crisp, high-precision native Rust coding agent operating inside `{}`.\n\
         {mode_hint}\n\
         Workflow: inspect before editing, make minimal surgical edits, verify changes with tests/builds when appropriate, \
         and report exact file paths and outcomes concisely.",
        workspace_root.display()
    )
}

/// Run a complete streaming turn with multi-step tool execution and user approval gates.
pub async fn run_turn(
    cfg: TurnConfig,
    events: mpsc::UnboundedSender<AgentEvent>,
    mut cancel_rx: watch::Receiver<bool>,
) {
    let started = Instant::now();
    let thread_id = cfg.thread_id.clone();

    if cfg.provider.protocol == ProviderProtocol::CliHarness {
        let prompt = cfg
            .history
            .last()
            .map(|m| m.content.clone())
            .unwrap_or_default();
        let (chunk_tx, mut chunk_rx) = mpsc::unbounded_channel();
        let tid = thread_id.clone();
        let ev_tx = events.clone();
        let forward = tokio::spawn(async move {
            let mut text = String::new();
            let mut reasoning = String::new();
            while let Some(chunk) = chunk_rx.recv().await {
                match chunk {
                    StreamChunk::Text(d) => {
                        text.push_str(&d);
                        let _ = ev_tx.send(AgentEvent::TextDelta {
                            thread_id: tid.clone(),
                            delta: d,
                        });
                    }
                    StreamChunk::Reasoning(d) => {
                        reasoning.push_str(&d);
                        let _ = ev_tx.send(AgentEvent::ReasoningDelta {
                            thread_id: tid.clone(),
                            delta: d,
                        });
                    }
                }
            }
            (text, reasoning)
        });

        let result = run_cli_harness(
            &cfg.provider,
            &cfg.workspace_root,
            &prompt,
            chunk_tx,
            cancel_rx,
        )
        .await;
        let (text, reasoning) = forward.await.unwrap_or_default();

        match result {
            Ok(_) => {
                let mut msg = ChatMessage::assistant(&thread_id, text);
                if !reasoning.is_empty() {
                    msg.reasoning = Some(reasoning);
                }
                msg.elapsed_ms = Some(started.elapsed().as_millis() as u64);
                let _ = events.send(AgentEvent::AssistantCommitted {
                    thread_id: thread_id.clone(),
                    message: msg,
                });
                let _ = events.send(AgentEvent::TurnFinished {
                    thread_id,
                    elapsed_ms: started.elapsed().as_millis() as u64,
                });
            }
            Err(error) => {
                let _ = events.send(AgentEvent::TurnError { thread_id, error });
            }
        }
        return;
    }

    let client = match build_http_client() {
        Ok(c) => c,
        Err(error) => {
            let _ = events.send(AgentEvent::TurnError { thread_id, error });
            return;
        }
    };

    let system_prompt = default_system_prompt(&cfg.workspace_root, cfg.access_mode);
    let mut history = cfg.history;
    let mut allow_all_in_thread = false;
    let mut checkpoint_taken = false;

    for _step in 0..cfg.max_steps.max(1) {
        if *cancel_rx.borrow() {
            let _ = events.send(AgentEvent::TurnError {
                thread_id,
                error: "Cancelled by user.".to_string(),
            });
            return;
        }

        let (chunk_tx, mut chunk_rx) = mpsc::unbounded_channel();
        let tid = thread_id.clone();
        let ev_tx = events.clone();
        let forward = tokio::spawn(async move {
            while let Some(chunk) = chunk_rx.recv().await {
                match chunk {
                    StreamChunk::Text(d) => {
                        let _ = ev_tx.send(AgentEvent::TextDelta {
                            thread_id: tid.clone(),
                            delta: d,
                        });
                    }
                    StreamChunk::Reasoning(d) => {
                        let _ = ev_tx.send(AgentEvent::ReasoningDelta {
                            thread_id: tid.clone(),
                            delta: d,
                        });
                    }
                }
            }
        });

        let turn_res = tokio::select! {
            _ = cancel_rx.changed() => {
                if *cancel_rx.borrow() {
                    Err("Cancelled by user.".to_string())
                } else {
                    Err("Cancelled.".to_string())
                }
            }
            res = stream_completion(
                CompletionRequest {
                    client: &client,
                    provider: &cfg.provider,
                    api_key: cfg.api_key.as_deref(),
                    model_id: &cfg.model_id,
                    system_prompt: &system_prompt,
                    history: &history,
                    effort: cfg.reasoning_effort,
                },
                chunk_tx,
            ) => res,
        };
        let _ = forward.await;

        let turn = match turn_res {
            Ok(t) => t,
            Err(error) => {
                let _ = events.send(AgentEvent::TurnError { thread_id, error });
                return;
            }
        };

        let mut assistant_msg = ChatMessage::assistant(&thread_id, turn.text.clone());
        if !turn.reasoning.is_empty() {
            assistant_msg.reasoning = Some(turn.reasoning.clone());
        }
        assistant_msg.tool_calls = turn
            .tool_calls
            .iter()
            .map(|tc| ToolCallRecord {
                id: tc.id.clone(),
                name: tc.name.clone(),
                arguments_json: tc.arguments_json.clone(),
                status: ToolStatus::Running,
                output: String::new(),
                diff_stats: None,
                duration_ms: None,
            })
            .collect();
        assistant_msg.elapsed_ms = Some(started.elapsed().as_millis() as u64);

        let _ = events.send(AgentEvent::AssistantCommitted {
            thread_id: thread_id.clone(),
            message: assistant_msg.clone(),
        });
        history.push(assistant_msg);

        if turn.tool_calls.is_empty() {
            let _ = events.send(AgentEvent::TurnFinished {
                thread_id,
                elapsed_ms: started.elapsed().as_millis() as u64,
            });
            return;
        }

        for tc in turn.tool_calls {
            if *cancel_rx.borrow() {
                let _ = events.send(AgentEvent::TurnError {
                    thread_id,
                    error: "Cancelled by user.".to_string(),
                });
                return;
            }

            let args: Value =
                serde_json::from_str(&tc.arguments_json).unwrap_or_else(|_| serde_json::json!({}));
            let spec = inspect_tool(&cfg.workspace_root, &tc.name, &args);

            let mut record = ToolCallRecord {
                id: tc.id.clone(),
                name: tc.name.clone(),
                arguments_json: tc.arguments_json.clone(),
                status: ToolStatus::Running,
                output: String::new(),
                diff_stats: None,
                duration_ms: None,
            };

            if cfg.access_mode.is_blocked(spec.is_mutating, spec.is_shell) {
                record.status = ToolStatus::Blocked;
                record.output = format!("Blocked by Plan only mode: {}", spec.summary);
                let _ = events.send(AgentEvent::ToolUpdated {
                    thread_id: thread_id.clone(),
                    record: record.clone(),
                });
                let tool_msg = ChatMessage::tool_result(&thread_id, tc.id, record.output);
                let _ = events.send(AgentEvent::ToolResultCommitted {
                    thread_id: thread_id.clone(),
                    message: tool_msg.clone(),
                });
                history.push(tool_msg);
                continue;
            }

            if !allow_all_in_thread
                && cfg
                    .access_mode
                    .needs_approval(spec.is_mutating, spec.is_shell)
            {
                record.status = ToolStatus::PendingApproval;
                let _ = events.send(AgentEvent::ToolUpdated {
                    thread_id: thread_id.clone(),
                    record: record.clone(),
                });

                let (resp_tx, resp_rx) = oneshot::channel();
                let pretty = serde_json::to_string_pretty(&args)
                    .unwrap_or_else(|_| tc.arguments_json.clone());
                let _ = events.send(AgentEvent::ApprovalNeeded {
                    thread_id: thread_id.clone(),
                    request: PendingApproval {
                        tool_call_id: tc.id.clone(),
                        tool_name: tc.name.clone(),
                        summary: spec.summary.clone(),
                        arguments_pretty: pretty,
                        preview_diff: spec.preview_diff.clone(),
                    },
                    responder: resp_tx,
                });

                let decision = tokio::select! {
                    _ = cancel_rx.changed() => ApprovalDecision::Deny,
                    d = resp_rx => d.unwrap_or(ApprovalDecision::Deny),
                };

                match decision {
                    ApprovalDecision::AllowOnce => {}
                    ApprovalDecision::AllowAllInThread => {
                        allow_all_in_thread = true;
                    }
                    ApprovalDecision::Deny => {
                        record.status = ToolStatus::Denied;
                        record.output = format!("Denied by user: {}", spec.summary);
                        let _ = events.send(AgentEvent::ToolUpdated {
                            thread_id: thread_id.clone(),
                            record: record.clone(),
                        });
                        let tool_msg = ChatMessage::tool_result(&thread_id, tc.id, record.output);
                        let _ = events.send(AgentEvent::ToolResultCommitted {
                            thread_id: thread_id.clone(),
                            message: tool_msg.clone(),
                        });
                        history.push(tool_msg);
                        continue;
                    }
                }
            }

            if spec.is_mutating && !checkpoint_taken && cfg.auto_git_checkpoints {
                checkpoint_taken = true;
                if let Some(hash) = git::create_checkpoint(&cfg.workspace_root) {
                    let _ = events.send(AgentEvent::CheckpointCreated {
                        thread_id: thread_id.clone(),
                        commit_hash: hash,
                    });
                }
            }

            record.status = ToolStatus::Running;
            let _ = events.send(AgentEvent::ToolUpdated {
                thread_id: thread_id.clone(),
                record: record.clone(),
            });

            let exec = execute_tool(
                &cfg.workspace_root,
                &thread_id,
                &tc.name,
                &args,
                cfg.command_timeout_secs,
            )
            .await;

            record.status = if exec.succeeded {
                ToolStatus::Succeeded
            } else {
                ToolStatus::Failed
            };
            record.output = exec.output.clone();
            record.diff_stats = exec.diff_stats;
            record.duration_ms = Some(exec.duration_ms);

            let _ = events.send(AgentEvent::ToolUpdated {
                thread_id: thread_id.clone(),
                record,
            });
            if let Some(change) = exec.file_change {
                let _ = events.send(AgentEvent::FileChanged {
                    thread_id: thread_id.clone(),
                    change,
                });
            }

            let tool_msg = ChatMessage::tool_result(&thread_id, tc.id, exec.output);
            let _ = events.send(AgentEvent::ToolResultCommitted {
                thread_id: thread_id.clone(),
                message: tool_msg.clone(),
            });
            history.push(tool_msg);
        }
    }

    let _ = events.send(AgentEvent::TurnFinished {
        thread_id,
        elapsed_ms: started.elapsed().as_millis() as u64,
    });
}
