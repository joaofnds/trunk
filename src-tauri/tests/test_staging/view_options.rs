use trunk_git::diff::DiffRequestOptions;
use trunk_lib::file_diff::DiffOrigin;

use crate::common::context::TestContext;
use crate::fixtures::diffs::ignore_whitespace;
use crate::fixtures::index::staged_content;

/// A file whose first change is whitespace-only, followed by two real edits.
///
/// The whitespace change is what makes the two diffs disagree: the view under
/// ignore-whitespace shows two hunks, while a diff built without the option
/// shows three, and wide context merges all three into one. An action that
/// rebuilt the diff without the view's options would act on a different hunk,
/// or find none and refuse.
fn whitespace_change_before_real_ones(ctx: &TestContext) -> String {
    let original = (1..=40)
        .map(|i| format!("line {i}"))
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    std::fs::write(ctx.repo_path().join("ws.txt"), &original).unwrap();

    let repo = ctx.repo();
    let mut index = repo.index().unwrap();
    index.add_path(std::path::Path::new("ws.txt")).unwrap();
    index.write().unwrap();
    let tree_oid = index.write_tree().unwrap();
    let tree = repo.find_tree(tree_oid).unwrap();
    let sig = repo.signature().unwrap();
    let head = repo.head().unwrap().peel_to_commit().unwrap();
    repo.commit(Some("HEAD"), &sig, &sig, "add ws.txt", &tree, &[&head])
        .unwrap();

    let mut lines: Vec<String> = original
        .trim_end_matches('\n')
        .split('\n')
        .map(std::string::ToString::to_string)
        .collect();
    lines[1] = "line 2   ".to_string();
    lines[20] = "REAL line 21".to_string();
    lines[38] = "REAL line 39".to_string();
    let modified = lines.join("\n") + "\n";
    std::fs::write(ctx.repo_path().join("ws.txt"), &modified).unwrap();

    modified
}

fn wide_context() -> DiffRequestOptions {
    DiffRequestOptions {
        context_lines: 20,
        ..DiffRequestOptions::default()
    }
}

#[test]
fn staging_a_hunk_under_ignore_whitespace_stages_the_lines_the_view_showed() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();
    whitespace_change_before_real_ones(&ctx);

    let view = ctx
        .diff_unstaged_with_options("ws.txt", &ignore_whitespace())
        .expect("diff_unstaged failed");
    assert_eq!(
        view[0].hunks.len(),
        2,
        "the view hides the whitespace-only change"
    );

    ctx.stage_hunk_with_options("ws.txt", 0, &ignore_whitespace())
        .expect("stage_hunk failed");

    let staged = staged_content(&ctx, "ws.txt");
    assert!(
        staged.contains("REAL line 21"),
        "the change the view showed as hunk 0 must be in the index, got:\n{staged}"
    );
    assert!(
        !staged.contains("line 2   "),
        "the whitespace-only change the view hid must not be in the index, got:\n{staged}"
    );
}

#[test]
fn staging_a_hunk_under_wide_context_stages_only_the_merged_hunk_shown() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();
    whitespace_change_before_real_ones(&ctx);

    // Wide context merges every change into one displayed hunk, so staging it
    // must stage all three, not the first of a three-hunk rebuild.
    let wide = DiffRequestOptions {
        context_lines: 20,
        ..DiffRequestOptions::default()
    };

    let view = ctx
        .diff_unstaged_with_options("ws.txt", &wide)
        .expect("diff_unstaged failed");
    assert_eq!(view[0].hunks.len(), 1, "wide context merges the changes");

    ctx.stage_hunk_with_options("ws.txt", 0, &wide)
        .expect("stage_hunk failed");

    let staged = staged_content(&ctx, "ws.txt");
    for expected in ["line 2   ", "REAL line 21", "REAL line 39"] {
        assert!(
            staged.contains(expected),
            "the merged hunk the view showed must be staged whole, missing {expected:?} in:\n{staged}"
        );
    }
}

#[test]
fn staging_lines_under_ignore_whitespace_stages_the_lines_the_view_showed() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();
    whitespace_change_before_real_ones(&ctx);

    let view = ctx
        .diff_unstaged_with_options("ws.txt", &ignore_whitespace())
        .expect("diff_unstaged failed");
    let hunk0 = &view[0].hunks[0];
    let adds: Vec<u32> = hunk0
        .lines
        .iter()
        .enumerate()
        .filter(|(_, l)| matches!(l.origin, DiffOrigin::Add))
        .map(|(i, _)| u32::try_from(i).unwrap_or(u32::MAX))
        .collect();

    ctx.stage_lines_with_options("ws.txt", 0, &adds, &ignore_whitespace())
        .expect("stage_lines failed");

    let staged = staged_content(&ctx, "ws.txt");
    assert!(
        staged.contains("REAL line 21"),
        "the line the view showed must be in the index, got:\n{staged}"
    );
    assert!(
        !staged.contains("line 2   "),
        "the whitespace-only change the view hid must not be in the index, got:\n{staged}"
    );
}

#[test]
fn unstaging_a_hunk_under_ignore_whitespace_unstages_the_lines_the_view_showed() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();
    whitespace_change_before_real_ones(&ctx);
    ctx.stage_file("ws.txt").expect("stage_file failed");

    let view = ctx
        .diff_staged_with_options("ws.txt", &ignore_whitespace())
        .expect("diff_staged failed");
    assert_eq!(
        view[0].hunks.len(),
        2,
        "the view hides the whitespace-only change"
    );

    ctx.unstage_hunk_with_options("ws.txt", 0, &ignore_whitespace())
        .expect("unstage_hunk failed");

    let staged = staged_content(&ctx, "ws.txt");
    assert!(
        !staged.contains("REAL line 21"),
        "the change the view showed as hunk 0 must be out of the index, got:\n{staged}"
    );
    assert!(
        staged.contains("line 2   "),
        "the whitespace-only change the view hid must stay staged, got:\n{staged}"
    );
}

#[test]
fn unstaging_a_hunk_under_wide_context_unstages_the_merged_hunk_shown() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();
    whitespace_change_before_real_ones(&ctx);
    ctx.stage_file("ws.txt").unwrap();

    ctx.unstage_hunk_with_options("ws.txt", 0, &wide_context())
        .unwrap();

    let staged = staged_content(&ctx, "ws.txt");
    for unstaged in ["line 2   ", "REAL line 21", "REAL line 39"] {
        assert!(!staged.contains(unstaged), "{unstaged:?} left the index");
    }
}

#[test]
fn discarding_a_hunk_under_wide_context_discards_the_merged_hunk_shown() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();
    whitespace_change_before_real_ones(&ctx);

    ctx.discard_hunk_with_options("ws.txt", 0, &wide_context())
        .unwrap();

    let on_disk = std::fs::read_to_string(ctx.repo_path().join("ws.txt")).unwrap();
    for discarded in ["line 2   ", "REAL line 21", "REAL line 39"] {
        assert!(!on_disk.contains(discarded), "{discarded:?} was discarded");
    }
}
