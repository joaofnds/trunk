#[cfg(unix)]
use trunk_git::error::Code;
use trunk_git::test_repo::leave_out;
use trunk_lib::commands::staging::FileStatusType;

use crate::common::context::TestContext;
use crate::fixtures::index::{staged_paths, staged_rows};

/// A tracked symlink whose target does not exist. `Path::exists()` follows the
/// link and reports false, which reads as "the file was deleted".
#[cfg(unix)]
fn dangling_symlink_ctx() -> TestContext {
    let ctx = TestContext::builder()
        .with_file("real.txt", "content")
        .with_commit("Initial commit")
        .build();

    let link = ctx.repo_path().join("link");
    std::os::unix::fs::symlink("real.txt", &link).unwrap();
    {
        let repo = ctx.repo();
        let mut index = repo.index().unwrap();
        index.add_path(std::path::Path::new("link")).unwrap();
        index.write().unwrap();
        let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
        let sig = repo.signature().unwrap();
        let parent = repo.head().unwrap().peel_to_commit().unwrap();
        repo.commit(Some("HEAD"), &sig, &sig, "Add link", &tree, &[&parent])
            .unwrap();
    }

    std::fs::remove_file(&link).unwrap();
    std::os::unix::fs::symlink("gone.txt", &link).unwrap();

    ctx
}

#[test]
fn stage_file_moves_to_staged() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    std::fs::write(ctx.repo_path().join("README.md"), "staged content").unwrap();
    ctx.stage_file("README.md").expect("stage_file failed");

    let status = ctx.get_status().expect("get_status failed");
    assert!(
        !status.staged.is_empty(),
        "expected staged to be non-empty after staging"
    );
    assert!(
        status.staged.iter().any(|f| f.path == "README.md"),
        "expected README.md in staged list"
    );
}

#[test]
fn stage_file_handles_deleted_file() {
    let ctx = TestContext::builder()
        .with_file("to_delete.txt", "content")
        .with_commit("Initial commit")
        .build();

    // Delete the file from the working directory
    std::fs::remove_file(ctx.repo_path().join("to_delete.txt")).unwrap();

    // Staging a deleted file should succeed (stages the deletion)
    ctx.stage_file("to_delete.txt")
        .expect("stage_file should handle deleted files");

    let status = ctx.get_status().expect("get_status failed");
    assert!(
        status.staged.iter().any(|f| f.path == "to_delete.txt"),
        "expected to_delete.txt in staged list (deletion staged)"
    );
    assert!(
        !status.unstaged.iter().any(|f| f.path == "to_delete.txt"),
        "expected to_delete.txt NOT in unstaged list after staging deletion"
    );
}

#[test]
fn stage_all_stages_everything() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    std::fs::write(ctx.repo_path().join("README.md"), "modified for stage all").unwrap();
    std::fs::write(ctx.repo_path().join("new_for_all.txt"), "new content").unwrap();

    ctx.stage_all().expect("stage_all failed");

    let status = ctx.get_status().expect("get_status failed");
    assert!(
        status.staged.len() >= 2,
        "expected at least 2 entries in staged after stage_all, got {}",
        status.staged.len()
    );
    assert!(
        status.unstaged.is_empty(),
        "expected unstaged to be empty after stage_all"
    );
}

#[test]
fn stage_all_keeps_a_file_a_sparse_checkout_leaves_out() {
    let ctx = TestContext::builder()
        .with_file("kept.txt", "kept")
        .with_file("left-out.txt", "left out")
        .with_commit("base")
        .build();
    leave_out(&ctx.repo(), "left-out.txt");
    std::fs::write(ctx.repo_path().join("kept.txt"), "changed").unwrap();

    ctx.stage_all().unwrap();

    let staged = ctx.get_status().unwrap().staged;
    let paths: Vec<_> = staged.into_iter().map(|file| file.path).collect();
    assert_eq!(paths, ["kept.txt"]);
}

/// Stage All acts on the unstaged list. A conflicted file sits in its own list, where
/// marking it resolved first checks it for conflict markers, so Stage All must not
/// mark it resolved behind that check.
#[test]
fn stage_all_leaves_a_conflicted_file_unresolved() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("file.txt", "feature content")
        .with_commit("Feature commit")
        .checkout("main")
        .with_file("file.txt", "main content")
        .with_commit("Main commit")
        .with_conflict("feature")
        .build();
    std::fs::write(ctx.repo_path().join("notes.txt"), "new").unwrap();

    ctx.stage_all().unwrap();

    let status = ctx.get_status().unwrap();
    let conflicted: Vec<_> = status.conflicted.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(conflicted, ["file.txt"]);
    assert_eq!(staged_rows(&ctx), ["notes.txt"]);
}

#[test]
fn stage_files_stages_multiple_modified_files() {
    let ctx = TestContext::builder()
        .with_file("dir/a.txt", "a")
        .with_file("dir/b.txt", "b")
        .with_file("dir/c.txt", "c")
        .with_commit("Initial commit")
        .build();

    std::fs::write(ctx.repo_path().join("dir/a.txt"), "a modified").unwrap();
    std::fs::write(ctx.repo_path().join("dir/b.txt"), "b modified").unwrap();
    std::fs::write(ctx.repo_path().join("dir/c.txt"), "c modified").unwrap();

    ctx.stage_files(&["dir/a.txt", "dir/b.txt", "dir/c.txt"])
        .expect("stage_files failed");

    let status = ctx.get_status().expect("get_status failed");
    assert_eq!(status.staged.len(), 3, "expected 3 staged files");
    assert!(status.unstaged.is_empty(), "expected no unstaged files");
}

