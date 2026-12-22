mod common;

use common::context::TestContext;
use std::fmt::Write as _;
use trunk_git::diff::DiffRequestOptions;
use trunk_lib::types::LinePairing;
use trunk_lib::types::{DiffOrigin, DiffStatus};

// -- diff_unstaged tests --

#[test]
fn modified_tracked_file_produces_unstaged_hunks() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    std::fs::write(
        ctx.repo_path().join("README.md"),
        "modified content for diff",
    )
    .unwrap();

    let file_diffs = ctx
        .diff_unstaged("README.md")
        .expect("diff_unstaged failed");
    assert!(!file_diffs.is_empty(), "expected non-empty file_diffs");

    let fd = &file_diffs[0];
    assert!(!fd.is_binary, "expected is_binary == false");
    assert!(!fd.hunks.is_empty(), "expected non-empty hunks");
}

#[test]
fn an_unstaged_path_with_a_nul_is_refused() {
    let ctx = TestContext::new_empty();

    let result = ctx.diff_unstaged("prefix\0suffix");

    assert_eq!(result.unwrap_err().code, "invalid_path");
}

#[test]
fn clean_file_produces_empty_unstaged_diff() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    let file_diffs = ctx
        .diff_unstaged("README.md")
        .expect("diff_unstaged failed");
    assert!(
        file_diffs.is_empty(),
        "expected empty file_diffs for clean file"
    );
}

#[test]
fn untracked_file_shows_content_in_unstaged_diff() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    std::fs::write(
        ctx.repo_path().join("new_file.txt"),
        "line1\nline2\nline3\n",
    )
    .unwrap();

    let file_diffs = ctx
        .diff_unstaged("new_file.txt")
        .expect("diff_unstaged failed");
    assert!(
        !file_diffs.is_empty(),
        "expected non-empty file_diffs for untracked file"
    );

    let fd = &file_diffs[0];
    assert_eq!(fd.path, "new_file.txt");
    assert!(
        !fd.hunks.is_empty(),
        "expected hunks with content for untracked file"
    );
    assert!(
        !fd.hunks[0].lines.is_empty(),
        "expected lines in hunk for untracked file"
    );
}

#[test]
fn untracked_file_in_subdirectory_shows_in_unstaged_diff() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    std::fs::create_dir_all(ctx.repo_path().join("docs")).unwrap();
    std::fs::write(ctx.repo_path().join("docs/notes.md"), "hello\nworld\n").unwrap();

    let file_diffs = ctx
        .diff_unstaged("docs/notes.md")
        .expect("diff_unstaged failed");
    assert!(
        !file_diffs.is_empty(),
        "expected non-empty file_diffs for untracked file in subdir"
    );

    let fd = &file_diffs[0];
    assert_eq!(fd.path, "docs/notes.md");
    assert!(!fd.hunks.is_empty(), "expected hunks with content");
    assert!(!fd.hunks[0].lines.is_empty(), "expected lines in hunk");
}

// -- diff_staged tests --

#[test]
fn staged_modification_produces_staged_hunks() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    std::fs::write(ctx.repo_path().join("README.md"), "staged content for diff").unwrap();
    {
        let repo = ctx.repo();
        let mut index = repo.index().unwrap();
        index.add_path(std::path::Path::new("README.md")).unwrap();
        index.write().unwrap();
    }

    let file_diffs = ctx.diff_staged("README.md").expect("diff_staged failed");
    assert!(!file_diffs.is_empty(), "expected non-empty file_diffs");

    let fd = &file_diffs[0];
    assert!(!fd.hunks.is_empty(), "expected non-empty hunks");
}

#[test]
fn staged_file_on_unborn_head_produces_diff() {
    let ctx = TestContext::new_empty();

    std::fs::write(ctx.repo_path().join("new_file.txt"), "brand new content").unwrap();
    {
        let repo = ctx.repo();
        let mut index = repo.index().unwrap();
        index
            .add_path(std::path::Path::new("new_file.txt"))
            .unwrap();
        index.write().unwrap();
    }

    let file_diffs = ctx.diff_staged("new_file.txt").expect("diff_staged failed");
    assert!(
        !file_diffs.is_empty(),
        "expected non-empty file_diffs for unborn HEAD staged file"
    );
}

// -- commit diff tests --

#[test]
fn diff_commit_succeeds_for_head() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .with_file("README.md", "modified")
        .with_commit("Second commit")
        .build();

    let repo = ctx.repo();
    let head_oid = repo.head().unwrap().target().unwrap().to_string();
    drop(repo);

    let result = ctx.diff_commit_file(&head_oid, "README.md");
    assert!(result.is_ok(), "expected Ok, got: {result:?}");
}

#[test]
fn diff_commit_root_commit_shows_added_files() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    // Walk to find root commit (parent_count == 0)
    let repo = ctx.repo();
    let mut revwalk = repo.revwalk().unwrap();
    revwalk.push_head().unwrap();
    let root_oid = revwalk
        .filter_map(std::result::Result::ok)
        .find(|&id| repo.find_commit(id).is_ok_and(|c| c.parent_count() == 0))
        .expect("no root commit found");
    let root_oid_str = root_oid.to_string();
    drop(repo);

    let file_diffs = ctx
        .diff_commit_file(&root_oid_str, "README.md")
        .expect("diff_commit_file failed");
    assert!(
        !file_diffs.is_empty(),
        "expected non-empty file_diffs for root commit"
    );
}

// -- get_commit_detail tests --

#[test]
fn commit_detail_returns_metadata() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    let repo = ctx.repo();
    let head_oid = repo.head().unwrap().target().unwrap().to_string();
    drop(repo);

    let detail = ctx
        .get_commit_detail(&head_oid)
        .expect("get_commit_detail failed");
    assert_eq!(detail.oid.len(), 40, "expected 40-char oid");
    assert_eq!(detail.short_oid.len(), 7, "expected 7-char short_oid");
    assert!(!detail.summary.is_empty(), "expected non-empty summary");
    assert!(
        !detail.author_name.is_empty(),
        "expected non-empty author_name"
    );
}

#[test]
fn commit_detail_carries_the_message_as_written() {
    let written = "Fix the parser\nfor empty rows\n\n  It dropped them.\n";
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit(written)
        .build();
    let head_oid = ctx.resolve_ref("HEAD").unwrap();

    let detail = ctx.get_commit_detail(&head_oid).unwrap();

    assert_eq!(detail.message, written);
}

#[test]
fn commit_detail_includes_committer_fields() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    let repo = ctx.repo();
    let head_oid = repo.head().unwrap().target().unwrap().to_string();
    drop(repo);

    let detail = ctx
        .get_commit_detail(&head_oid)
        .expect("get_commit_detail failed");
    assert!(
        !detail.committer_name.is_empty(),
        "expected non-empty committer_name"
    );
    assert!(
        !detail.committer_email.is_empty(),
        "expected non-empty committer_email"
    );
    assert!(
        detail.committer_timestamp > 0,
        "expected committer_timestamp > 0"
    );
}

fn stash_a_staged_file(ctx: &TestContext) -> String {
    std::fs::write(ctx.repo_path().join("file.txt"), "hello").unwrap();
    {
        let repo = ctx.repo();
        let mut index = repo.index().unwrap();
        index.add_path(std::path::Path::new("file.txt")).unwrap();
        index.write().unwrap();
    }
    ctx.stash_save("my stash").unwrap();

    ctx.top_stash_oid()
}

