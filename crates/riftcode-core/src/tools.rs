use std::path::{Component, Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use chrono::Utc;
use ignore::WalkBuilder;
use regex::RegexBuilder;
use serde_json::{Value, json};
use tokio::io::AsyncReadExt;
use tokio::process::Command;
use uuid::Uuid;

use crate::diff::unified_diff;
use crate::types::{ChangeStatus, DiffStats, FileChange};

const MAX_READ_BYTES: usize = 256 * 1024;
const MAX_OUTPUT_CHARS: usize = 24_000;

/// Metadata about a tool call before execution (used by AccessMode & approval UI).
#[derive(Debug, Clone)]
pub struct ToolSpec {
    pub is_mutating: bool,
    pub is_shell: bool,
    pub summary: String,
    pub preview_diff: Option<String>,
}

/// Result of running a workspace tool.
#[derive(Debug, Clone)]
pub struct ToolExecution {
    pub output: String,
    pub succeeded: bool,
    pub diff_stats: Option<DiffStats>,
    pub file_change: Option<FileChange>,
    pub duration_ms: u64,
}

/// OpenAI-style JSON Schema tool definitions exposed to models.
pub fn tool_definitions() -> Value {
    json!([
        {
            "type": "function",
            "function": {
                "name": "read_file",
                "description": "Read a UTF-8 text file inside the active workspace.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "Workspace-relative path" },
                        "start_line": { "type": "integer", "description": "Optional 1-based starting line" },
                        "end_line": { "type": "integer", "description": "Optional 1-based inclusive ending line" }
                    },
                    "required": ["path"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "write_file",
                "description": "Create or overwrite a file inside the active workspace.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "Workspace-relative path" },
                        "content": { "type": "string", "description": "Complete file contents" }
                    },
                    "required": ["path", "content"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "edit_file",
                "description": "Replace an exact unique substring inside an existing workspace file.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "Workspace-relative path" },
                        "old_text": { "type": "string", "description": "Exact text to replace" },
                        "new_text": { "type": "string", "description": "Replacement text" }
                    },
                    "required": ["path", "old_text", "new_text"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "list_dir",
                "description": "List files and directories inside a workspace path (respects .gitignore).",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "Workspace-relative directory (default '.')" },
                        "max_depth": { "type": "integer", "description": "Max traversal depth (default 3)" }
                    }
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "search_text",
                "description": "Search text or regex across workspace files (respects .gitignore).",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "query": { "type": "string", "description": "Text or regex pattern" },
                        "case_sensitive": { "type": "boolean", "description": "Case-sensitive match (default false)" },
                        "max_results": { "type": "integer", "description": "Maximum matching lines (default 60)" }
                    },
                    "required": ["query"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "run_command",
                "description": "Run a shell command in the workspace root directory (sh on Unix, cmd on Windows).",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "command": { "type": "string", "description": "Shell command to execute" }
                    },
                    "required": ["command"]
                }
            }
        }
    ])
}

/// Resolve a workspace-relative path safely, blocking path traversal outside `root`.
pub fn resolve_safe_path(root: &Path, rel: &str) -> Result<PathBuf, String> {
    let raw = Path::new(rel);
    if raw.is_absolute() {
        return Err(format!("absolute path denied: {rel}"));
    }
    let mut normalized = PathBuf::new();
    for comp in raw.components() {
        match comp {
            Component::CurDir => {}
            Component::Normal(part) => normalized.push(part),
            Component::ParentDir => {
                if !normalized.pop() {
                    return Err(format!("path escapes workspace root: {rel}"));
                }
            }
            Component::RootDir | Component::Prefix(_) => {
                return Err(format!("absolute path denied: {rel}"));
            }
        }
    }
    let full = root.join(&normalized);
    if let (Ok(canon_root), Ok(canon_full)) = (root.canonicalize(), full.canonicalize())
        && !canon_full.starts_with(&canon_root)
    {
        return Err(format!("symlink escapes workspace root: {rel}"));
    }
    Ok(full)
}

/// Normalize path separators to forward slashes for clean cross-platform diffs.
pub fn display_rel_path(rel: &str) -> String {
    rel.replace('\\', "/")
}

