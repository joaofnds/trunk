use trunk_git::diff::Origin;
#[cfg(unix)]
use trunk_git::error::Code;

use crate::staging::fixtures::files::{joined, two_rewrites};
use crate::staging::fixtures::index::{staged_paths, staged_rows};
use crate::staging::fixtures::renames::staged_rename_with_one_edit;

#[test]
fn unstaging_a_hunk_of_a_staged_rename_reverts_the_rename_without_losing_the_file() {
    let ctx = staged_rename_with_one_edit();

    let view = ctx.diff_staged("math-util.ts").expect("diff_staged failed");
    assert_eq!(view.old_path.text.as_deref(), Some("util.ts"));
    assert_eq!(view.hunks.len(), 1, "one edited line, so one hunk");

    ctx.unstage_hunk("math-util.ts", 0)
        .expect("unstage_hunk failed");

    assert_eq!(
        staged_paths(&ctx),
        vec!["util.ts".to_string()],
        "the index holds the pre-rename file, as after git restore --staged"
    );
    assert!(
        ctx.repo_path().join("math-util.ts").exists(),
        "the renamed file stays in the working tree"
    );
}

#[test]
fn an_edit_shown_before_a_rename_cannot_unstage_the_move() {
    let (ctx, edited) = two_rewrites();
    ctx.stage_file("two.txt").unwrap();
    let shown = ctx.shown_staged_hunk("two.txt", 1);
    std::fs::rename(
        ctx.repo_path().join("two.txt"),
        ctx.repo_path().join("new.txt"),
    )
    .unwrap();
    ctx.stage_files(&["two.txt", "new.txt"]).unwrap();

    let result = ctx.unstage_shown_hunk("two.txt", &shown);

    assert_eq!(result.unwrap_err().code, Code::StaleHunk);
    assert_eq!(ctx.staged_content("new.txt"), joined(&edited));
}

#[test]
fn unstaging_selected_lines_of_a_staged_rename_leaves_one_file_staged() {
    let ctx = staged_rename_with_one_edit();

    let view = ctx.diff_staged("math-util.ts").expect("diff_staged failed");
    let added = view.hunks[0]
        .lines
        .iter()
        .position(|line| matches!(line.origin, Origin::Add))
        .expect("the hunk holds the added line");

    ctx.unstage_lines(
        "math-util.ts",
        0,
        &[u32::try_from(added).unwrap_or(u32::MAX)],
    )
    .expect("unstage_lines failed");

    assert_eq!(staged_paths(&ctx), vec!["util.ts".to_string()]);
    assert!(ctx.repo_path().join("math-util.ts").exists());
}

#[test]
fn unstaging_a_staged_rename_unstages_both_of_its_paths() {
    let ctx = staged_rename_with_one_edit();

    ctx.unstage_file("math-util.ts").unwrap();

    assert_eq!(staged_rows(&ctx), Vec::<String>::new());
}

#[test]
fn unstaging_a_staged_rename_among_several_files_unstages_both_of_its_paths() {
    let ctx = staged_rename_with_one_edit();

    ctx.unstage_files(&["math-util.ts"]).unwrap();

    assert_eq!(staged_rows(&ctx), Vec::<String>::new());
}

#[test]
fn staged_file_list_pairs_a_staged_rename() {
    let ctx = staged_rename_with_one_edit();

    let status = ctx.get_status().expect("get_status failed");

    assert_eq!(status.staged.len(), 1, "the rename is one entry, not two");
    assert_eq!(status.staged[0].path.text, "math-util.ts");
    assert_eq!(
        status.staged[0].old_path.text.as_deref(),
        Some("util.ts"),
        "the entry names the path it was renamed from"
    );
}

/// A staged rename with a further, unstaged edit on top: `head_to_index` pairs
/// util.ts -> math-util.ts, so `entry.path()` reads the old side for this entry
/// too, even though the unstaged row's own delta is `index_to_workdir`. The
/// unstaged row must still read the current path, not the pre-rename one.
#[test]
fn staged_rename_with_a_further_unstaged_edit_shows_the_current_path() {
    let ctx = staged_rename_with_one_edit();
    std::fs::write(
        ctx.repo_path().join("math-util.ts"),
        "export const value1 = 999;\n",
    )
    .unwrap();

    let status = ctx.get_status().expect("get_status failed");

    assert_eq!(status.unstaged.len(), 1);
    assert_eq!(
        status.unstaged[0].path.text, "math-util.ts",
        "unstaged row should show the current path, not the pre-rename one"
    );
}
