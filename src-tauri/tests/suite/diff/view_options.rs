use std::fmt::Write as _;
use trunk_git::diff::DiffRequestOptions;

use crate::common::context::TestContext;

#[test]
fn diff_unstaged_respects_context_lines() {
    let content: String = (1..=20).fold(String::new(), |mut out, i| {
        let _ = writeln!(out, "line {i}");
        out
    });
    let ctx = TestContext::builder()
        .with_file("big.txt", &content)
        .with_commit("Initial commit")
        .build();

    let modified: String = (1..=20)
        .map(|i| {
            if i == 10 {
                "changed line 10\n".to_string()
            } else {
                format!("line {i}\n")
            }
        })
        .collect();
    std::fs::write(ctx.repo_path().join("big.txt"), &modified).unwrap();

    let opts_1 = DiffRequestOptions {
        context_lines: 1,
        ..Default::default()
    };
    let result_1 = ctx.diff_unstaged_with_options("big.txt", &opts_1).unwrap();
    let lines_1: usize = result_1[0].hunks.iter().map(|h| h.lines.len()).sum();

    let opts_5 = DiffRequestOptions {
        context_lines: 5,
        ..Default::default()
    };
    let result_5 = ctx.diff_unstaged_with_options("big.txt", &opts_5).unwrap();
    let lines_5: usize = result_5[0].hunks.iter().map(|h| h.lines.len()).sum();

    assert!(
        lines_5 > lines_1,
        "context_lines=5 should produce more lines than context_lines=1: got {lines_5} vs {lines_1}"
    );
}

#[test]
fn diff_unstaged_ignores_whitespace_when_enabled() {
    let ctx = TestContext::builder()
        .with_file("ws.txt", "hello world\n")
        .with_commit("Initial commit")
        .build();

    // Only change whitespace (add extra spaces)
    std::fs::write(ctx.repo_path().join("ws.txt"), "hello  world  \n").unwrap();

    // Without whitespace ignore -- should show changes
    let opts_normal = DiffRequestOptions::default();
    let result_normal = ctx
        .diff_unstaged_with_options("ws.txt", &opts_normal)
        .unwrap();
    assert!(
        !result_normal.is_empty(),
        "expected diff without whitespace ignore"
    );
    let has_changes = result_normal[0].hunks.iter().any(|h| !h.lines.is_empty());
    assert!(has_changes, "expected changes in normal diff");

    // With whitespace ignore -- should show no meaningful changes
    let opts_ignore = DiffRequestOptions {
        ignore_whitespace: true,
        ..Default::default()
    };
    let result_ignore = ctx
        .diff_unstaged_with_options("ws.txt", &opts_ignore)
        .unwrap();
    // When ignoring whitespace changes, git2 produces empty hunks or no hunks
    let ignore_lines: usize = result_ignore
        .iter()
        .flat_map(|fd| fd.hunks.iter())
        .flat_map(|h| h.lines.iter())
        .filter(|l| {
            matches!(
                l.origin,
                trunk_lib::file_diff::DiffOrigin::Add | trunk_lib::file_diff::DiffOrigin::Delete
            )
        })
        .count();
    assert_eq!(
        ignore_lines, 0,
        "expected no add/delete lines when ignoring whitespace"
    );
}