/// Inspect a requested tool call for permission checks and diff preview generation.
pub fn inspect_tool(root: &Path, name: &str, args: &Value) -> ToolSpec {
    match name {
        "read_file" => {
            let p = args.get("path").and_then(Value::as_str).unwrap_or("");
            ToolSpec {
                is_mutating: false,
                is_shell: false,
                summary: format!("Read {}", display_rel_path(p)),
                preview_diff: None,
            }
        }
        "list_dir" => {
            let p = args.get("path").and_then(Value::as_str).unwrap_or(".");
            ToolSpec {
                is_mutating: false,
                is_shell: false,
                summary: format!("List {}", display_rel_path(p)),
                preview_diff: None,
            }
        }
        "search_text" => {
            let q = args.get("query").and_then(Value::as_str).unwrap_or("");
            ToolSpec {
                is_mutating: false,
                is_shell: false,
                summary: format!("Search \"{q}\""),
                preview_diff: None,
            }
        }
        "write_file" => {
            let p = args.get("path").and_then(Value::as_str).unwrap_or("");
            let content = args.get("content").and_then(Value::as_str).unwrap_or("");
            let disp = display_rel_path(p);
            let preview = resolve_safe_path(root, p).ok().map(|full| {
                let old = std::fs::read_to_string(&full).unwrap_or_default();
                unified_diff(&disp, &old, content).0
            });
            ToolSpec {
                is_mutating: true,
                is_shell: false,
                summary: format!("Write {disp}"),
                preview_diff: preview,
            }
        }
        "edit_file" => {
            let p = args.get("path").and_then(Value::as_str).unwrap_or("");
            let old_text = args.get("old_text").and_then(Value::as_str).unwrap_or("");
            let new_text = args.get("new_text").and_then(Value::as_str).unwrap_or("");
            let disp = display_rel_path(p);
            let preview = resolve_safe_path(root, p).ok().and_then(|full| {
                let old = std::fs::read_to_string(&full).ok()?;
                if old.contains(old_text) {
                    let updated = old.replacen(old_text, new_text, 1);
                    Some(unified_diff(&disp, &old, &updated).0)
                } else {
                    None
                }
            });
            ToolSpec {
                is_mutating: true,
                is_shell: false,
                summary: format!("Edit {disp}"),
                preview_diff: preview,
            }
        }
        "run_command" => {
            let cmd = args.get("command").and_then(Value::as_str).unwrap_or("");
            ToolSpec {
                is_mutating: true,
                is_shell: true,
                summary: format!("Run `{}`", truncate_chars(cmd, 80)),
                preview_diff: None,
            }
        }
        other => ToolSpec {
            is_mutating: true,
            is_shell: false,
            summary: format!("Call unknown tool `{other}`"),
            preview_diff: None,
        },
    }
}

/// Execute a validated tool inside `workspace_root`.
pub async fn execute_tool(
    workspace_root: &Path,
    thread_id: &str,
    name: &str,
    args: &Value,
    timeout_secs: u64,
) -> ToolExecution {
    let started = Instant::now();
    let result = match name {
        "read_file" => exec_read_file(workspace_root, args),
        "write_file" => exec_write_file(workspace_root, thread_id, args),
        "edit_file" => exec_edit_file(workspace_root, thread_id, args),
        "list_dir" => exec_list_dir(workspace_root, args),
        "search_text" => exec_search_text(workspace_root, args),
        "run_command" => exec_run_command(workspace_root, args, timeout_secs).await,
        other => ToolOutcome::err(format!("Unknown tool: {other}")),
    };
    ToolExecution {
        output: truncate_chars(&result.output, MAX_OUTPUT_CHARS),
        succeeded: result.succeeded,
        diff_stats: result.diff_stats,
        file_change: result.file_change,
        duration_ms: started.elapsed().as_millis() as u64,
    }
}

/// Revert a previously applied `FileChange` on disk safely.
pub fn revert_file_change(workspace_root: &Path, change: &FileChange) -> Result<(), String> {
    let path = resolve_safe_path(workspace_root, &change.file_path)?;
    match &change.old_content {
        Some(old) => {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("create parent dir failed: {e}"))?;
            }
            std::fs::write(&path, old).map_err(|e| format!("restore file failed: {e}"))
        }
        None => {
            if path.exists() {
                std::fs::remove_file(&path).map_err(|e| format!("remove created file failed: {e}"))
            } else {
                Ok(())
            }
        }
    }
}

struct ToolOutcome {
    output: String,
    succeeded: bool,
    diff_stats: Option<DiffStats>,
    file_change: Option<FileChange>,
}

impl ToolOutcome {
    fn ok(output: impl Into<String>) -> Self {
        Self {
            output: output.into(),
            succeeded: true,
            diff_stats: None,
            file_change: None,
        }
    }

    fn err(output: impl Into<String>) -> Self {
        Self {
            output: output.into(),
            succeeded: false,
            diff_stats: None,
            file_change: None,
        }
    }
}

