#[cfg(unix)]
use trunk_git::error::Code;
use trunk_lib::file_diff::DiffOrigin;

use crate::common::context::TestContext;
use crate::fixtures::files::{joined, two_rewrites};

fn create_add_delete_hunk_file(ctx: &TestContext) {
    let original = (1..=30)
        .map(|i| format!("line {i}"))
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    std::fs::write(ctx.repo_path().join("multi.txt"), &original).unwrap();

    {
        let repo = ctx.repo();
        let mut index = repo.index().unwrap();
        index.add_path(std::path::Path::new("multi.txt")).unwrap();
        index.write().unwrap();
        let tree_oid = index.write_tree().unwrap();
        let tree = repo.find_tree(tree_oid).unwrap();
        let sig = repo.signature().unwrap();
        let head = repo.head().unwrap().peel_to_commit().unwrap();
        repo.commit(Some("HEAD"), &sig, &sig, "Add multi.txt", &tree, &[&head])
            .unwrap();
    }

    // Replace line 2 and insert a new line, plus modify line 29
    let mut lines: Vec<String> = original
        .lines()
        .map(std::string::ToString::to_string)
        .collect();
    lines[1] = "MODIFIED line 2".to_string();
    lines.insert(2, "INSERTED line 2.5".to_string());
    lines[29] = "MODIFIED line 29".to_string();
    let modified = lines.join("\n") + "\n";
    std::fs::write(ctx.repo_path().join("multi.txt"), &modified).unwrap();
}

#[test]
fn stage_lines_stages_selected_add_lines() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    create_add_delete_hunk_file(&ctx);

    let unstaged = ctx
        .diff_unstaged("multi.txt")
        .expect("diff_unstaged failed");
    assert!(!unstaged.is_empty(), "expected unstaged diff");
    let hunk0 = &unstaged[0].hunks[0];

    // Find indices of add lines
    let add_indices: Vec<u32> = hunk0
        .lines
        .iter()
        .enumerate()
        .filter(|(_, l)| matches!(l.origin, DiffOrigin::Add))
        .map(|(i, _)| u32::try_from(i).unwrap_or(u32::MAX))
        .collect();
    assert!(
        !add_indices.is_empty(),
        "expected at least one add line in hunk 0"
    );

    ctx.stage_lines("multi.txt", 0, &add_indices)
        .expect("stage_lines failed");

    let staged = ctx.diff_staged("multi.txt").expect("diff_staged failed");
    assert!(
        !staged.is_empty(),
        "expected staged diff after staging add lines"
    );
    let staged_hunk0 = &staged[0].hunks[0];
    assert!(
        staged_hunk0
            .lines
            .iter()
            .any(|l| matches!(l.origin, DiffOrigin::Add)),
        "expected add lines in staged diff"
    );

    assert!(
        !staged_hunk0
            .lines
            .iter()
            .any(|l| matches!(l.origin, DiffOrigin::Delete)),
        "expected no delete lines in staged diff when only adds were staged"
    );
}

#[test]
fn stage_lines_stages_selected_delete_lines() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    create_add_delete_hunk_file(&ctx);

    let unstaged = ctx
        .diff_unstaged("multi.txt")
        .expect("diff_unstaged failed");
    let hunk0 = &unstaged[0].hunks[0];

    let del_indices: Vec<u32> = hunk0
        .lines
        .iter()
        .enumerate()
        .filter(|(_, l)| matches!(l.origin, DiffOrigin::Delete))
        .map(|(i, _)| u32::try_from(i).unwrap_or(u32::MAX))
        .collect();
    assert!(
        !del_indices.is_empty(),
        "expected at least one delete line in hunk 0"
    );

    ctx.stage_lines("multi.txt", 0, &del_indices)
        .expect("stage_lines failed");

    let staged = ctx.diff_staged("multi.txt").expect("diff_staged failed");
    assert!(
        !staged.is_empty(),
        "expected staged diff after staging delete lines"
    );
    let staged_hunk0 = &staged[0].hunks[0];
    assert!(
        staged_hunk0
            .lines
            .iter()
            .any(|l| matches!(l.origin, DiffOrigin::Delete)),
        "expected delete lines in staged diff"
    );

    assert!(
        !staged_hunk0
            .lines
            .iter()
            .any(|l| matches!(l.origin, DiffOrigin::Add)),
        "expected no add lines in staged diff when only deletes were staged"
    );
}

#[test]
fn stage_lines_mixed_add_and_delete_selection() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    create_add_delete_hunk_file(&ctx);

    let unstaged = ctx
        .diff_unstaged("multi.txt")
        .expect("diff_unstaged failed");
    let hunk0 = &unstaged[0].hunks[0];

    let mixed_indices: Vec<u32> = hunk0
        .lines
        .iter()
        .enumerate()
        .filter(|(_, l)| matches!(l.origin, DiffOrigin::Add | DiffOrigin::Delete))
        .map(|(i, _)| u32::try_from(i).unwrap_or(u32::MAX))
        .collect();
    assert!(
        mixed_indices.len() >= 2,
        "expected at least 2 add/delete lines for mixed selection"
    );

    ctx.stage_lines("multi.txt", 0, &mixed_indices)
        .expect("stage_lines failed");

    let staged = ctx.diff_staged("multi.txt").expect("diff_staged failed");
    assert!(!staged.is_empty(), "expected staged diff");
    let staged_hunk0 = &staged[0].hunks[0];
    let has_adds = staged_hunk0
        .lines
        .iter()
        .any(|l| matches!(l.origin, DiffOrigin::Add));
    let has_dels = staged_hunk0
        .lines
        .iter()
        .any(|l| matches!(l.origin, DiffOrigin::Delete));
    assert!(
        has_adds,
        "expected add lines in staged diff for mixed selection"
    );
    assert!(
        has_dels,
        "expected delete lines in staged diff for mixed selection"
    );
}

