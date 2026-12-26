use std::path::Path;
use std::sync::{Arc, Mutex};

use chrono::{DateTime, Utc};
use rusqlite::{Connection, OptionalExtension, params};

use crate::types::{
    AccessMode, ChangeStatus, ChatMessage, DiffStats, FileChange, MessageRole, Project,
    ReasoningEffort, Thread, ToolCallRecord,
};

/// Embedded SQLite store (WAL mode, foreign keys enforced) for local-first persistence.
#[derive(Clone)]
pub struct Store {
    conn: Arc<Mutex<Connection>>,
}

impl Store {
    pub fn open(path: &Path) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("create db dir: {e}"))?;
        }
        let conn = Connection::open(path).map_err(|e| format!("open sqlite db: {e}"))?;
        let store = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        store.migrate()?;
        Ok(store)
    }

    pub fn open_in_memory() -> Result<Self, String> {
        let conn = Connection::open_in_memory().map_err(|e| format!("open memory db: {e}"))?;
        let store = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        store.migrate()?;
        Ok(store)
    }

    fn migrate(&self) -> Result<(), String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "store mutex poisoned".to_string())?;
        conn.execute_batch(
            r#"
            PRAGMA journal_mode = WAL;
            PRAGMA foreign_keys = ON;
            PRAGMA synchronous = NORMAL;
            PRAGMA cache_size = -512;
            PRAGMA mmap_size = 0;
            PRAGMA temp_store = MEMORY;

            CREATE TABLE IF NOT EXISTS projects (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                root_path TEXT NOT NULL UNIQUE,
                is_git_repo INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS threads (
                id TEXT PRIMARY KEY,
                project_id TEXT REFERENCES projects(id) ON DELETE SET NULL,
                title TEXT NOT NULL,
                provider_id TEXT NOT NULL,
                model_id TEXT NOT NULL,
                access_mode TEXT NOT NULL,
                reasoning_effort TEXT NOT NULL,
                worktree_path TEXT,
                worktree_branch TEXT,
                pinned INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS messages (
                id TEXT PRIMARY KEY,
                thread_id TEXT NOT NULL REFERENCES threads(id) ON DELETE CASCADE,
                seq INTEGER NOT NULL,
                role TEXT NOT NULL,
                content TEXT NOT NULL,
                reasoning TEXT,
                tool_calls_json TEXT NOT NULL DEFAULT '[]',
                tool_call_id TEXT,
                elapsed_ms INTEGER,
                created_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_messages_thread_seq ON messages(thread_id, seq);

            CREATE TABLE IF NOT EXISTS file_changes (
                id TEXT PRIMARY KEY,
                thread_id TEXT NOT NULL REFERENCES threads(id) ON DELETE CASCADE,
                file_path TEXT NOT NULL,
                old_content TEXT,
                new_content TEXT NOT NULL,
                unified_diff TEXT NOT NULL,
                additions INTEGER NOT NULL DEFAULT 0,
                deletions INTEGER NOT NULL DEFAULT 0,
                status TEXT NOT NULL,
                created_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_file_changes_thread ON file_changes(thread_id);
            "#,
        )
        .map_err(|e| format!("sqlite migrate: {e}"))?;
        Ok(())
    }

    pub fn upsert_project(&self, project: &Project) -> Result<(), String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "store mutex poisoned".to_string())?;
        conn.execute(
            r#"
            INSERT INTO projects (id, name, root_path, is_git_repo, created_at)
            VALUES (?1, ?2, ?3, ?4, ?5)
            ON CONFLICT(root_path) DO UPDATE SET
                name = excluded.name,
                is_git_repo = excluded.is_git_repo
            "#,
            params![
                project.id,
                project.name,
                project.root_path,
                project.is_git_repo as i32,
                project.created_at.to_rfc3339(),
            ],
        )
        .map_err(|e| format!("upsert project: {e}"))?;
        Ok(())
    }

    pub fn list_projects(&self) -> Result<Vec<Project>, String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "store mutex poisoned".to_string())?;
        let mut stmt = conn
            .prepare("SELECT id, name, root_path, is_git_repo, created_at FROM projects ORDER BY created_at DESC")
            .map_err(|e| format!("list projects prepare: {e}"))?;
        let rows = stmt
            .query_map([], |row| {
                let ts: String = row.get(4)?;
                Ok(Project {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    root_path: row.get(2)?,
                    is_git_repo: row.get::<_, i32>(3)? != 0,
                    created_at: parse_ts(&ts),
                })
            })
            .map_err(|e| format!("list projects query: {e}"))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("list projects row: {e}"))
    }

    pub fn upsert_thread(&self, thread: &Thread) -> Result<(), String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "store mutex poisoned".to_string())?;
        conn.execute(
            r#"
            INSERT INTO threads (
                id, project_id, title, provider_id, model_id,
                access_mode, reasoning_effort, worktree_path, worktree_branch,
                pinned, created_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
            ON CONFLICT(id) DO UPDATE SET
                project_id = excluded.project_id,
                title = excluded.title,
                provider_id = excluded.provider_id,
                model_id = excluded.model_id,
                access_mode = excluded.access_mode,
                reasoning_effort = excluded.reasoning_effort,
                worktree_path = excluded.worktree_path,
                worktree_branch = excluded.worktree_branch,
                pinned = excluded.pinned,
                updated_at = excluded.updated_at
            "#,
            params![
                thread.id,
                thread.project_id,
                thread.title,
                thread.provider_id,
                thread.model_id,
                thread.access_mode.as_db(),
                thread.reasoning_effort.as_api_value(),
                thread.worktree_path,
                thread.worktree_branch,
                thread.pinned as i32,
                thread.created_at.to_rfc3339(),
                thread.updated_at.to_rfc3339(),
            ],
        )
        .map_err(|e| format!("upsert thread: {e}"))?;
        Ok(())
    }

    pub fn delete_thread(&self, thread_id: &str) -> Result<(), String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "store mutex poisoned".to_string())?;
        conn.execute("DELETE FROM threads WHERE id = ?1", params![thread_id])
            .map_err(|e| format!("delete thread: {e}"))?;
        Ok(())
    }

    pub fn list_threads(&self) -> Result<Vec<Thread>, String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "store mutex poisoned".to_string())?;
        let mut stmt = conn
            .prepare(
                r#"
                SELECT id, project_id, title, provider_id, model_id,
                       access_mode, reasoning_effort, worktree_path, worktree_branch,
                       pinned, created_at, updated_at
                FROM threads
                ORDER BY pinned DESC, updated_at DESC
                "#,
            )
            .map_err(|e| format!("list threads prepare: {e}"))?;
        let rows = stmt
            .query_map([], |row| {
                let access: String = row.get(5)?;
                let effort: String = row.get(6)?;
                let created: String = row.get(10)?;
                let updated: String = row.get(11)?;
                Ok(Thread {
                    id: row.get(0)?,
                    project_id: row.get(1)?,
                    title: row.get(2)?,
                    provider_id: row.get(3)?,
                    model_id: row.get(4)?,
                    access_mode: AccessMode::from_db(&access),
                    reasoning_effort: ReasoningEffort::from_db(&effort),
                    worktree_path: row.get(7)?,
                    worktree_branch: row.get(8)?,
                    pinned: row.get::<_, i32>(9)? != 0,
                    created_at: parse_ts(&created),
                    updated_at: parse_ts(&updated),
                })
            })
            .map_err(|e| format!("list threads query: {e}"))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("list threads row: {e}"))
    }

    pub fn append_message(&self, msg: &ChatMessage) -> Result<(), String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "store mutex poisoned".to_string())?;
        let next_seq: i64 = conn
            .query_row(
                "SELECT COALESCE(MAX(seq), 0) + 1 FROM messages WHERE thread_id = ?1",
                params![msg.thread_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| format!("next seq: {e}"))?
            .unwrap_or(1);
        let tools_json =
            serde_json::to_string(&msg.tool_calls).unwrap_or_else(|_| "[]".to_string());
        conn.execute(
            r#"
            INSERT INTO messages (
                id, thread_id, seq, role, content, reasoning,
                tool_calls_json, tool_call_id, elapsed_ms, created_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
            "#,
            params![
                msg.id,
                msg.thread_id,
                next_seq,
                msg.role.as_db(),
                msg.content,
                msg.reasoning,
                tools_json,
                msg.tool_call_id,
                msg.elapsed_ms.map(|v| v as i64),
                msg.created_at.to_rfc3339(),
            ],
        )
        .map_err(|e| format!("append message: {e}"))?;
        conn.execute(
            "UPDATE threads SET updated_at = ?2 WHERE id = ?1",
            params![msg.thread_id, Utc::now().to_rfc3339()],
        )
        .ok();
        Ok(())
    }

    pub fn load_messages(&self, thread_id: &str) -> Result<Vec<ChatMessage>, String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "store mutex poisoned".to_string())?;
        let mut stmt = conn
            .prepare(
                r#"
                SELECT id, thread_id, role, content, reasoning,
                       tool_calls_json, tool_call_id, elapsed_ms, created_at
                FROM messages
                WHERE thread_id = ?1
                ORDER BY seq ASC
                "#,
            )
            .map_err(|e| format!("load messages prepare: {e}"))?;
        let rows = stmt
            .query_map(params![thread_id], |row| {
                let role_s: String = row.get(2)?;
                let tools_s: String = row.get(5)?;
                let tool_calls: Vec<ToolCallRecord> =
                    serde_json::from_str(&tools_s).unwrap_or_default();
                let elapsed: Option<i64> = row.get(7)?;
                let created: String = row.get(8)?;
                Ok(ChatMessage {
                    id: row.get(0)?,
                    thread_id: row.get(1)?,
                    role: MessageRole::from_db(&role_s),
                    content: row.get(3)?,
                    reasoning: row.get(4)?,
                    tool_calls,
                    tool_call_id: row.get(6)?,
                    elapsed_ms: elapsed.map(|v| v.max(0) as u64),
                    created_at: parse_ts(&created),
                })
            })
            .map_err(|e| format!("load messages query: {e}"))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("load messages row: {e}"))
    }

    pub fn record_file_change(&self, change: &FileChange) -> Result<(), String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "store mutex poisoned".to_string())?;
        let status = match change.status {
            ChangeStatus::PendingReview => "pending",
            ChangeStatus::Kept => "kept",
            ChangeStatus::Reverted => "reverted",
        };
        conn.execute(
            r#"
            INSERT INTO file_changes (
                id, thread_id, file_path, old_content, new_content,
                unified_diff, additions, deletions, status, created_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
            "#,
            params![
                change.id,
                change.thread_id,
                change.file_path,
                change.old_content,
                change.new_content,
                change.unified_diff,
                change.stats.additions as i64,
                change.stats.deletions as i64,
                status,
                change.created_at.to_rfc3339(),
            ],
        )
        .map_err(|e| format!("record file change: {e}"))?;
        Ok(())
    }

    pub fn list_file_changes(&self, thread_id: &str) -> Result<Vec<FileChange>, String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "store mutex poisoned".to_string())?;
        let mut stmt = conn
            .prepare(
                r#"
                SELECT id, thread_id, file_path, old_content, new_content,
                       unified_diff, additions, deletions, status, created_at
                FROM file_changes
                WHERE thread_id = ?1
                ORDER BY created_at DESC
                "#,
            )
            .map_err(|e| format!("list changes prepare: {e}"))?;
        let rows = stmt
            .query_map(params![thread_id], |row| {
                let status_s: String = row.get(8)?;
                let status = match status_s.as_str() {
                    "kept" => ChangeStatus::Kept,
                    "reverted" => ChangeStatus::Reverted,
                    _ => ChangeStatus::PendingReview,
                };
                let ts: String = row.get(9)?;
                Ok(FileChange {
                    id: row.get(0)?,
                    thread_id: row.get(1)?,
                    file_path: row.get(2)?,
                    old_content: row.get(3)?,
                    new_content: row.get(4)?,
                    unified_diff: row.get(5)?,
                    stats: DiffStats {
                        additions: row.get::<_, i64>(6)?.max(0) as usize,
                        deletions: row.get::<_, i64>(7)?.max(0) as usize,
                    },
                    status,
                    created_at: parse_ts(&ts),
                })
            })
            .map_err(|e| format!("list changes query: {e}"))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("list changes row: {e}"))
    }

    pub fn update_file_change_status(
        &self,
        change_id: &str,
        status: ChangeStatus,
    ) -> Result<(), String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "store mutex poisoned".to_string())?;
        let s = match status {
            ChangeStatus::PendingReview => "pending",
            ChangeStatus::Kept => "kept",
            ChangeStatus::Reverted => "reverted",
        };
        conn.execute(
            "UPDATE file_changes SET status = ?2 WHERE id = ?1",
            params![change_id, s],
        )
        .map_err(|e| format!("update change status: {e}"))?;
        Ok(())
    }
}