#[test]
fn commit_detail_says_a_stash_is_a_stash() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();
    let stash = stash_a_staged_file(&ctx);

    let detail = ctx.get_commit_detail(&stash).unwrap();

    assert!(detail.is_stash);
}

#[test]
fn commit_detail_says_a_commit_a_stash_was_made_on_is_no_stash() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();
    let head_oid = ctx.resolve_ref("HEAD").unwrap();
    stash_a_staged_file(&ctx);

    let detail = ctx.get_commit_detail(&head_oid).unwrap();

    assert!(!detail.is_stash);
}

#[test]
fn reading_a_commit_detail_without_a_stash_writes_no_stash_log() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();
    let head_oid = ctx.resolve_ref("HEAD").unwrap();

    ctx.get_commit_detail(&head_oid).unwrap();

    assert!(!ctx.repo().path().join("logs/refs/stash").exists());
}

// -- DiffRequestOptions tests --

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
                trunk_lib::types::DiffOrigin::Add | trunk_lib::types::DiffOrigin::Delete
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
                trunk_lib::types::DiffOrigin::Add | trunk_lib::types::DiffOrigin::Delete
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
                trunk_lib::types::DiffOrigin::Add | trunk_lib::types::DiffOrigin::Delete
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
fn ambiguous_slider_lands_on_the_boundary_git_cli_picks() {
    // Duplicating the "a\n\nb" stanza lets the inserted run slide: Myers
    // alone emits +a +blank +b after the context "b" (old_start 3); git CLI's
    // default indent heuristic emits +b +a +blank before it (old_start 2).
    // Verified against `git diff --indent-heuristic` / `--no-indent-heuristic`.
    let ctx = TestContext::builder()
        .with_file("slider.txt", "1\n2\na\n\nb\n3\n4\n")
        .with_commit("Initial commit")
        .build();

    std::fs::write(
        ctx.repo_path().join("slider.txt"),
        "1\n2\na\n\nb\na\n\nb\n3\n4\n",
    )
    .unwrap();

    let file_diffs = ctx
        .diff_unstaged("slider.txt")
        .expect("diff_unstaged failed");
    let added: Vec<&str> = file_diffs[0]
        .hunks
        .iter()
        .flat_map(|h| h.lines.iter())
        .filter(|l| matches!(l.origin, trunk_lib::types::DiffOrigin::Add))
        .map(|l| l.content.trim_end_matches('\n'))
        .collect();

    assert_eq!(
        added,
        vec!["b", "a", ""],
        "expected the indent-heuristic placement git CLI chooses"
    );
}

#[test]
fn reflowed_paragraph_lines_carry_their_partner() {
    let old = "- On conflict, the more specific rule governs. The repo's own AGENTS.md or CLAUDE.md\n  wins over this skill. A language file wins over this core file. The doctrine holds\n  the reasons at principle level and wins where this skill seems to differ from it.\n";
    let new = "- On conflict, the more specific rule governs. A language file wins over this core\n  file. The doctrine holds the reasons at principle level and wins where this skill\n  seems to differ from it.\n";
    let ctx = TestContext::builder()
        .with_file("core.md", old)
        .with_commit("Initial commit")
        .build();

    std::fs::write(ctx.repo_path().join("core.md"), new).unwrap();

    let file_diffs = ctx.diff_unstaged_enriched("core.md").expect("diff failed");
    let pairings: Vec<_> = file_diffs[0].hunks[0]
        .lines
        .iter()
        .filter(|l| !matches!(l.origin, trunk_lib::types::DiffOrigin::Context))
        .map(|l| l.pairing)
        .collect();

    assert_eq!(
        pairings,
        vec![
            LinePairing::Partner { line: 3 },
            LinePairing::Partner { line: 4 },
            LinePairing::Partner { line: 5 },
            LinePairing::Partner { line: 0 },
            LinePairing::Partner { line: 1 },
            LinePairing::Partner { line: 2 },
        ],
        "each reflowed line names its homologous counterpart"
    );
}

#[test]
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn word_span_basic_pair() {
    let ctx = TestContext::builder()
        .with_file("greet.txt", "hello world\n")
        .with_commit("Initial commit")
        .build();

    std::fs::write(ctx.repo_path().join("greet.txt"), "hello mars\n").unwrap();

    let file_diffs = ctx
        .diff_unstaged_enriched("greet.txt")
        .expect("diff failed");
    assert!(!file_diffs.is_empty(), "expected file diffs");
    let hunk = &file_diffs[0].hunks[0];

    // Find Delete and Add lines
    let del_line = hunk
        .lines
        .iter()
        .find(|l| matches!(l.origin, trunk_lib::types::DiffOrigin::Delete))
        .expect("expected a Delete line");
    let add_line = hunk
        .lines
        .iter()
        .find(|l| matches!(l.origin, trunk_lib::types::DiffOrigin::Add))
        .expect("expected an Add line");

    // Both should have non-empty spans (merged spans always cover content)
    assert!(
        !del_line.spans.is_empty(),
        "Delete line should have non-empty spans"
    );
    assert!(
        !add_line.spans.is_empty(),
        "Add line should have non-empty spans"
    );

    // At least one span on the Delete line should be emphasized (covering "world")
    assert!(
        del_line.spans.iter().any(|s| s.emphasized),
        "Delete line should have at least one emphasized span"
    );
    // At least one span on the Add line should be emphasized (covering "mars")
    assert!(
        add_line.spans.iter().any(|s| s.emphasized),
        "Add line should have at least one emphasized span"
    );

    // Verify the emphasized span on Delete covers "world" in content "hello world\n"
    let del_emph = del_line
        .spans
        .iter()
        .find(|s| s.emphasized)
        .expect("no emphasized span on Delete");
    let del_text = &del_line.content[del_emph.start as usize..del_emph.end as usize];
    assert!(
        del_text.contains("world"),
        "Delete emphasized span should cover 'world', got '{del_text}'"
    );

    // Verify the emphasized span on Add covers "mars" in content "hello mars\n"
    let add_emph = add_line
        .spans
        .iter()
        .find(|s| s.emphasized)
        .expect("no emphasized span on Add");
    let add_text = &add_line.content[add_emph.start as usize..add_emph.end as usize];
    assert!(
        add_text.contains("mars"),
        "Add emphasized span should cover 'mars', got '{add_text}'"
    );
}

#[test]
fn word_span_unpaired_add_has_no_emphasis() {
    let ctx = TestContext::builder()
        .with_file("lines.txt", "line1\n")
        .with_commit("Initial commit")
        .build();

    std::fs::write(ctx.repo_path().join("lines.txt"), "line1\nline2\nline3\n").unwrap();

    let file_diffs = ctx
        .diff_unstaged_enriched("lines.txt")
        .expect("diff failed");
    assert!(!file_diffs.is_empty(), "expected file diffs");
    let hunk = &file_diffs[0].hunks[0];

    // This should be pure Add lines (no Deletes since "line1" is unchanged).
    // All Add lines should have spans but none emphasized (no Delete to pair with).
    let add_lines: Vec<_> = hunk
        .lines
        .iter()
        .filter(|l| matches!(l.origin, trunk_lib::types::DiffOrigin::Add))
        .collect();
    assert!(!add_lines.is_empty(), "expected Add lines");

    for add_line in &add_lines {
        assert!(
            !add_line.spans.iter().any(|s| s.emphasized),
            "Unpaired Add line '{}' should have no emphasized spans",
            add_line.content.trim()
        );
    }
}

