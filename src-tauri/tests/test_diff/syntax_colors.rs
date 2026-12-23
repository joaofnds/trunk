use trunk_git::diff::DiffRequestOptions;

use crate::common::context::TestContext;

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

    let file_diffs = ctx.diff_unstaged("main.rs").expect("diff failed");
    assert_ne!(file_diffs, [] as [trunk_lib::file_diff::FileDiff; 0]);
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

    let file_diffs = ctx.diff_unstaged("test.rs").expect("diff failed");
    assert_ne!(file_diffs, [] as [trunk_lib::file_diff::FileDiff; 0]);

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

    let file_diffs = ctx.diff_unstaged("combo.rs").expect("diff failed");
    assert_ne!(file_diffs, [] as [trunk_lib::file_diff::FileDiff; 0]);
    let hunk = &file_diffs[0].hunks[0];

    // Find Add or Delete lines that should have both syntax highlighting and word emphasis
    let modified_lines: Vec<_> = hunk
        .lines
        .iter()
        .filter(|l| {
            matches!(
                l.origin,
                trunk_lib::file_diff::DiffOrigin::Add | trunk_lib::file_diff::DiffOrigin::Delete
            )
        })
        .collect();
    assert_ne!(modified_lines, [] as [&trunk_lib::file_diff::DiffLine; 0]);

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
            .all(|l| !matches!(l.origin, trunk_lib::file_diff::DiffOrigin::Delete)),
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

    let (diffs, sides) = trunk_lib::file_diff::unstaged_diff_for_highlighting(
        &ctx.repo(),
        "link.rs",
        &DiffRequestOptions::default(),
    )
    .unwrap();

    assert_eq!(diffs[0].hunks[0].lines[0].content, target.to_str().unwrap());
    assert_eq!(sides[0].new, None);
}
