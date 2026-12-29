mod colored_lines;

use trunk_git::diff::DiffRequestOptions;

use crate::common::context::TestContext;
use crate::diff::fixtures::commits::{head_oid, one_commit};
use crate::diff::fixtures::edits::{assert_spans_cover, committed_edit, lines_of_edit};
use colored_lines::has_syntax;

#[test]
fn an_edited_line_carries_syntax_colors_and_word_emphasis() {
    let lines = lines_of_edit("combo.rs", "let x = 1;\n", "let x = 99;\n");

    let keyword: Vec<_> = lines
        .iter()
        .map(|line| has_syntax(line, "syn-keyword"))
        .collect();
    let emphasized: Vec<_> = lines
        .iter()
        .map(|line| line.spans.iter().any(|span| span.emphasized))
        .collect();
    assert_eq!(keyword, [true, true]);
    assert_eq!(emphasized, [true, true]);
}

#[test]
fn spans_merged_from_both_cover_the_line() {
    let lines = lines_of_edit("test.rs", "let x = 1;\n", "let y = 2;\n");

    assert_eq!(lines.len(), 2);
    assert_spans_cover(&lines[0]);
    assert_spans_cover(&lines[1]);
}

#[test]
fn an_unknown_extension_keeps_word_emphasis_without_syntax_colors() {
    let lines = lines_of_edit("data.xyz123", "some content\n", "different content\n");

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

/// The three lines of context put the hunk's first line on the closing `";` of a
/// string that opened above it. Highlighting the hunk alone would read that line as
/// code and everything after it as a string.
mod when_a_hunk_starts_inside_a_string {
    use super::colored_lines::{after, assert_colored_by_the_whole_file};
    use super::*;

    pub(super) const BEFORE: &str = concat!(
        "fn build_sql() -> String {\n",
        "    let a = 1;\n",
        "    let sql = \"SELECT *\n",
        "FROM t WHERE x = 1\";\n",
        "    let mut stmt = sql;\n",
        "    let unused = 0;\n",
        "    stmt\n",
        "}\n",
    );

    #[test]
    fn a_commits_diff_is_colored_by_the_whole_file() {
        let context = committed_edit("sql.rs", BEFORE, &after());

        let diff = context
            .diff_commit_file(&head_oid(&context), "sql.rs")
            .unwrap();

        assert_colored_by_the_whole_file(&diff.hunks[0].lines);
    }

    #[test]
    fn an_unstaged_diff_is_colored_by_the_whole_file() {
        let lines = lines_of_edit("sql.rs", BEFORE, &after());

        assert_colored_by_the_whole_file(&lines);
    }
}

#[test]
fn an_untracked_file_is_highlighted_from_disk() {
    let context = one_commit();
    context.write("new_mod.rs", "let x = 1;\n");

    let diff = context.diff_unstaged("new_mod.rs").unwrap();

    let line = &diff.hunks[0].lines[0];
    assert!(has_syntax(line, "syn-keyword"), "{line:?}");
}

#[test]
fn highlights_worktree_lines_after_git_cleans_crlf() {
    let context = TestContext::builder()
        .with_file(".gitattributes", "*.rs text eol=crlf\n")
        .with_commit("Configure line endings")
        .build();
    context.write("src.rs", "let x = 1;\r\n");

    let diff = context.diff_unstaged("src.rs").unwrap();

    let line = &diff.hunks[0].lines[0];
    assert_eq!(line.content, "let x = 1;\n");
    assert!(has_syntax(line, "syn-keyword"));
}

#[test]
fn highlights_worktree_lines_after_git_cleans_an_expanded_id() {
    let context = TestContext::builder()
        .with_file(".gitattributes", "*.rs ident\n")
        .with_file("src.rs", "// $Id$\n\n\n\n\nlet x = 1;\n")
        .with_commit("Configure identifier expansion")
        .build();
    context.write("src.rs", "// $Id: abc $\n\n\n\n\nlet x = 2;\n");

    let diff = context.diff_unstaged("src.rs").unwrap();

    let line = diff.hunks[0].lines.last().unwrap();
    assert_eq!(line.content, "let x = 2;\n");
    assert!(has_syntax(line, "syn-keyword"));
}

#[test]
fn highlights_a_worktree_file_git_attributes_treat_as_text() {
    let context = TestContext::builder()
        .with_file(".gitattributes", "*.rs diff\n")
        .with_commit("Request text diffs")
        .build();
    context.write("src.rs", "// \0\nlet x = 1;\n");

    let diff = context.diff_unstaged("src.rs").unwrap();

    let line = &diff.hunks[0].lines[1];
    assert!(has_syntax(line, "syn-keyword"));
}

#[cfg(unix)]
#[test]
fn excludes_a_symlink_target_from_unstaged_highlighting() {
    let context = TestContext::new_empty();
    let target = context.data_dir().join("outside.rs");
    std::fs::write(&target, "fn outside() {}\n").unwrap();
    std::os::unix::fs::symlink(&target, context.repo_path().join("link.rs")).unwrap();

    let (diff, sides) = trunk_lib::file_diff::unstaged_diff_for_highlighting(
        &context.repo(),
        &"link.rs".into(),
        &DiffRequestOptions::default(),
    )
    .unwrap()
    .unwrap();

    assert_eq!(diff.hunks[0].lines[0].content, target.to_str().unwrap());
    assert_eq!(sides.new, None);
}