#[test]
fn word_span_long_line_skipped() {
    // Create a 600+ character line
    let long_line = "a".repeat(600) + "\n";
    let ctx = TestContext::builder()
        .with_file("long.txt", &long_line)
        .with_commit("Initial commit")
        .build();

    let modified = "b".repeat(600) + "\n";
    std::fs::write(ctx.repo_path().join("long.txt"), &modified).unwrap();

    let file_diffs = ctx.diff_unstaged_enriched("long.txt").expect("diff failed");
    assert!(!file_diffs.is_empty(), "expected file diffs");
    let hunk = &file_diffs[0].hunks[0];

    // Both Delete and Add lines should have spans but none emphasized (line > 500 chars)
    for line in &hunk.lines {
        if matches!(
            line.origin,
            trunk_lib::types::DiffOrigin::Delete | trunk_lib::types::DiffOrigin::Add
        ) {
            assert!(
                !line.spans.iter().any(|s| s.emphasized),
                "Line over 500 chars should have no emphasized spans, origin={:?}, len={}",
                line.origin,
                line.content.len()
            );
        }
    }
}

#[test]
fn word_span_dissimilar_skipped() {
    let ctx = TestContext::builder()
        .with_file("dissimilar.txt", "aaa bbb ccc\n")
        .with_commit("Initial commit")
        .build();

    std::fs::write(ctx.repo_path().join("dissimilar.txt"), "xxx yyy zzz\n").unwrap();

    let file_diffs = ctx
        .diff_unstaged_enriched("dissimilar.txt")
        .expect("diff failed");
    assert!(!file_diffs.is_empty(), "expected file diffs");
    let hunk = &file_diffs[0].hunks[0];

    // Completely different content -- emphasis would cover the whole line, so none survives
    for line in &hunk.lines {
        if matches!(
            line.origin,
            trunk_lib::types::DiffOrigin::Delete | trunk_lib::types::DiffOrigin::Add
        ) {
            assert!(
                !line.spans.iter().any(|s| s.emphasized),
                "Dissimilar lines should have no emphasized spans, origin={:?}",
                line.origin
            );
        }
    }
}

#[test]
fn word_span_context_lines_have_no_emphasis() {
    let content: String = (1..=10).fold(String::new(), |mut out, i| {
        let _ = writeln!(out, "line {i}");
        out
    });
    let ctx = TestContext::builder()
        .with_file("ctx.txt", &content)
        .with_commit("Initial commit")
        .build();

    let modified: String = (1..=10)
        .map(|i| {
            if i == 5 {
                "changed line 5\n".to_string()
            } else {
                format!("line {i}\n")
            }
        })
        .collect();
    std::fs::write(ctx.repo_path().join("ctx.txt"), &modified).unwrap();

    let file_diffs = ctx.diff_unstaged_enriched("ctx.txt").expect("diff failed");
    assert!(!file_diffs.is_empty(), "expected file diffs");
    let hunk = &file_diffs[0].hunks[0];

    let context_lines: Vec<_> = hunk
        .lines
        .iter()
        .filter(|l| matches!(l.origin, trunk_lib::types::DiffOrigin::Context))
        .collect();
    assert!(!context_lines.is_empty(), "expected Context lines");

    for ctx_line in &context_lines {
        assert!(
            !ctx_line.spans.iter().any(|s| s.emphasized),
            "Context line '{}' should have no emphasized spans",
            ctx_line.content.trim()
        );
    }
}

#[test]
fn word_span_covers_entire_content() {
    let ctx = TestContext::builder()
        .with_file("cover.txt", "olá velho mundo 🎉\n")
        .with_commit("Initial commit")
        .build();

    std::fs::write(ctx.repo_path().join("cover.txt"), "olá novo mundo 🎉\n").unwrap();

    let file_diffs = ctx
        .diff_unstaged_enriched("cover.txt")
        .expect("diff failed");
    assert!(!file_diffs.is_empty(), "expected file diffs");
    let hunk = &file_diffs[0].hunks[0];

    // All non-empty lines should have spans covering the entire content
    for line in &hunk.lines {
        if line.content.is_empty() {
            continue;
        }
        assert!(
            !line.spans.is_empty(),
            "Non-empty content should have spans"
        );
        assert_eq!(line.spans[0].start, 0, "First span should start at 0");
        let last_span = line.spans.last().unwrap();
        let utf16_len = line.content.encode_utf16().count();
        assert_eq!(
            last_span.end as usize,
            utf16_len,
            "Last span end ({}) should equal the content's UTF-16 unit count ({}) for line '{}'",
            last_span.end,
            utf16_len,
            line.content.trim()
        );
        // No gaps between spans
        for w in line.spans.windows(2) {
            assert_eq!(
                w[0].end, w[1].start,
                "Spans should be contiguous: span end {} != next start {}",
                w[0].end, w[1].start
            );
        }
    }
}

// -- Syntax highlighting tests --

#[test]
fn syntax_tokens_populated_for_rust_file() {
    let rust_content = "fn main() {\n    let x = 42;\n}\n";
    let ctx = TestContext::builder()
        .with_file("main.rs", rust_content)
        .with_commit("Initial commit")
        .build();

    // Modify to create a diff
    std::fs::write(
        ctx.repo_path().join("main.rs"),
        "fn main() {\n    let x = 99;\n}\n",
    )
    .unwrap();

    let file_diffs = ctx.diff_unstaged_enriched("main.rs").expect("diff failed");
    assert_ne!(file_diffs, [] as [trunk_lib::types::FileDiff; 0]);
    let hunk = &file_diffs[0].hunks[0];

    // At least some spans should have non-empty syntax_class for .rs files
    let has_syntax = hunk
        .lines
        .iter()
        .any(|line| line.spans.iter().any(|s| !s.syntax_class.is_empty()));
    assert!(has_syntax, "Rust file should have syntax-highlighted spans");
}

#[test]
fn an_unknown_extension_keeps_word_emphasis_without_syntax_colors() {
    let ctx = TestContext::builder()
        .with_file("data.xyz123", "some content\n")
        .with_commit("Initial commit")
        .build();

    std::fs::write(ctx.repo_path().join("data.xyz123"), "different content\n").unwrap();

    let files = ctx.diff_unstaged("data.xyz123").unwrap();

    let lines = &files[0].hunks[0].lines;
    let emphasized: Vec<_> = lines
        .iter()
        .flat_map(|line| &line.spans)
        .filter(|span| span.emphasized)
        .map(|span| (span.start, span.end))
        .collect();
    assert_eq!(emphasized, [(0, 4), (0, 9)]);
    assert!(
        lines
            .iter()
            .flat_map(|line| &line.spans)
            .all(|span| span.syntax_class.is_empty())
    );
}

