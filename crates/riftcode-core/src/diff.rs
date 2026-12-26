use similar::{ChangeTag, TextDiff};

use crate::types::DiffStats;

/// Compute a unified diff string and line stats between old and new text.
pub fn unified_diff(path: &str, old: &str, new: &str) -> (String, DiffStats) {
    let diff = TextDiff::from_lines(old, new);
    let mut additions = 0usize;
    let mut deletions = 0usize;

    for change in diff.iter_all_changes() {
        match change.tag() {
            ChangeTag::Insert => additions += 1,
            ChangeTag::Delete => deletions += 1,
            ChangeTag::Equal => {}
        }
    }

    let formatted = diff
        .unified_diff()
        .context_radius(3)
        .header(&format!("a/{path}"), &format!("b/{path}"))
        .to_string();

    (
        formatted,
        DiffStats {
            additions,
            deletions,
        },
    )
}

/// Classified line of a unified diff for native colored rendering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiffLineKind {
    FileHeader,
    HunkHeader,
    Context,
    Added,
    Removed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffLine {
    pub kind: DiffLineKind,
    pub text: String,
}

/// Parse a unified diff into typed lines without ANSI escape codes.
pub fn parse_unified_diff(diff: &str) -> Vec<DiffLine> {
    diff.lines()
        .map(|line| {
            let kind = if line.starts_with("+++")
                || line.starts_with("---")
                || line.starts_with("diff ")
            {
                DiffLineKind::FileHeader
            } else if line.starts_with("@@") {
                DiffLineKind::HunkHeader
            } else if line.starts_with('+') {
                DiffLineKind::Added
            } else if line.starts_with('-') {
                DiffLineKind::Removed
            } else {
                DiffLineKind::Context
            };
            DiffLine {
                kind,
                text: line.to_string(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_diff_and_stats() {
        let old = "fn main() {\n    println!(\"old\");\n}\n";
        let new = "fn main() {\n    println!(\"new\");\n    println!(\"extra\");\n}\n";
        let (text, stats) = unified_diff("src/main.rs", old, new);
        assert_eq!(stats.additions, 2);
        assert_eq!(stats.deletions, 1);
        assert!(text.contains("--- a/src/main.rs"));
        assert!(text.contains("+++ b/src/main.rs"));
        let parsed = parse_unified_diff(&text);
        assert!(parsed.iter().any(|l| l.kind == DiffLineKind::Added));
        assert!(parsed.iter().any(|l| l.kind == DiffLineKind::Removed));
        assert!(parsed.iter().any(|l| l.kind == DiffLineKind::HunkHeader));
    }
}