fn parse_ts(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s)
        .map(|d| d.with_timezone(&Utc))
        .unwrap_or_else(|_| Utc::now())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn persists_projects_threads_and_messages() {
        let store = Store::open_in_memory().unwrap();
        let proj = Project::new("demo", "/tmp/demo", true);
        store.upsert_project(&proj).unwrap();
        assert_eq!(store.list_projects().unwrap().len(), 1);

        let thread = Thread::new(
            Some(proj.id.clone()),
            "Fix bug",
            "openai",
            "gpt-4.1",
            AccessMode::AskFirst,
            ReasoningEffort::Medium,
        );
        store.upsert_thread(&thread).unwrap();
        assert_eq!(store.list_threads().unwrap().len(), 1);

        store
            .append_message(&ChatMessage::user(&thread.id, "Hello"))
            .unwrap();
        store
            .append_message(&ChatMessage::assistant(&thread.id, "Hi!"))
            .unwrap();
        let msgs = store.load_messages(&thread.id).unwrap();
        assert_eq!(msgs.len(), 2);
        assert_eq!(msgs[0].content, "Hello");
        assert_eq!(msgs[1].content, "Hi!");

        store.delete_thread(&thread.id).unwrap();
        assert!(store.list_threads().unwrap().is_empty());
        assert!(store.load_messages(&thread.id).unwrap().is_empty());
    }
}