#[test]
fn stage_lines_refuses_a_shown_hunk_the_file_no_longer_has() {
    let (ctx, mut edited) = two_rewrites();
    let shown = ctx.shown_unstaged_hunk("two.txt", 1);
    let lines = [3, 4]; // the deletion and addition after three lines of context
    edited[24] = "line 25 rewritten again".to_string();
    std::fs::write(ctx.repo_path().join("two.txt"), joined(&edited)).unwrap();

    let err = ctx
        .stage_shown_lines("two.txt", &shown, &lines)
        .unwrap_err();

    assert_eq!(err.code, Code::StaleHunk);
    assert!(ctx.get_status().unwrap().staged.is_empty());
}

#[test]
fn stage_lines_works_on_untracked_file() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    // Create an untracked file
    std::fs::write(
        ctx.repo_path().join("new_file.txt"),
        "line 1\nline 2\nline 3\n",
    )
    .unwrap();

    let unstaged = ctx
        .diff_unstaged("new_file.txt")
        .expect("diff_unstaged failed");
    assert!(
        !unstaged.is_empty(),
        "expected unstaged diff for untracked file"
    );

    let add_indices: Vec<u32> = unstaged[0].hunks[0]
        .lines
        .iter()
        .enumerate()
        .filter(|(_, l)| matches!(l.origin, DiffOrigin::Add))
        .map(|(i, _)| u32::try_from(i).unwrap_or(u32::MAX))
        .collect();
    assert!(!add_indices.is_empty(), "expected add lines");

    // Stage only the first add line
    ctx.stage_lines("new_file.txt", 0, &[add_indices[0]])
        .expect("stage_lines should work on untracked files");

    let status = ctx.get_status().expect("get_status failed");
    assert!(
        status.staged.iter().any(|f| f.path == "new_file.txt"),
        "expected new_file.txt in staged list"
    );
}

#[test]
fn unstage_lines_unstages_selected_lines() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    create_add_delete_hunk_file(&ctx);

    // Stage entire file first
    ctx.stage_file("multi.txt").expect("stage_file failed");

    let staged = ctx.diff_staged("multi.txt").expect("diff_staged failed");
    assert!(!staged.is_empty(), "expected staged diff");
    let hunk0 = &staged[0].hunks[0];

    let add_indices: Vec<u32> = hunk0
        .lines
        .iter()
        .enumerate()
        .filter(|(_, l)| matches!(l.origin, DiffOrigin::Add))
        .map(|(i, _)| u32::try_from(i).unwrap_or(u32::MAX))
        .collect();
    assert!(
        !add_indices.is_empty(),
        "expected add lines in staged hunk 0"
    );

    ctx.unstage_lines("multi.txt", 0, &add_indices)
        .expect("unstage_lines failed");

    let unstaged_after = ctx
        .diff_unstaged("multi.txt")
        .expect("diff_unstaged failed");
    assert!(
        !unstaged_after.is_empty(),
        "expected unstaged diff after unstaging lines"
    );
    let has_adds_unstaged = unstaged_after[0]
        .hunks
        .iter()
        .flat_map(|h| &h.lines)
        .any(|l| matches!(l.origin, DiffOrigin::Add));
    assert!(
        has_adds_unstaged,
        "expected add lines in unstaged diff after unstaging"
    );
}

#[test]
fn discard_lines_removes_selected_add_lines_from_file() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    create_add_delete_hunk_file(&ctx);

    let unstaged = ctx
        .diff_unstaged("multi.txt")
        .expect("diff_unstaged failed");
    let hunk0 = &unstaged[0].hunks[0];

    let add_info: Vec<(u32, String)> = hunk0
        .lines
        .iter()
        .enumerate()
        .filter(|(_, l)| matches!(l.origin, DiffOrigin::Add))
        .map(|(i, l)| (u32::try_from(i).unwrap_or(u32::MAX), l.content.clone()))
        .collect();
    assert!(!add_info.is_empty(), "expected add lines in hunk 0");
    let add_indices: Vec<u32> = add_info.iter().map(|(i, _)| *i).collect();
    let add_contents: Vec<String> = add_info.iter().map(|(_, c)| c.clone()).collect();

    ctx.discard_lines("multi.txt", 0, &add_indices)
        .expect("discard_lines failed");

    let file_content = std::fs::read_to_string(ctx.repo_path().join("multi.txt")).unwrap();
    let file_lines: Vec<&str> = file_content.lines().collect();
    for content in &add_contents {
        let trimmed = content.trim();
        assert!(
            !file_lines.contains(&trimmed),
            "expected discarded add line '{trimmed}' to be gone from file"
        );
    }
}