#[test]
fn stage_files_handles_mix_of_new_and_modified() {
    let ctx = TestContext::builder()
        .with_file("dir/existing.txt", "original")
        .with_commit("Initial commit")
        .build();

    std::fs::write(ctx.repo_path().join("dir/existing.txt"), "modified").unwrap();
    std::fs::write(ctx.repo_path().join("dir/new_file.txt"), "brand new").unwrap();

    ctx.stage_files(&["dir/existing.txt", "dir/new_file.txt"])
        .expect("stage_files failed");

    let status = ctx.get_status().expect("get_status failed");
    assert_eq!(status.staged.len(), 2, "expected 2 staged files");
    assert!(
        status.staged.iter().any(|f| f.path == "dir/existing.txt"),
        "expected dir/existing.txt in staged"
    );
    assert!(
        status.staged.iter().any(|f| f.path == "dir/new_file.txt"),
        "expected dir/new_file.txt in staged"
    );
}

#[test]
fn stage_files_handles_deleted_file() {
    let ctx = TestContext::builder()
        .with_file("dir/to_delete.txt", "content")
        .with_file("dir/keep.txt", "keep")
        .with_commit("Initial commit")
        .build();

    std::fs::remove_file(ctx.repo_path().join("dir/to_delete.txt")).unwrap();
    std::fs::write(ctx.repo_path().join("dir/keep.txt"), "modified").unwrap();

    ctx.stage_files(&["dir/to_delete.txt", "dir/keep.txt"])
        .expect("stage_files failed");

    let status = ctx.get_status().expect("get_status failed");
    assert_eq!(status.staged.len(), 2, "expected 2 staged files");
    assert!(
        status
            .staged
            .iter()
            .any(|f| f.path == "dir/to_delete.txt" && matches!(f.status, FileStatusType::Deleted)),
        "expected dir/to_delete.txt staged as deleted"
    );
}

#[test]
fn stage_files_empty_vec_is_noop() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    std::fs::write(ctx.repo_path().join("README.md"), "modified").unwrap();

    ctx.stage_files(&[])
        .expect("stage_files with empty vec should succeed");

    let status = ctx.get_status().expect("get_status failed");
    assert!(
        status.staged.is_empty(),
        "expected no staged files after empty stage_files"
    );
}

/// Staging stages a file's deletion only when the file is gone. A file under a
/// directory that will not open is still there, so staging it refuses and leaves the
/// index as it was.
#[cfg(unix)]
#[test]
fn staging_a_file_in_a_directory_that_will_not_open_stages_nothing() {
    use std::os::unix::fs::PermissionsExt as _;
    struct Unlock<'a>(&'a std::path::Path);
    impl Drop for Unlock<'_> {
        fn drop(&mut self) {
            let _ = std::fs::set_permissions(self.0, std::fs::Permissions::from_mode(0o755));
        }
    }
    let ctx = TestContext::builder()
        .with_file("d/a.txt", "1\n")
        .with_commit("add the file")
        .with_file("d/a.txt", "2\n")
        .build();
    let locked = ctx.repo_path().join("d");
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o600)).unwrap();
    let unlock = Unlock(&locked);

    let staged = ctx.stage_file("d/a.txt");
    drop(unlock);

    let err = staged.expect_err("staging a file it could not look at succeeded");
    assert_eq!(err.code, Code::IoError);
    assert_eq!(staged_rows(&ctx), Vec::<String>::new());
}

/// A file whose directory a file replaced is gone, so staging it stages its deletion.
#[test]
fn staging_a_file_whose_directory_a_file_replaced_stages_its_deletion() {
    let ctx = TestContext::builder()
        .with_file("d/a.txt", "1\n")
        .with_commit("add the file")
        .build();
    std::fs::remove_dir_all(ctx.repo_path().join("d")).unwrap();
    std::fs::write(ctx.repo_path().join("d"), "now a file\n").unwrap();

    ctx.stage_file("d/a.txt").unwrap();

    assert_eq!(staged_paths(&ctx), Vec::<String>::new());
}

#[cfg(unix)]
#[test]
fn staging_a_symlink_that_now_dangles_keeps_it_in_the_index() {
    let ctx = dangling_symlink_ctx();

    ctx.stage_file("link").expect("stage_file failed");

    let repo = ctx.repo();
    let entry = repo
        .index()
        .unwrap()
        .get_path(std::path::Path::new("link"), 0)
        .expect("link must stay in the index");
    let target = repo.find_blob(entry.id).unwrap();
    assert_eq!(target.content(), b"gone.txt");
}

#[cfg(unix)]
#[test]
fn staging_many_keeps_a_symlink_that_now_dangles_in_the_index() {
    let ctx = dangling_symlink_ctx();

    ctx.stage_files(&["link"]).expect("stage_files failed");

    let index = ctx.repo().index().unwrap();
    assert!(
        index.get_path(std::path::Path::new("link"), 0).is_some(),
        "link must stay in the index"
    );
}
