#[cfg(unix)]
use trunk_git::error::Code;
use trunk_lib::commands::staging::{DirtyCounts, FileStatusType, WorkingTreeStatus};

use crate::common::context::TestContext;
use crate::staging::fixtures::renames::staged_rename_with_one_edit;

#[test]
fn modified_file_shows_in_unstaged_status() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    std::fs::write(ctx.repo_path().join("README.md"), "modified content").unwrap();

    let status = ctx.get_status().expect("get_status failed");
    assert!(
        !status.unstaged.is_empty(),
        "expected unstaged to be non-empty"
    );
    assert!(status.staged.is_empty(), "expected staged to be empty");
}

#[test]
fn get_status_names_a_bare_repository_as_having_no_working_tree() {
    let dir = tempfile::tempdir().unwrap();
    let bare = git2::Repository::init_bare(dir.path()).unwrap();

    let error = WorkingTreeStatus::read(&bare).unwrap_err();

    assert_eq!(error.code, Code::GitBareRepo);
}

#[test]
fn new_file_shows_as_new_in_unstaged() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    std::fs::write(ctx.repo_path().join("brand_new.txt"), "new content").unwrap();

    let status = ctx.get_status().expect("get_status failed");
    let has_new = status
        .unstaged
        .iter()
        .any(|f| matches!(f.status, FileStatusType::New));
    assert!(
        has_new,
        "expected at least one entry with status New in unstaged"
    );
}

#[test]
fn modified_tracked_file_shows_as_modified_in_unstaged() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    std::fs::write(ctx.repo_path().join("README.md"), "modified hello").unwrap();

    let status = ctx.get_status().expect("get_status failed");
    let has_modified = status
        .unstaged
        .iter()
        .any(|f| matches!(f.status, FileStatusType::Modified));
    assert!(
        has_modified,
        "expected at least one entry with status Modified in unstaged"
    );
}

#[test]
fn dirty_counts_includes_untracked() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    std::fs::write(ctx.repo_path().join("untracked_new.txt"), "brand new").unwrap();

    let status = ctx.get_status().expect("get_status failed");
    assert!(
        !status.unstaged.is_empty(),
        "expected unstaged non-empty for untracked file"
    );
}

#[test]
fn dirty_counts_buckets_each_path_once() {
    let ctx = TestContext::builder()
        .with_file("mod.txt", "original")
        .with_file("del.txt", "to delete")
        .with_commit("Initial commit")
        .build();

    // new.txt: untracked → new bucket
    std::fs::write(ctx.repo_path().join("new.txt"), "fresh").unwrap();
    // del.txt: removed from working tree → deleted bucket
    std::fs::remove_file(ctx.repo_path().join("del.txt")).unwrap();
    // mod.txt: staged AND modified again. It is both INDEX_MODIFIED and
    // WT_MODIFIED, so union counting (staged + unstaged) double-counts it, but
    // the priority buckets must count it exactly once (modified).
    std::fs::write(ctx.repo_path().join("mod.txt"), "staged change").unwrap();
    ctx.stage_file("mod.txt").expect("stage_file failed");
    std::fs::write(ctx.repo_path().join("mod.txt"), "second change").unwrap();

    let c = DirtyCounts::read(&ctx.repo()).expect("get_dirty_counts failed");

    assert_eq!(c.modified, 1, "mod.txt counted once in modified");
    assert_eq!(c.new, 1, "new.txt in new bucket");
    assert_eq!(c.deleted, 1, "del.txt in deleted bucket");
    assert_eq!(c.renamed, 0);
    assert_eq!(c.typechange, 0);
    assert_eq!(c.conflicted, 0);

    // Three distinct dirty paths; buckets sum to the distinct count even though
    // union counting (staged + unstaged) would over-count mod.txt.
    let bucket_sum = c.modified + c.new + c.deleted + c.renamed + c.typechange + c.conflicted;
    assert_eq!(bucket_sum, 3, "buckets sum to distinct dirty paths");
    assert_eq!(
        c.staged + c.unstaged,
        4,
        "union counting double-counts the staged+remodified path"
    );
}

#[test]
fn dirty_counts_conflicted_path_goes_to_conflicted_bucket() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "original")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("file.txt", "feature version")
        .with_commit("Feature change")
        .checkout("main")
        .with_file("file.txt", "main version")
        .with_commit("Main change")
        .with_conflict("feature")
        .build();

    let c = DirtyCounts::read(&ctx.repo()).expect("get_dirty_counts failed");

    assert!(c.conflicted >= 1, "conflicted file counted as conflicted");
    // Conflicted sits at the top of the priority chain, so the conflicted path
    // must not also land in the modified bucket.
    assert_eq!(
        c.modified, 0,
        "conflicted path excluded from modified bucket"
    );
}

/// The staging list pairs a staged rename into one entry, so the counts the graph's
/// uncommitted-changes row shows must too, or the two views of one tree disagree.
#[test]
fn dirty_counts_count_a_staged_rename_once_as_renamed() {
    let ctx = staged_rename_with_one_edit();

    let c = DirtyCounts::read(&ctx.repo()).expect("get_dirty_counts failed");

    assert_eq!(
        (c.staged, c.renamed, c.new, c.deleted),
        (1, 1, 0, 0),
        "one staged rename is one staged, renamed file"
    );
}

/// libgit2 marks a staged rename that also changed the file both renamed and modified,
/// and the list names it by its rename, as the counts beside it do.
#[test]
fn the_staging_list_names_a_staged_rename_with_an_edit_renamed() {
    let ctx = staged_rename_with_one_edit();

    let staged = ctx.get_status().unwrap().staged;

    let shown: Vec<(&str, Option<&str>, bool)> = staged
        .iter()
        .map(|file| {
            (
                file.path.as_str(),
                file.old_path.as_deref(),
                matches!(file.status, FileStatusType::Renamed),
            )
        })
        .collect();
    assert_eq!(shown, [("math-util.ts", Some("util.ts"), true)]);
}

#[test]
fn conflicted_binary_file_is_reported_as_binary() {
    let ctx = TestContext::builder()
        .with_binary_file("image.png", b"\x89PNG\r\n\x1a\n\x00\x00\xff\xfeBASE")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_binary_file("image.png", b"\x89PNG\r\n\x1a\n\x00\x00\xff\xfeTHEM")
        .with_commit("Feature commit")
        .checkout("main")
        .with_binary_file("image.png", b"\x89PNG\r\n\x1a\n\x00\x00\xff\xfeOURS")
        .with_commit("Main commit")
        .with_conflict("feature")
        .build();

    let status = ctx.get_status().expect("get_status failed");

    let entry = status
        .conflicted
        .iter()
        .find(|f| f.path == "image.png")
        .expect("image.png should be conflicted");
    assert!(
        entry.is_binary,
        "a conflicted PNG must not be reported as text"
    );
}