#[test]
fn merged_spans_cover_entire_content() {
    let ctx = TestContext::builder()
        .with_file("test.rs", "let x = 1;\n")
        .with_commit("Initial commit")
        .build();

    std::fs::write(ctx.repo_path().join("test.rs"), "let y = 2;\n").unwrap();

    let file_diffs = ctx.diff_unstaged_enriched("test.rs").expect("diff failed");
    assert_ne!(file_diffs, [] as [trunk_lib::types::FileDiff; 0]);

    for hunk in &file_diffs[0].hunks {
        for line in &hunk.lines {
            if line.content.is_empty() {
                continue;
            }
            assert!(
                !line.spans.is_empty(),
                "Non-empty content should have spans"
            );
            // First span starts at 0
            assert_eq!(line.spans[0].start, 0, "First span should start at 0");
            // Last span ends at content.len()
            let last = line.spans.last().unwrap();
            assert_eq!(
                last.end as usize,
                line.content.len(),
                "Last span end ({}) should equal content len ({})",
                last.end,
                line.content.len()
            );
            // No gaps between spans
            for w in line.spans.windows(2) {
                assert_eq!(
                    w[0].end, w[1].start,
                    "Spans should be contiguous: span end {} != next start {}",
                    w[0].end, w[1].start
                );
            }
        }
    }
}

#[test]
fn syntax_and_word_diff_coexist() {
    let ctx = TestContext::builder()
        .with_file("combo.rs", "let x = 1;\n")
        .with_commit("Initial commit")
        .build();

    std::fs::write(ctx.repo_path().join("combo.rs"), "let x = 99;\n").unwrap();

    let file_diffs = ctx.diff_unstaged_enriched("combo.rs").expect("diff failed");
    assert_ne!(file_diffs, [] as [trunk_lib::types::FileDiff; 0]);
    let hunk = &file_diffs[0].hunks[0];

    // Find Add or Delete lines that should have both syntax highlighting and word emphasis
    let modified_lines: Vec<_> = hunk
        .lines
        .iter()
        .filter(|l| {
            matches!(
                l.origin,
                trunk_lib::types::DiffOrigin::Add | trunk_lib::types::DiffOrigin::Delete
            )
        })
        .collect();
    assert_ne!(modified_lines, [] as [&trunk_lib::types::DiffLine; 0]);

    for line in &modified_lines {
        // Should have some spans with syntax_class (syntax highlighting)
        let has_syntax = line.spans.iter().any(|s| !s.syntax_class.is_empty());
        assert!(has_syntax, "Modified .rs line should have syntax spans");

        // Should have some spans with emphasized=true (word diff)
        let has_emphasis = line.spans.iter().any(|s| s.emphasized);
        assert!(
            has_emphasis,
            "Modified line should have emphasized spans from word diff"
        );
    }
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

// F1 end-to-end: the default 3-line context window puts the hunk's first
// (context) line on the closing `";` of a string that opened one line
// earlier, off-screen. A fresh per-hunk highlighter (the diagnosed defect)
// misreads that line as top-level code and flips into "inside a string" for
// everything after; seeded from the real file content it resolves correctly.
#[test]
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn commit_diff_highlights_a_hunk_starting_mid_string_from_real_file_content() {
    let before = concat!(
        "fn build_sql() -> String {\n", // 1
        "    let a = 1;\n",             // 2
        "    let sql = \"SELECT *\n",   // 3 - string opens
        "FROM t WHERE x = 1\";\n",      // 4 - string closes
        "    let mut stmt = sql;\n",    // 5
        "    let unused = 0;\n",        // 6
        "    stmt\n",                   // 7 - edited below
        "}\n",                          // 8
    );
    let after = before.replace("    stmt\n", "    stmt.clone()\n");

    let ctx = TestContext::builder()
        .with_file("sql.rs", before)
        .with_commit("Initial commit")
        .with_file("sql.rs", &after)
        .with_commit("Use stmt.clone()")
        .build();

    let repo = ctx.repo();
    let head_oid = repo.head().unwrap().target().unwrap().to_string();
    drop(repo);

    let file_diffs = ctx
        .diff_commit_file(&head_oid, "sql.rs")
        .expect("diff_commit_file failed");
    assert!(!file_diffs.is_empty(), "expected file diffs");
    let hunk = &file_diffs[0].hunks[0];

    let first_line = &hunk.lines[0];
    assert_eq!(
        first_line.content.trim_end(),
        "FROM t WHERE x = 1\";",
        "hunk should start on the string's closing line, got {:?}",
        first_line.content
    );
    assert!(
        first_line
            .spans
            .iter()
            .any(|s| s.syntax_class == "syn-string"),
        "hunk's first (context) line, inside the real string, should carry syn-string, got {:?}",
        first_line.spans
    );

    let let_line = hunk
        .lines
        .iter()
        .find(|l| l.content.contains("let mut stmt"))
        .expect("expected the 'let mut stmt' line in the hunk");
    assert!(
        let_line
            .spans
            .iter()
            .any(|s| s.syntax_class == "syn-keyword"),
        "line after the string closes should carry syn-keyword, got {:?}",
        let_line.spans
    );
}

#[test]
fn unstaged_diff_highlights_a_hunk_starting_mid_string_via_workdir_read() {
    let before = concat!(
        "fn build_sql() -> String {\n",
        "    let a = 1;\n",
        "    let sql = \"SELECT *\n",
        "FROM t WHERE x = 1\";\n",
        "    let mut stmt = sql;\n",
        "    let unused = 0;\n",
        "    stmt\n",
        "}\n",
    );
    let after = before.replace("    stmt\n", "    stmt.clone()\n");

    let ctx = TestContext::builder()
        .with_file("sql.rs", before)
        .with_commit("Initial commit")
        .build();

    std::fs::write(ctx.repo_path().join("sql.rs"), &after).unwrap();

    let file_diffs = ctx.diff_unstaged("sql.rs").expect("diff_unstaged failed");
    assert!(!file_diffs.is_empty(), "expected file diffs");
    let hunk = &file_diffs[0].hunks[0];

    let first_line = &hunk.lines[0];
    assert_eq!(
        first_line.content.trim_end(),
        "FROM t WHERE x = 1\";",
        "hunk should start on the string's closing line, got {:?}",
        first_line.content
    );
    assert!(
        first_line
            .spans
            .iter()
            .any(|s| s.syntax_class == "syn-string"),
        "hunk's first (context) line, inside the real string, should carry syn-string, got {:?}",
        first_line.spans
    );

    let let_line = hunk
        .lines
        .iter()
        .find(|l| l.content.contains("let mut stmt"))
        .expect("expected the 'let mut stmt' line in the hunk");
    assert!(
        let_line
            .spans
            .iter()
            .any(|s| s.syntax_class == "syn-keyword"),
        "line after the string closes should carry syn-keyword, got {:?}",
        let_line.spans
    );
}

// An untracked file has no old side (Delta::Untracked's old oid is zero) and
// a workdir-backed new side. Its Add lines should still highlight as real
// Rust code, proving the untracked path resolves new content from disk
// rather than skipping it because the OID looks like "no content".
#[test]
fn unstaged_diff_highlights_an_untracked_rust_file_with_no_old_side() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    std::fs::write(
        ctx.repo_path().join("new_mod.rs"),
        "fn helper() -> i32 {\n    let x = 1;\n    x\n}\n",
    )
    .unwrap();

    let file_diffs = ctx
        .diff_unstaged("new_mod.rs")
        .expect("diff_unstaged failed");
    assert!(!file_diffs.is_empty(), "expected file diffs");
    let hunk = &file_diffs[0].hunks[0];

    assert!(
        hunk.lines
            .iter()
            .all(|l| !matches!(l.origin, trunk_lib::types::DiffOrigin::Delete)),
        "an untracked file's diff should have no Delete lines"
    );

    let let_line = hunk
        .lines
        .iter()
        .find(|l| l.content.contains("let x"))
        .expect("expected the 'let x' line in the hunk");
    assert!(
        let_line
            .spans
            .iter()
            .any(|s| s.syntax_class == "syn-keyword"),
        "untracked Add line should highlight as real code, got {:?}",
        let_line.spans
    );
}

