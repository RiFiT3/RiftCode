use std::path::{Path, PathBuf};
use std::process::Command;

/// Check whether `dir` is inside a Git working tree.
pub fn is_git_repo(dir: &Path) -> bool {
    Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["rev-parse", "--is-inside-work-tree"])
        .output()
        .map(|o| o.status.success() && String::from_utf8_lossy(&o.stdout).trim() == "true")
        .unwrap_or(false)
}

/// Return current branch name (including unborn branches), or short HEAD hash when detached.
pub fn current_branch(dir: &Path) -> Option<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["rev-parse", "--abbrev-ref", "HEAD"])
        .output()
        .ok();
    if let Some(o) = out
        && o.status.success()
    {
        let name = String::from_utf8_lossy(&o.stdout).trim().to_string();
        if !name.is_empty() {
            return Some(name);
        }
    }
    let sym = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["symbolic-ref", "--short", "HEAD"])
        .output()
        .ok()?;
    if !sym.status.success() {
        return None;
    }
    let name = String::from_utf8_lossy(&sym.stdout).trim().to_string();
    if name.is_empty() { None } else { Some(name) }
}

/// Return porcelain git status summary (modified/untracked files).
pub fn status_short(dir: &Path) -> Result<String, String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["status", "--short"])
        .output()
        .map_err(|e| format!("failed to run git status: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Return full git diff for working tree against HEAD (or staged + unstaged).
pub fn working_diff(dir: &Path) -> Result<String, String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["diff", "HEAD"])
        .output()
        .map_err(|e| format!("failed to run git diff: {e}"))?;
    if !out.status.success() {
        let fallback = Command::new("git")
            .arg("-C")
            .arg(dir)
            .arg("diff")
            .output()
            .map_err(|e| format!("failed to run git diff fallback: {e}"))?;
        return Ok(String::from_utf8_lossy(&fallback.stdout).to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

/// Create an isolated Git worktree for a thread so parallel agents never clobber each other.
/// Returns `(worktree_path, branch_name)`.
pub fn create_worktree(repo_dir: &Path, label: &str) -> Result<(PathBuf, String), String> {
    let slug: String = label
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect::<String>()
        .trim_matches('-')
        .chars()
        .take(32)
        .collect();
    let short_id = &uuid::Uuid::new_v4().simple().to_string()[..6];
    let branch = format!(
        "rift/{}-{}",
        if slug.is_empty() { "task" } else { &slug },
        short_id
    );

    let parent = repo_dir.parent().unwrap_or(repo_dir);
    let repo_name = repo_dir
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("repo");
    let wt_dir = parent.join(format!(".{repo_name}-worktrees")).join(format!(
        "{}-{short_id}",
        if slug.is_empty() { "task" } else { &slug }
    ));

    if let Some(wt_parent) = wt_dir.parent() {
        std::fs::create_dir_all(wt_parent)
            .map_err(|e| format!("create worktree root failed: {e}"))?;
    }

    let out = Command::new("git")
        .arg("-C")
        .arg(repo_dir)
        .args(["worktree", "add", "-b", &branch])
        .arg(&wt_dir)
        .output()
        .map_err(|e| format!("failed to spawn git worktree add: {e}"))?;

    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }

    Ok((wt_dir, branch))
}

/// Remove a previously created Git worktree.
pub fn remove_worktree(repo_dir: &Path, worktree_path: &Path) -> Result<(), String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(repo_dir)
        .args(["worktree", "remove", "--force"])
        .arg(worktree_path)
        .output()
        .map_err(|e| format!("failed to run git worktree remove: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(())
}

/// Create a non-destructive snapshot ref using `git stash create` (does not alter working tree).
pub fn create_checkpoint(dir: &Path) -> Option<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["stash", "create"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let hash = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if hash.is_empty() { None } else { Some(hash) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_git_repo_and_creates_worktree() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("demo");
        std::fs::create_dir_all(&dir).unwrap();
        assert!(!is_git_repo(&dir));

        let init = Command::new("git")
            .args(["init", "-b", "main"])
            .current_dir(&dir)
            .output()
            .unwrap();
        assert!(init.status.success());

        Command::new("git")
            .args(["config", "user.email", "test@example.com"])
            .current_dir(&dir)
            .output()
            .unwrap();
        Command::new("git")
            .args(["config", "user.name", "Test"])
            .current_dir(&dir)
            .output()
            .unwrap();

        std::fs::write(dir.join("README.md"), "hello\n").unwrap();
        Command::new("git")
            .args(["add", "."])
            .current_dir(&dir)
            .output()
            .unwrap();
        Command::new("git")
            .args(["commit", "-m", "init"])
            .current_dir(&dir)
            .output()
            .unwrap();

        assert!(is_git_repo(&dir));
        assert_eq!(current_branch(&dir).as_deref(), Some("main"));

        let (wt, branch) = create_worktree(&dir, "Fix Auth Bug").unwrap();
        assert!(wt.exists());
        assert!(branch.starts_with("rift/fix-auth-bug-"));
        remove_worktree(&dir, &wt).unwrap();
        assert!(!wt.exists());
    }
}
