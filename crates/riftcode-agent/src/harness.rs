use std::path::Path;
use std::process::Stdio;

use riftcode_core::ProviderConfig;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::{mpsc, watch};

use crate::client::StreamChunk;

/// Check whether an executable exists on `PATH` (cross-platform Linux/macOS/Windows).
pub fn is_command_available(name: &str) -> bool {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return false;
    }
    let path_var = std::env::var_os("PATH").unwrap_or_default();
    let exts: Vec<&str> = if cfg!(windows) {
        vec!["", ".exe", ".cmd", ".bat"]
    } else {
        vec![""]
    };

    for dir in std::env::split_paths(&path_var) {
        for ext in &exts {
            let candidate = dir.join(format!("{trimmed}{ext}"));
            if candidate.is_file() {
                return true;
            }
        }
    }
    false
}

/// Run an installed local CLI coding agent (e.g. `claude`, `codex`, `opencode`)
/// inside `workspace_root`, streaming its stdout and stderr lines back in real time.
pub async fn run_cli_harness(
    provider: &ProviderConfig,
    workspace_root: &Path,
    prompt: &str,
    tx: mpsc::UnboundedSender<StreamChunk>,
    mut cancel_rx: watch::Receiver<bool>,
) -> Result<String, String> {
    let bin = provider
        .cli_command
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| format!("Provider {} has no cli_command configured", provider.name))?;

    if !is_command_available(bin) {
        return Err(format!(
            "CLI binary `{bin}` was not found on PATH. Install it first or switch to an API provider."
        ));
    }

    let mut cmd = Command::new(bin);
    cmd.args(&provider.cli_args)
        .arg(prompt)
        .current_dir(workspace_root)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("failed to launch `{bin}`: {e}"))?;

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let mut out_lines = stdout.map(|s| BufReader::new(s).lines());
    let mut err_lines = stderr.map(|s| BufReader::new(s).lines());

    let mut full = String::new();
    let mut out_done = out_lines.is_none();
    let mut err_done = err_lines.is_none();

    while !out_done || !err_done {
        tokio::select! {
            _ = cancel_rx.changed() => {
                if *cancel_rx.borrow() {
                    let _ = child.kill().await;
                    return Err("Cancelled by user.".to_string());
                }
            }
            res = async {
                match out_lines.as_mut() {
                    Some(l) => l.next_line().await,
                    None => std::future::pending().await,
                }
            }, if !out_done => {
                match res {
                    Ok(Some(line)) => {
                        full.push_str(&line);
                        full.push('\n');
                        let _ = tx.send(StreamChunk::Text(format!("{line}\n")));
                    }
                    _ => out_done = true,
                }
            }
            res = async {
                match err_lines.as_mut() {
                    Some(l) => l.next_line().await,
                    None => std::future::pending().await,
                }
            }, if !err_done => {
                match res {
                    Ok(Some(line)) => {
                        let _ = tx.send(StreamChunk::Reasoning(format!("{line}\n")));
                    }
                    _ => err_done = true,
                }
            }
        }
    }

    let status = child
        .wait()
        .await
        .map_err(|e| format!("waiting for `{bin}` failed: {e}"))?;
    if !status.success() {
        return Err(format!("`{bin}` exited with status {status}"));
    }
    Ok(full)
}