#[test]
fn highlights_worktree_lines_after_git_cleans_crlf() {
    let ctx = TestContext::builder()
        .with_file(".gitattributes", "*.rs text eol=crlf\n")
        .with_commit("Configure line endings")
        .build();
    std::fs::write(ctx.repo_path().join("src.rs"), "let x = 1;\r\n").unwrap();

    let diff = ctx.diff_unstaged("src.rs").unwrap();

    let line = &diff[0].hunks[0].lines[0];
    assert_eq!(line.content, "let x = 1;\n");
    assert!(
        line.spans
            .iter()
            .any(|span| span.syntax_class == "syn-keyword")
    );
}

#[test]
fn highlights_worktree_lines_after_git_cleans_an_expanded_id() {
    let ctx = TestContext::builder()
        .with_file(".gitattributes", "*.rs ident\n")
        .with_file("src.rs", "// $Id$\n\n\n\n\nlet x = 1;\n")
        .with_commit("Configure identifier expansion")
        .build();
    std::fs::write(
        ctx.repo_path().join("src.rs"),
        "// $Id: abc $\n\n\n\n\nlet x = 2;\n",
    )
    .unwrap();

    let diff = ctx.diff_unstaged("src.rs").unwrap();

    let line = diff[0].hunks[0].lines.last().unwrap();
    assert_eq!(line.content, "let x = 2;\n");
    assert!(
        line.spans
            .iter()
            .any(|span| span.syntax_class == "syn-keyword")
    );
}

#[test]
fn highlights_a_worktree_file_git_attributes_treat_as_text() {
    let ctx = TestContext::builder()
        .with_file(".gitattributes", "*.rs diff\n")
        .with_commit("Request text diffs")
        .build();
    std::fs::write(ctx.repo_path().join("src.rs"), "// \0\nlet x = 1;\n").unwrap();

    let diff = ctx.diff_unstaged("src.rs").unwrap();

    let line = &diff[0].hunks[0].lines[1];
    assert!(
        line.spans
            .iter()
            .any(|span| span.syntax_class == "syn-keyword")
    );
}

#[cfg(unix)]
#[test]
fn excludes_a_symlink_target_from_unstaged_highlighting() {
    let ctx = TestContext::new_empty();
    let target = ctx.data_dir().join("outside.rs");
    std::fs::write(&target, "fn outside() {}\n").unwrap();
    std::os::unix::fs::symlink(&target, ctx.repo_path().join("link.rs")).unwrap();

    let (diffs, sides) = trunk_lib::commands::diff::unstaged_diff_for_highlighting(
        ctx.path(),
        "link.rs",
        ctx.state_map(),
        &DiffRequestOptions::default(),
    )
    .unwrap();

    assert_eq!(diffs[0].hunks[0].lines[0].content, target.to_str().unwrap());
    assert_eq!(sides[0].new, None);
}

#[test]
fn diff_commit_file_error_carries_a_json_code_and_message() {
    let ctx = TestContext::new_empty();
    let bogus_oid = "0".repeat(40);

    let err = ctx
        .diff_commit_file(&bogus_oid, "missing.rs")
        .expect_err("expected an error for a nonexistent oid");

    let json = err.to_json();
    let parsed: serde_json::Value = serde_json::from_str(&json).expect("error must parse as JSON");
    assert!(
        parsed.get("code").and_then(|v| v.as_str()).is_some(),
        "error JSON must carry a string code, got {json}"
    );
    assert!(
        parsed.get("message").and_then(|v| v.as_str()).is_some(),
        "error JSON must carry a string message, got {json}"
    );
}

// -- compare tests (TRUNK-1) --
// A compare is a plain two-tree diff between a Base and a Target commit; no
// ancestry is required, unlike a review range. Direction is Base → Target.

/// main and feature diverge from a shared root; the compare lists exactly the
/// tree differences between the two tips, in Base → Target direction.
#[test]
fn compare_across_divergent_branches_lists_tree_differences() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one\n")
        .with_commit("root")
        .with_branch("feature")
        .checkout("feature")
        .with_file("f.txt", "feat\n")
        .with_commit("feature adds f.txt")
        .checkout("main")
        .with_file("a.txt", "two\n")
        .with_commit("main edits a.txt")
        .build();

    let repo = ctx.repo();
    let main_tip = repo
        .revparse_single("main")
        .unwrap()
        .peel_to_commit()
        .unwrap()
        .id()
        .to_string();
    let feature_tip = repo
        .revparse_single("feature")
        .unwrap()
        .peel_to_commit()
        .unwrap()
        .id()
        .to_string();
    drop(repo);

    let files = ctx
        .list_compare_files(Some(&main_tip), &feature_tip)
        .expect("compare across divergent branches must not require ancestry");

    let mut paths: Vec<&str> = files.iter().map(|f| f.path.as_str()).collect();
    paths.sort_unstable();
    assert_eq!(paths, vec!["a.txt", "f.txt"]);
    let a = files.iter().find(|f| f.path == "a.txt").unwrap();
    assert_eq!(a.status, trunk_lib::types::DiffStatus::Modified);
    let f = files.iter().find(|f| f.path == "f.txt").unwrap();
    assert_eq!(f.status, trunk_lib::types::DiffStatus::Added);
}

/// The single-file compare reads old lines from Base and new lines from Target:
/// Base has "two", Target has "one", so the hunk deletes two and adds one.
#[test]
fn compare_file_diff_direction_is_base_to_target() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one\n")
        .with_commit("root")
        .with_branch("feature")
        .checkout("main")
        .with_file("a.txt", "two\n")
        .with_commit("main edits a.txt")
        .build();

    let repo = ctx.repo();
    let main_tip = repo
        .revparse_single("main")
        .unwrap()
        .peel_to_commit()
        .unwrap()
        .id()
        .to_string();
    let feature_tip = repo
        .revparse_single("feature")
        .unwrap()
        .peel_to_commit()
        .unwrap()
        .id()
        .to_string();
    drop(repo);

    let files = ctx
        .diff_compare_file(Some(&main_tip), &feature_tip, "a.txt")
        .expect("single-file compare failed");
    let hunk = &files[0].hunks[0];
    let deleted: Vec<&str> = hunk
        .lines
        .iter()
        .filter(|l| matches!(l.origin, trunk_lib::types::DiffOrigin::Delete))
        .map(|l| l.content.as_str())
        .collect();
    let added: Vec<&str> = hunk
        .lines
        .iter()
        .filter(|l| matches!(l.origin, trunk_lib::types::DiffOrigin::Add))
        .map(|l| l.content.as_str())
        .collect();
    assert_eq!(deleted, vec!["two\n"]);
    assert_eq!(added, vec!["one\n"]);
}