fn exec_read_file(root: &Path, args: &Value) -> ToolOutcome {
    let rel = match args.get("path").and_then(Value::as_str) {
        Some(p) if !p.is_empty() => p,
        _ => return ToolOutcome::err("missing required argument: path"),
    };
    let path = match resolve_safe_path(root, rel) {
        Ok(p) => p,
        Err(e) => return ToolOutcome::err(e),
    };
    let bytes = match std::fs::read(&path) {
        Ok(b) => b,
        Err(e) => return ToolOutcome::err(format!("read failed: {e}")),
    };
    let slice = if bytes.len() > MAX_READ_BYTES {
        &bytes[..MAX_READ_BYTES]
    } else {
        &bytes
    };
    let text = String::from_utf8_lossy(slice);
    let lines: Vec<&str> = text.lines().collect();
    let start = args
        .get("start_line")
        .and_then(Value::as_u64)
        .map(|n| n.max(1) as usize)
        .unwrap_or(1);
    let end = args
        .get("end_line")
        .and_then(Value::as_u64)
        .map(|n| n as usize)
        .unwrap_or(lines.len())
        .min(lines.len());

    if start > lines.len() && !lines.is_empty() {
        return ToolOutcome::ok(format!(
            "(start_line {start} past EOF, file has {} lines)",
            lines.len()
        ));
    }

    let mut out = String::new();
    for idx in start..=end {
        if idx == 0 || idx > lines.len() {
            continue;
        }
        out.push_str(&format!("{idx:>5} | {}\n", lines[idx - 1]));
    }
    if bytes.len() > MAX_READ_BYTES {
        out.push_str("\n... [file truncated at 256 KiB] ...\n");
    }
    ToolOutcome::ok(out)
}

fn exec_write_file(root: &Path, thread_id: &str, args: &Value) -> ToolOutcome {
    let rel = match args.get("path").and_then(Value::as_str) {
        Some(p) if !p.is_empty() => p,
        _ => return ToolOutcome::err("missing required argument: path"),
    };
    let content = match args.get("content").and_then(Value::as_str) {
        Some(c) => c,
        None => return ToolOutcome::err("missing required argument: content"),
    };
    let path = match resolve_safe_path(root, rel) {
        Ok(p) => p,
        Err(e) => return ToolOutcome::err(e),
    };
    let old_content = std::fs::read_to_string(&path).ok();
    if let Some(parent) = path.parent()
        && let Err(e) = std::fs::create_dir_all(parent)
    {
        return ToolOutcome::err(format!("create directory failed: {e}"));
    }
    if let Err(e) = std::fs::write(&path, content) {
        return ToolOutcome::err(format!("write failed: {e}"));
    }
    let disp = display_rel_path(rel);
    let (diff_text, stats) = unified_diff(&disp, old_content.as_deref().unwrap_or(""), content);
    let change = FileChange {
        id: Uuid::new_v4().to_string(),
        thread_id: thread_id.to_string(),
        file_path: disp.clone(),
        old_content,
        new_content: content.to_string(),
        unified_diff: diff_text.clone(),
        stats,
        status: ChangeStatus::PendingReview,
        created_at: Utc::now(),
    };
    ToolOutcome {
        output: format!(
            "Wrote {disp} (+{} -{} lines)\n{diff_text}",
            stats.additions, stats.deletions
        ),
        succeeded: true,
        diff_stats: Some(stats),
        file_change: Some(change),
    }
}

