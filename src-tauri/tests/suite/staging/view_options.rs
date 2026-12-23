//! A hunk or a line is chosen in a view, whose options decide which hunks there are. An action
//! that rebuilt the diff without them would find another hunk under the same number, or none.

use trunk_git::diff::DiffRequestOptions;

use crate::common::context::TestContext;
use crate::staging::fixtures::diffs::{ignore_whitespace, lines_reading};
use crate::staging::fixtures::files::{edited, joined};

const TRAILING_SPACE: (&str, &str) = ("line 2\n", "line 2   \n");
const EARLIER: (&str, &str) = ("line 21\n", "REAL line 21\n");
const LATER: (&str, &str) = ("line 39\n", "REAL line 39\n");

/// `ws.txt` with a change to whitespace alone above two real ones. The default view shows three
/// hunks, ignoring whitespace shows the last two, and wide context shows all three as one.
fn whitespace_change_before_real_ones() -> TestContext {
    edited("ws.txt", &forty_lines(&[]), &all_changed())
}

fn all_changed() -> String {
    forty_lines(&[TRAILING_SPACE, EARLIER, LATER])
}

fn forty_lines(changes: &[(&str, &str)]) -> String {
    let lines: Vec<String> = (1..=40).map(|n| format!("line {n}")).collect();

    changes.iter().fold(joined(&lines), |text, (from, to)| {
        text.replacen(from, to, 1)
    })
}

fn wide_context() -> DiffRequestOptions {
    DiffRequestOptions {
        context_lines: 20,
        ..DiffRequestOptions::default()
    }
}

#[test]
fn staging_a_hunk_under_ignore_whitespace_stages_the_lines_the_view_showed() {
    let ctx = whitespace_change_before_real_ones();

    ctx.stage_hunk_with_options("ws.txt", 0, &ignore_whitespace())
        .unwrap();

    assert_eq!(ctx.staged_content("ws.txt"), forty_lines(&[EARLIER]));
}

#[test]
fn staging_a_hunk_under_wide_context_stages_only_the_merged_hunk_shown() {
    let ctx = whitespace_change_before_real_ones();

    ctx.stage_hunk_with_options("ws.txt", 0, &wide_context())
        .unwrap();

    assert_eq!(ctx.staged_content("ws.txt"), all_changed());
}

#[test]
fn staging_lines_under_ignore_whitespace_stages_the_lines_the_view_showed() {
    let ctx = whitespace_change_before_real_ones();
    let shown = ctx
        .diff_unstaged_with_options("ws.txt", &ignore_whitespace())
        .unwrap();
    let rewrite = lines_reading(&shown, &["-line 21", "+REAL line 21"]);

    ctx.stage_lines_with_options("ws.txt", 0, &rewrite, &ignore_whitespace())
        .unwrap();

    assert_eq!(ctx.staged_content("ws.txt"), forty_lines(&[EARLIER]));
}

#[test]
fn unstaging_a_hunk_under_ignore_whitespace_unstages_the_lines_the_view_showed() {
    let ctx = whitespace_change_before_real_ones();
    ctx.stage_file("ws.txt").unwrap();

    ctx.unstage_hunk_with_options("ws.txt", 0, &ignore_whitespace())
        .unwrap();

    assert_eq!(
        ctx.staged_content("ws.txt"),
        forty_lines(&[TRAILING_SPACE, LATER])
    );
}

#[test]
fn unstaging_a_hunk_under_wide_context_unstages_the_merged_hunk_shown() {
    let ctx = whitespace_change_before_real_ones();
    ctx.stage_file("ws.txt").unwrap();

    ctx.unstage_hunk_with_options("ws.txt", 0, &wide_context())
        .unwrap();

    assert_eq!(ctx.staged_content("ws.txt"), forty_lines(&[]));
}

#[test]
fn discarding_a_hunk_under_wide_context_discards_the_merged_hunk_shown() {
    let ctx = whitespace_change_before_real_ones();

    ctx.discard_hunk_with_options("ws.txt", 0, &wide_context())
        .unwrap();

    let on_disk = std::fs::read_to_string(ctx.repo_path().join("ws.txt")).unwrap();
    assert_eq!(on_disk, forty_lines(&[]));
}