/// The compare honors `DiffRequestOptions` like every other diff surface: a
/// whitespace-only change disappears under `ignore_whitespace`.
#[test]
fn compare_file_diff_respects_ignore_whitespace() {
    let ctx = TestContext::builder()
        .with_file("indent.rs", "fn main() {\nreturn 0;\n}\n")
        .with_commit("unindented")
        .with_file("indent.rs", "fn main() {\n    return 0;\n}\n")
        .with_commit("indented only")
        .build();

    let repo = ctx.repo();
    let tip_commit = repo.head().unwrap().peel_to_commit().unwrap();
    let base = tip_commit.parent(0).unwrap().id().to_string();
    let tip = tip_commit.id().to_string();
    drop(tip_commit);
    drop(repo);

    let options = DiffRequestOptions {
        ignore_whitespace: true,
        ..Default::default()
    };
    let files = ctx
        .diff_compare_file_with_options(Some(&base), &tip, "indent.rs", &options)
        .expect("compare with options failed");
    assert!(
        files.iter().all(|f| f.hunks.is_empty()),
        "whitespace-only change must vanish under ignore_whitespace, got {files:?}"
    );
}

/// A None Base means the empty tree — the range gesture's oldest commit can be
/// a root commit, whose "parent" is no tree at all. Every file shows as Added.
#[test]
fn compare_with_no_base_diffs_against_the_empty_tree() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one\n")
        .with_commit("root")
        .build();

    let repo = ctx.repo();
    let tip = repo.head().unwrap().target().unwrap().to_string();
    drop(repo);

    let files = ctx.list_compare_files(None, &tip).expect("compare failed");
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].status, trunk_lib::types::DiffStatus::Added);
}

/// The compare stats summarize the whole two-tree diff: Base has a.txt="two",
/// Target has a.txt="one" (+1 −1) and adds f.txt (+1) → 2 files, +2 −1.
#[test]
fn compare_stat_totals_the_two_tree_diff() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one\n")
        .with_commit("root")
        .with_branch("feature")
        .checkout("feature")
        .with_file("f.txt", "feat\n")
        .with_commit("feature adds f.txt")
        .checkout("main")
        .with_file("a.txt", "two\n")
        .with_commit("main edits a.txt")
        .build();

    let repo = ctx.repo();
    let main_tip = repo
        .revparse_single("main")
        .unwrap()
        .peel_to_commit()
        .unwrap()
        .id()
        .to_string();
    let feature_tip = repo
        .revparse_single("feature")
        .unwrap()
        .peel_to_commit()
        .unwrap()
        .id()
        .to_string();
    drop(repo);

    let stat = ctx
        .compare_stat(Some(&main_tip), &feature_tip)
        .expect("compare stat failed");
    assert_eq!(stat.files_changed, 2);
    assert_eq!(stat.insertions, 2);
    assert_eq!(stat.deletions, 1);
}

// -- rename detection (TRUNK-82) --

/// The fixture shape from doc-44's "ts: rename a file and edit one line":
/// a file moved to a new path with one line changed. Git reports it as one
/// renamed delta at ~80% similarity; without pairing libgit2 reports
/// two unrelated deltas and the file list misstates what happened.
fn renamed_with_one_edit() -> TestContext {
    let original = (1..=20).fold(String::new(), |mut out, n| {
        let _ = writeln!(out, "export const value{n} = {n};");
        out
    });
    let edited = original.replace(
        "export const value7 = 7;",
        "export const value7 = 7 + offset;",
    );

    TestContext::builder()
        .with_file("util.ts", &original)
        .with_commit("add util.ts")
        .with_removed_file("util.ts")
        .with_file("math-util.ts", &edited)
        .with_commit("ts: rename a file and edit one line")
        .build()
}

/// The rename commit and the commit before it, as oid strings, for the compare
/// surfaces that diff any two trees.
fn head_and_parent(ctx: &TestContext) -> (String, String) {
    let repo = ctx.repo();
    let head = repo.head().unwrap().peel_to_commit().unwrap();

    (
        head.parent(0).unwrap().id().to_string(),
        head.id().to_string(),
    )
}

fn head_oid(ctx: &TestContext) -> String {
    let repo = ctx.repo();
    let oid = repo.head().unwrap().peel_to_commit().unwrap().id();
    oid.to_string()
}

#[test]
fn renamed_file_lists_as_one_entry_naming_both_paths() {
    let ctx = renamed_with_one_edit();
    let oid = head_oid(&ctx);

    let files = ctx
        .list_commit_files(&oid)
        .expect("list_commit_files failed");

    assert_eq!(
        files.len(),
        1,
        "expected one renamed entry, got {:?}",
        files
            .iter()
            .map(|f| (&f.path, &f.status))
            .collect::<Vec<_>>()
    );
    assert_eq!(files[0].status, DiffStatus::Renamed);
    assert_eq!(files[0].path, "math-util.ts");
    assert_eq!(files[0].old_path.as_deref(), Some("util.ts"));
}

/// Many moves are paired in parts, which leaves the diff's own order behind.
#[test]
fn a_commit_moving_many_files_lists_them_in_path_order() {
    let moves: Vec<[String; 3]> = (0..120)
        .map(|n| {
            [
                format!("old/{n:03}.txt"),
                format!("new/{n:03}.txt"),
                format!("{n}\n").repeat(20),
            ]
        })
        .collect();
    let mut repo = TestContext::builder();
    repo.with_file("new/edited.txt", "1\n");
    for [old, _, contents] in &moves {
        repo.with_file(old, contents);
    }
    repo.with_commit("before")
        .with_file("new/edited.txt", "2\n")
        .with_file("aside.txt", "1\n");
    for [old, new, contents] in &moves {
        repo.with_removed_file(old).with_file(new, contents);
    }
    let ctx = repo.with_commit("move them").build();

    let files = ctx.list_commit_files(&head_oid(&ctx)).unwrap();

    let listed: Vec<_> = files.iter().map(|file| file.path.as_str()).collect();
    let mut expected = vec!["aside.txt"];
    expected.extend(moves.iter().map(|[_, new, _]| new.as_str()));
    expected.push("new/edited.txt");
    assert_eq!(listed, expected);
}

#[test]
fn renamed_file_diff_shows_only_the_changed_line() {
    let ctx = renamed_with_one_edit();
    let oid = head_oid(&ctx);

    let files = ctx
        .diff_commit_file(&oid, "math-util.ts")
        .expect("diff_commit_file failed");

    assert_eq!(files.len(), 1, "expected one renamed entry");
    assert_eq!(files[0].status, DiffStatus::Renamed);
    assert_eq!(files[0].old_path.as_deref(), Some("util.ts"));

    let changed: Vec<&str> = files[0]
        .hunks
        .iter()
        .flat_map(|h| &h.lines)
        .filter(|l| matches!(l.origin, DiffOrigin::Add | DiffOrigin::Delete))
        .map(|l| l.content.trim())
        .collect();

    assert_eq!(
        changed,
        vec![
            "export const value7 = 7;",
            "export const value7 = 7 + offset;"
        ],
        "a renamed file must diff against its old path, not against nothing"
    );
}