fn exec_edit_file(root: &Path, thread_id: &str, args: &Value) -> ToolOutcome {
    let rel = match args.get("path").and_then(Value::as_str) {
        Some(p) if !p.is_empty() => p,
        _ => return ToolOutcome::err("missing required argument: path"),
    };
    let old_text = match args.get("old_text").and_then(Value::as_str) {
        Some(t) if !t.is_empty() => t,
        _ => return ToolOutcome::err("missing required argument: old_text"),
    };
    let new_text = match args.get("new_text").and_then(Value::as_str) {
        Some(t) => t,
        None => return ToolOutcome::err("missing required argument: new_text"),
    };
    let path = match resolve_safe_path(root, rel) {
        Ok(p) => p,
        Err(e) => return ToolOutcome::err(e),
    };
    let old_content = match std::fs::read_to_string(&path) {
        Ok(c) => c,
        Err(e) => return ToolOutcome::err(format!("read failed: {e}")),
    };
    let count = old_content.matches(old_text).count();
    if count == 0 {
        return ToolOutcome::err("old_text not found in file");
    }
    if count > 1 {
        return ToolOutcome::err(format!(
            "old_text matched {count} locations; provide more context to make it unique"
        ));
    }
    let updated = old_content.replacen(old_text, new_text, 1);
    if let Err(e) = std::fs::write(&path, &updated) {
        return ToolOutcome::err(format!("write failed: {e}"));
    }
    let disp = display_rel_path(rel);
    let (diff_text, stats) = unified_diff(&disp, &old_content, &updated);
    let change = FileChange {
        id: Uuid::new_v4().to_string(),
        thread_id: thread_id.to_string(),
        file_path: disp.clone(),
        old_content: Some(old_content),
        new_content: updated,
        unified_diff: diff_text.clone(),
        stats,
        status: ChangeStatus::PendingReview,
        created_at: Utc::now(),
    };
    ToolOutcome {
        output: format!(
            "Edited {disp} (+{} -{} lines)\n{diff_text}",
            stats.additions, stats.deletions
        ),
        succeeded: true,
        diff_stats: Some(stats),
        file_change: Some(change),
    }
}

fn exec_list_dir(root: &Path, args: &Value) -> ToolOutcome {
    let rel = args.get("path").and_then(Value::as_str).unwrap_or(".");
    let max_depth = args
        .get("max_depth")
        .and_then(Value::as_u64)
        .unwrap_or(3)
        .clamp(1, 8) as usize;
    let target = match resolve_safe_path(root, rel) {
        Ok(p) => p,
        Err(e) => return ToolOutcome::err(e),
    };
    let mut entries = Vec::new();
    let walker = WalkBuilder::new(&target)
        .max_depth(Some(max_depth))
        .hidden(false)
        .git_ignore(true)
        .filter_entry(|e| {
            e.file_name() != ".git" && e.file_name() != "node_modules" && e.file_name() != "target"
        })
        .build();

    for entry in walker.flatten() {
        if entry.path() == target {
            continue;
        }
        let rel_p = entry
            .path()
            .strip_prefix(root)
            .unwrap_or(entry.path())
            .to_string_lossy()
            .replace('\\', "/");
        let suffix = if entry.file_type().is_some_and(|t| t.is_dir()) {
            "/"
        } else {
            ""
        };
        entries.push(format!("{rel_p}{suffix}"));
        if entries.len() >= 300 {
            entries.push("... [truncated at 300 entries]".to_string());
            break;
        }
    }
    entries.sort();
    ToolOutcome::ok(entries.join("\n"))
}

fn exec_search_text(root: &Path, args: &Value) -> ToolOutcome {
    let query = match args.get("query").and_then(Value::as_str) {
        Some(q) if !q.is_empty() => q,
        _ => return ToolOutcome::err("missing required argument: query"),
    };
    let case_sensitive = args
        .get("case_sensitive")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let max_results = args
        .get("max_results")
        .and_then(Value::as_u64)
        .unwrap_or(60)
        .clamp(1, 200) as usize;

    let re = match RegexBuilder::new(query)
        .case_insensitive(!case_sensitive)
        .build()
    {
        Ok(r) => r,
        Err(_) => {
            // Fall back to literal match when query is not valid regex.
            match RegexBuilder::new(&regex::escape(query))
                .case_insensitive(!case_sensitive)
                .build()
            {
                Ok(r) => r,
                Err(e) => return ToolOutcome::err(format!("invalid query: {e}")),
            }
        }
    };

    let mut matches = Vec::new();
    let walker = WalkBuilder::new(root)
        .hidden(false)
        .git_ignore(true)
        .filter_entry(|e| {
            e.file_name() != ".git" && e.file_name() != "node_modules" && e.file_name() != "target"
        })
        .build();

    'outer: for entry in walker.flatten() {
        if !entry.file_type().is_some_and(|t| t.is_file()) {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if meta.len() > MAX_READ_BYTES as u64 {
            continue;
        }
        let Ok(content) = std::fs::read_to_string(entry.path()) else {
            continue;
        };
        let rel = entry
            .path()
            .strip_prefix(root)
            .unwrap_or(entry.path())
            .to_string_lossy()
            .replace('\\', "/");
        for (idx, line) in content.lines().enumerate() {
            if re.is_match(line) {
                matches.push(format!(
                    "{rel}:{}: {}",
                    idx + 1,
                    truncate_chars(line.trim(), 180)
                ));
                if matches.len() >= max_results {
                    matches.push(format!("... [stopped at {max_results} matches]"));
                    break 'outer;
                }
            }
        }
    }

    if matches.is_empty() {
        ToolOutcome::ok("No matches found.")
    } else {
        ToolOutcome::ok(matches.join("\n"))
    }
}