#[test]
fn diff_unstaged_ignores_indentation_whitespace() {
    // Create a file with unindented content
    let ctx = TestContext::builder()
        .with_file("indent.rs", "fn main() {\nreturn 0;\n}\n")
        .with_commit("Initial commit")
        .build();

    // Modify to indent the body (add 4-space indentation)
    std::fs::write(
        ctx.repo_path().join("indent.rs"),
        "fn main() {\n    return 0;\n}\n",
    )
    .unwrap();

    // With ignore_whitespace: true -- indentation-only change should be invisible
    let opts_ignore = DiffRequestOptions {
        ignore_whitespace: true,
        ..Default::default()
    };
    let result_ignore = ctx
        .diff_unstaged_with_options("indent.rs", &opts_ignore)
        .unwrap();
    let ignore_add_del: usize = result_ignore
        .iter()
        .flat_map(|fd| fd.hunks.iter())
        .flat_map(|h| h.lines.iter())
        .filter(|l| {
            matches!(
                l.origin,
                trunk_lib::file_diff::DiffOrigin::Add | trunk_lib::file_diff::DiffOrigin::Delete
            )
        })
        .count();
    assert_eq!(
        ignore_add_del, 0,
        "expected no add/delete lines when ignoring indentation-only whitespace change, got {ignore_add_del}"
    );

    // Without ignore_whitespace (default) -- indentation change should be visible
    let opts_normal = DiffRequestOptions::default();
    let result_normal = ctx
        .diff_unstaged_with_options("indent.rs", &opts_normal)
        .unwrap();
    let normal_add_del: usize = result_normal
        .iter()
        .flat_map(|fd| fd.hunks.iter())
        .flat_map(|h| h.lines.iter())
        .filter(|l| {
            matches!(
                l.origin,
                trunk_lib::file_diff::DiffOrigin::Add | trunk_lib::file_diff::DiffOrigin::Delete
            )
        })
        .count();
    assert!(
        normal_add_del > 0,
        "expected add/delete lines in normal diff for indentation change, got 0"
    );
}

#[test]
fn diff_unstaged_show_full_file_returns_all_lines() {
    let content: String = (1..=50).fold(String::new(), |mut out, i| {
        let _ = writeln!(out, "line {i}");
        out
    });
    let ctx = TestContext::builder()
        .with_file("full.txt", &content)
        .with_commit("Initial commit")
        .build();

    let modified: String = (1..=50)
        .map(|i| {
            if i == 25 {
                "changed line 25\n".to_string()
            } else {
                format!("line {i}\n")
            }
        })
        .collect();
    std::fs::write(ctx.repo_path().join("full.txt"), &modified).unwrap();

    let opts = DiffRequestOptions {
        show_full_file: true,
        ..Default::default()
    };
    let result = ctx.diff_unstaged_with_options("full.txt", &opts).unwrap();
    let total_lines: usize = result[0].hunks.iter().map(|h| h.lines.len()).sum();

    // Full file should have at least 50 lines (50 original context + 1 delete + 1 add = ~52)
    assert!(
        total_lines >= 50,
        "show_full_file should return all lines, got {total_lines}"
    );
}

#[test]
fn diff_commit_respects_context_lines() {
    let content: String = (1..=20).fold(String::new(), |mut out, i| {
        let _ = writeln!(out, "line {i}");
        out
    });
    let modified: String = (1..=20)
        .map(|i| {
            if i == 10 {
                "changed line 10\n".to_string()
            } else {
                format!("line {i}\n")
            }
        })
        .collect();

    let ctx = TestContext::builder()
        .with_file("big.txt", &content)
        .with_commit("Initial commit")
        .with_file("big.txt", &modified)
        .with_commit("Modify line 10")
        .build();

    let repo = ctx.repo();
    let head_oid = repo.head().unwrap().target().unwrap().to_string();
    drop(repo);

    let opts_1 = DiffRequestOptions {
        context_lines: 1,
        ..Default::default()
    };
    let result_1 = ctx
        .diff_commit_file_with_options(&head_oid, "big.txt", &opts_1)
        .unwrap();
    let lines_1: usize = result_1[0].hunks.iter().map(|h| h.lines.len()).sum();

    let opts_5 = DiffRequestOptions {
        context_lines: 5,
        ..Default::default()
    };
    let result_5 = ctx
        .diff_commit_file_with_options(&head_oid, "big.txt", &opts_5)
        .unwrap();
    let lines_5: usize = result_5[0].hunks.iter().map(|h| h.lines.len()).sum();

    assert!(
        lines_5 > lines_1,
        "context_lines=5 should produce more lines than context_lines=1 for commit diff: got {lines_5} vs {lines_1}"
    );
}