#[test]
fn pure_rename_has_no_hunks() {
    let content = (1..=20).fold(String::new(), |mut out, n| {
        let _ = writeln!(out, "export const value{n} = {n};");
        out
    });

    let ctx = TestContext::builder()
        .with_file("util.ts", &content)
        .with_commit("add util.ts")
        .with_removed_file("util.ts")
        .with_file("renamed.ts", &content)
        .with_commit("rename with no edit")
        .build();
    let oid = head_oid(&ctx);

    let files = ctx
        .list_commit_files(&oid)
        .expect("list_commit_files failed");
    assert_eq!(files.len(), 1, "expected one renamed entry");
    assert_eq!(files[0].status, DiffStatus::Renamed);
    assert_eq!(files[0].old_path.as_deref(), Some("util.ts"));

    let diffed = ctx
        .diff_commit_file(&oid, "renamed.ts")
        .expect("diff_commit_file failed");
    assert_eq!(diffed.len(), 1);
    assert!(
        diffed[0].hunks.is_empty(),
        "a pure rename changes no content, so it has no hunks"
    );
}

fn renamed_without_an_edit() -> TestContext {
    let content = (1..=20).fold(String::new(), |mut out, n| {
        let _ = writeln!(out, "export const value{n} = {n};");
        out
    });

    TestContext::builder()
        .with_file("util.ts", &content)
        .with_commit("add util.ts")
        .with_removed_file("util.ts")
        .with_file("renamed.ts", &content)
        .with_commit("rename with no edit")
        .build()
}

#[test]
fn a_version_of_a_file_renamed_without_an_edit_shows_the_whole_file() {
    let ctx = renamed_without_an_edit();
    let oid = head_oid(&ctx);
    let whole = DiffRequestOptions {
        show_full_file: true,
        ..Default::default()
    };

    let version = ctx
        .file_version(&oid, "renamed.ts", &whole)
        .expect("file_version failed");

    assert_eq!(version.len(), 1);
    assert_eq!(version[0].status, DiffStatus::Renamed);
    assert_eq!(version[0].old_path.as_deref(), Some("util.ts"));
    let lines: Vec<_> = version[0].hunks.iter().flat_map(|h| &h.lines).collect();
    assert_eq!(lines.len(), 20, "every line of the file the commit left");
    assert!(
        lines.iter().all(|line| line.origin == DiffOrigin::Context),
        "the commit changed none of them"
    );
    assert_eq!(lines[19].content, "export const value20 = 20;\n");
    assert_eq!(
        (lines[19].old_lineno, lines[19].new_lineno),
        (Some(20), Some(20))
    );
    let repo = git2::Repository::open(ctx.repo_path()).unwrap();
    let kept = repo
        .head()
        .unwrap()
        .peel_to_tree()
        .unwrap()
        .get_path(std::path::Path::new("renamed.ts"))
        .unwrap()
        .id()
        .to_string();
    assert_eq!(
        (version[0].old_id.as_deref(), version[0].new_id.as_deref()),
        (Some(kept.as_str()), Some(kept.as_str())),
        "the credit compares these with the version it reads"
    );
}

#[test]
fn a_version_read_by_its_hunks_shows_a_rename_without_an_edit_as_no_change() {
    let ctx = renamed_without_an_edit();
    let oid = head_oid(&ctx);

    let version = ctx
        .file_version(&oid, "renamed.ts", &DiffRequestOptions::default())
        .expect("file_version failed");

    assert!(
        version[0].hunks.is_empty(),
        "without a full-file read, a rename changes no line to show"
    );
}

#[test]
fn a_version_of_an_edited_file_is_the_commits_diff_of_it() {
    let ctx = renamed_with_one_edit();
    let oid = head_oid(&ctx);
    let whole = DiffRequestOptions {
        show_full_file: true,
        ..Default::default()
    };
    let path = ctx.list_commit_files(&oid).unwrap()[0].path.clone();

    let version = ctx.file_version(&oid, &path, &whole).unwrap();

    assert_eq!(
        version,
        ctx.diff_commit_file_with_options(&oid, &path, &whole)
            .unwrap()
    );
}

/// The builder replays a commit's index edits in declaration order. Removing a
/// path and writing it again in one commit is a rewrite, and applying every
/// removal last would drop the file from the tree while leaving it on disk.
#[test]
fn rewriting_a_removed_path_in_one_commit_keeps_the_file() {
    let ctx = TestContext::builder()
        .with_file("keep.txt", "v1\n")
        .with_commit("add keep.txt")
        .with_removed_file("keep.txt")
        .with_file("keep.txt", "v2\n")
        .with_commit("rewrite keep.txt")
        .build();

    let repo = ctx.repo();
    let tree = repo.head().unwrap().peel_to_tree().unwrap();
    let entry = tree
        .get_path(std::path::Path::new("keep.txt"))
        .expect("the rewritten file must be in the commit");
    let blob = repo.find_blob(entry.id()).unwrap();

    assert_eq!(blob.content(), b"v2\n");
}

/// Detection must reach every surface that shows or counts a diff, not only the
/// commit listing. Reading an unpaired diff at any one call site leaves the
/// rest green, which is how a staging defect shipped under a full suite: these
/// pin the compare and staged paths against that.
#[test]
fn compare_lists_a_rename_as_one_entry() {
    let ctx = renamed_with_one_edit();
    let (base_oid, head_oid) = head_and_parent(&ctx);

    let files = ctx
        .list_compare_files(Some(&base_oid), &head_oid)
        .expect("list_compare_files failed");

    assert_eq!(files.len(), 1, "expected one renamed entry");
    assert_eq!(files[0].status, DiffStatus::Renamed);
    assert_eq!(files[0].old_path.as_deref(), Some("util.ts"));
}

#[test]
fn comparing_a_renamed_file_diffs_only_the_changed_line() {
    let ctx = renamed_with_one_edit();
    let (base_oid, head_oid) = head_and_parent(&ctx);

    let files = ctx
        .diff_compare_file(Some(&base_oid), &head_oid, "math-util.ts")
        .expect("diff_compare_file failed");

    assert_eq!(files.len(), 1);
    assert_eq!(files[0].status, DiffStatus::Renamed);
    assert_eq!(files[0].old_path.as_deref(), Some("util.ts"));

    let changed = files[0]
        .hunks
        .iter()
        .flat_map(|h| &h.lines)
        .filter(|l| matches!(l.origin, DiffOrigin::Add | DiffOrigin::Delete))
        .count();
    assert_eq!(changed, 2, "one line replaced, so one delete and one add");
}

/// A rename collapses to the lines actually edited: 1 insertion and 1 deletion,
/// not the 20 the file holds. `git show --stat` reports the same.
#[test]
fn compare_stats_count_a_rename_as_its_edit_only() {
    let ctx = renamed_with_one_edit();
    let (base_oid, head_oid) = head_and_parent(&ctx);

    let stat = ctx
        .compare_stat(Some(&base_oid), &head_oid)
        .expect("compare_stat failed");

    assert_eq!(stat.files_changed, 1);
    assert_eq!(stat.insertions, 1);
    assert_eq!(stat.deletions, 1);
}