async fn exec_run_command(root: &Path, args: &Value, timeout_secs: u64) -> ToolOutcome {
    let command_str = match args.get("command").and_then(Value::as_str) {
        Some(c) if !c.trim().is_empty() => c,
        _ => return ToolOutcome::err("missing required argument: command"),
    };

    let mut cmd = if cfg!(windows) {
        let mut c = Command::new("cmd");
        c.args(["/C", command_str]);
        c
    } else {
        let mut c = Command::new("sh");
        c.args(["-c", command_str]);
        c
    };

    cmd.current_dir(root)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => return ToolOutcome::err(format!("failed to spawn command: {e}")),
    };

    let mut stdout_handle = child.stdout.take();
    let mut stderr_handle = child.stderr.take();

    let wait_fut = async {
        let mut out_buf = Vec::new();
        let mut err_buf = Vec::new();
        if let Some(ref mut s) = stdout_handle {
            let _ = s.read_to_end(&mut out_buf).await;
        }
        if let Some(ref mut s) = stderr_handle {
            let _ = s.read_to_end(&mut err_buf).await;
        }
        let status = child.wait().await;
        (status, out_buf, err_buf)
    };

    match tokio::time::timeout(Duration::from_secs(timeout_secs.max(1)), wait_fut).await {
        Ok((Ok(status), out_buf, err_buf)) => {
            let stdout = String::from_utf8_lossy(&out_buf);
            let stderr = String::from_utf8_lossy(&err_buf);
            let code = status.code().unwrap_or(-1);
            let mut combined = format!("Exit code: {code}\n");
            if !stdout.trim().is_empty() {
                combined.push_str(&stdout);
            }
            if !stderr.trim().is_empty() {
                if !combined.ends_with('\n') {
                    combined.push('\n');
                }
                combined.push_str("[stderr]\n");
                combined.push_str(&stderr);
            }
            ToolOutcome {
                output: combined,
                succeeded: status.success(),
                diff_stats: None,
                file_change: None,
            }
        }
        Ok((Err(e), _, _)) => ToolOutcome::err(format!("wait failed: {e}")),
        Err(_) => {
            let _ = child.kill().await;
            ToolOutcome::err(format!("command timed out after {timeout_secs}s"))
        }
    }
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    let prefix: String = s.chars().take(max_chars).collect();
    format!("{prefix}\n... [truncated]")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_path_traversal() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(resolve_safe_path(tmp.path(), "../etc/passwd").is_err());
        assert!(resolve_safe_path(tmp.path(), "/etc/passwd").is_err());
        assert!(resolve_safe_path(tmp.path(), "src/main.rs").is_ok());
    }

    #[tokio::test]
    async fn write_edit_read_search_and_revert() {
        let tmp = tempfile::tempdir().unwrap();
        let w = execute_tool(
            tmp.path(),
            "t1",
            "write_file",
            &json!({"path": "src/lib.rs", "content": "pub fn greet() -> &'static str {\n    \"hi\"\n}\n"}),
            10,
        )
        .await;
        assert!(w.succeeded);
        assert_eq!(w.diff_stats.unwrap().additions, 3);

        let e = execute_tool(
            tmp.path(),
            "t1",
            "edit_file",
            &json!({"path": "src/lib.rs", "old_text": "\"hi\"", "new_text": "\"hello\""}),
            10,
        )
        .await;
        assert!(e.succeeded);
        let edit_change = e.file_change.unwrap();

        let r = execute_tool(
            tmp.path(),
            "t1",
            "read_file",
            &json!({"path": "src/lib.rs"}),
            10,
        )
        .await;
        assert!(r.output.contains("\"hello\""));

        let s = execute_tool(
            tmp.path(),
            "t1",
            "search_text",
            &json!({"query": "greet"}),
            10,
        )
        .await;
        assert!(s.output.contains("src/lib.rs:1"));

        revert_file_change(tmp.path(), &edit_change).unwrap();
        let after = std::fs::read_to_string(tmp.path().join("src/lib.rs")).unwrap();
        assert!(after.contains("\"hi\""));

        let cmd = execute_tool(
            tmp.path(),
            "t1",
            "run_command",
            &json!({"command": "echo riftcode-ok"}),
            10,
        )
        .await;
        assert!(cmd.succeeded);
        assert!(cmd.output.contains("riftcode-ok"));
    }
}