// -- binary files --

/// A commit whose second commit changes `logo.png`, a file of raw bytes.
fn binary_change() -> (TestContext, String) {
    let ctx = TestContext::builder()
        .with_binary_file("logo.png", &[0x89, b'P', b'N', b'G', 0x00, 0x01])
        .with_commit("Add the logo")
        .with_binary_file(
            "logo.png",
            &[0x89, b'P', b'N', b'G', 0x00, 0x02, 0x03, 0x04],
        )
        .with_commit("Change the logo")
        .build();
    let head = ctx.repo().head().unwrap().target().unwrap().to_string();
    (ctx, head)
}

#[test]
fn a_commit_file_of_raw_bytes_is_flagged_binary() {
    let (ctx, head) = binary_change();

    let diffs = ctx.diff_commit_file(&head, "logo.png").unwrap();

    assert_eq!(diffs.len(), 1);
    assert!(diffs[0].is_binary);
}

#[test]
fn a_staged_file_of_raw_bytes_is_flagged_binary() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello\n")
        .with_commit("Initial commit")
        .build();
    std::fs::write(ctx.repo_path().join("logo.png"), [0x89, b'P', 0x00, 0x01]).unwrap();
    {
        let repo = ctx.repo();
        let mut index = repo.index().unwrap();
        index.add_path(std::path::Path::new("logo.png")).unwrap();
        index.write().unwrap();
    }

    let diffs = ctx.diff_staged("logo.png").unwrap();

    assert_eq!(diffs.len(), 1);
    assert!(diffs[0].is_binary);
}

#[test]
fn a_modified_binary_file_reports_its_size_before_and_after() {
    let (ctx, head) = binary_change();

    let diffs = ctx.diff_commit_file(&head, "logo.png").unwrap();

    assert_eq!((diffs[0].old_size, diffs[0].new_size), (Some(6), Some(8)));
}

#[test]
fn an_image_the_attributes_mark_binary_reports_its_size_before_and_after() {
    let ctx = TestContext::builder()
        .with_file(".gitattributes", "*.png binary\n")
        .with_binary_file("logo.png", &[0x89, b'P', b'N', b'G', 0x00, 0x01])
        .with_commit("Add the logo")
        .with_binary_file(
            "logo.png",
            &[0x89, b'P', b'N', b'G', 0x00, 0x02, 0x03, 0x04],
        )
        .with_commit("Change the logo")
        .build();
    let head = ctx.repo().head().unwrap().target().unwrap().to_string();

    let diffs = ctx.diff_commit_file(&head, "logo.png").unwrap();

    assert_eq!((diffs[0].old_size, diffs[0].new_size), (Some(6), Some(8)));
}

#[test]
fn a_commits_file_list_claims_no_size_it_has_not_read() {
    let (ctx, head) = binary_change();

    let files = ctx.list_commit_files(&head).unwrap();

    assert_eq!((files[0].old_size, files[0].new_size), (None, None));
}

#[test]
fn an_added_binary_file_has_no_size_before() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello\n")
        .with_commit("Initial commit")
        .with_binary_file("icon.png", &[0x89, b'P', 0x00, 0x01, 0x02])
        .with_commit("Add the icon")
        .build();
    let head = ctx.repo().head().unwrap().target().unwrap().to_string();

    let diffs = ctx.diff_commit_file(&head, "icon.png").unwrap();

    assert_eq!((diffs[0].old_size, diffs[0].new_size), (None, Some(5)));
}

#[test]
fn a_deleted_binary_file_has_no_size_after() {
    let ctx = TestContext::builder()
        .with_binary_file("icon.png", &[0x89, b'P', 0x00, 0x01, 0x02])
        .with_commit("Add the icon")
        .with_removed_file("icon.png")
        .with_commit("Remove the icon")
        .build();
    let head = ctx.repo().head().unwrap().target().unwrap().to_string();

    let diffs = ctx.diff_commit_file(&head, "icon.png").unwrap();

    assert_eq!((diffs[0].old_size, diffs[0].new_size), (Some(5), None));
}

#[test]
fn a_staged_binary_file_reports_its_size_at_head_and_in_the_index() {
    let (ctx, _) = binary_change();
    std::fs::write(ctx.repo_path().join("logo.png"), [0x89, b'P', 0x00]).unwrap();
    {
        let repo = ctx.repo();
        let mut index = repo.index().unwrap();
        index.add_path(std::path::Path::new("logo.png")).unwrap();
        index.write().unwrap();
    }

    let diffs = ctx.diff_staged("logo.png").unwrap();

    assert_eq!((diffs[0].old_size, diffs[0].new_size), (Some(8), Some(3)));
}

#[test]
fn an_unstaged_binary_file_reports_its_size_in_the_index_and_on_disk() {
    let (ctx, _) = binary_change();
    std::fs::write(ctx.repo_path().join("logo.png"), [0x89, b'P', 0x00, 0x03]).unwrap();

    let diffs = ctx.diff_unstaged("logo.png").unwrap();

    assert_eq!((diffs[0].old_size, diffs[0].new_size), (Some(8), Some(4)));
}

#[test]
fn an_unstaged_binary_file_names_the_content_on_each_side() {
    let (ctx, _) = binary_change();
    let on_disk = [0x89, b'P', 0x00, 0x03];
    std::fs::write(ctx.repo_path().join("logo.png"), on_disk).unwrap();
    let repo = git2::Repository::open(ctx.repo_path()).unwrap();
    let in_index = repo
        .index()
        .unwrap()
        .get_path(std::path::Path::new("logo.png"), 0)
        .unwrap()
        .id;
    let on_disk_id = git2::Oid::hash_object(git2::ObjectType::Blob, &on_disk).unwrap();

    let diffs = ctx.diff_unstaged("logo.png").unwrap();

    assert_eq!(
        (diffs[0].old_id.as_deref(), diffs[0].new_id.as_deref()),
        (
            Some(in_index.to_string().as_str()),
            Some(on_disk_id.to_string().as_str())
        ),
    );
}

#[test]
fn an_untracked_binary_file_names_its_size_and_content() {
    let (ctx, _) = binary_change();
    let on_disk = [0x89, b'P', 0x00, 0x03, 0x04];
    std::fs::write(ctx.repo_path().join("icon.png"), on_disk).unwrap();
    let on_disk_id = git2::Oid::hash_object(git2::ObjectType::Blob, &on_disk).unwrap();

    let diffs = ctx.diff_unstaged("icon.png").unwrap();

    assert_eq!(
        (
            diffs[0].old_size,
            diffs[0].new_size,
            diffs[0].old_id.as_deref()
        ),
        (None, Some(5), None),
    );
    assert_eq!(
        diffs[0].new_id.as_deref(),
        Some(on_disk_id.to_string().as_str())
    );
}

#[test]
fn an_unstaged_file_of_raw_bytes_is_flagged_binary() {
    let (ctx, _) = binary_change();
    std::fs::write(ctx.repo_path().join("logo.png"), [0x89, b'P', 0x00, 0x03]).unwrap();

    let diffs = ctx.diff_unstaged("logo.png").unwrap();

    assert_eq!(diffs.len(), 1);
    assert!(diffs[0].is_binary);
}
