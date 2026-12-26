use std::collections::BTreeSet;
use std::ffi::OsString;
use std::io::Read as _;
use std::path::Path;

use trunk_git::error::Code;

use crate::common::conflicts::conflicted_file_txt;
#[cfg(unix)]
use crate::common::conflicts::conflicted_on;
use crate::common::context::TestContext;
use crate::fixtures::conflicts::{conflicted_file, record_both_sides_as};

#[test]
fn a_draft_written_while_another_git_holds_the_index_is_staged_by_an_edited_retry() {
    let ctx = conflicted_file_txt();
    let revision = ctx.get_merge_sides("file.txt").unwrap().revision;
    let lock = ctx.repo().path().join("index.lock");
    std::fs::File::create_new(&lock).unwrap();

    let refusal = ctx
        .save_merge_draft("file.txt", "approved draft", &revision)
        .unwrap_err();

    assert_eq!(refusal.code, Code::GitLocked);
    assert!(ctx.repo().index().unwrap().has_conflicts());
    assert_eq!(
        std::fs::read(ctx.repo_path().join("file.txt")).unwrap(),
        b"approved draft"
    );

    std::fs::remove_file(lock).unwrap();
    ctx.save_merge_draft(
        "file.txt",
        "edited retry",
        &refusal.working_revision.unwrap(),
    )
    .unwrap();

    assert!(!ctx.repo().index().unwrap().has_conflicts());
    assert_eq!(ctx.staged_bytes("file.txt"), b"edited retry");
}

#[test]
fn a_save_leaves_nothing_of_its_own_in_the_git_folder() {
    let ctx = conflicted_file_txt();
    let before = names_in(ctx.repo().path());

    ctx.save_merge_result("file.txt", "resolved").unwrap();

    assert_eq!(names_in(ctx.repo().path()), before);
}

fn names_in(folder: &Path) -> BTreeSet<OsString> {
    std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect()
}

#[test]
fn a_program_with_the_file_open_reads_the_resolution() {
    let ctx = conflicted_file_txt();
    let mut open = std::fs::File::open(ctx.repo_path().join("file.txt")).unwrap();

    ctx.save_merge_result("file.txt", "resolved").unwrap();

    let mut read = String::new();
    open.read_to_string(&mut read).unwrap();
    assert_eq!(read, "resolved");
}

#[test]
fn a_file_with_a_second_name_is_saved_under_both() {
    let ctx = conflicted_file_txt();
    let second = ctx.repo_path().join("second-name.txt");
    std::fs::hard_link(ctx.repo_path().join("file.txt"), &second).unwrap();

    ctx.save_merge_result("file.txt", "resolved").unwrap();

    assert_eq!(ctx.staged_bytes("file.txt"), b"resolved");
    assert_eq!(std::fs::read(second).unwrap(), b"resolved");
}

#[test]
fn a_binary_index_side_refuses_read_and_save_even_with_a_text_working_file() {
    let ctx = conflicted_file_txt();
    let repo = ctx.repo();
    let path = std::path::Path::new("file.txt");
    let working = std::fs::read(ctx.repo_path().join(path)).unwrap();
    let mut index = repo.index().unwrap();
    let binary = repo.blob(b"incoming\0version").unwrap();
    index
        .add(&git2::IndexEntry {
            id: binary,
            ..index.get_path(path, 3).unwrap()
        })
        .unwrap();
    index.write().unwrap();

    assert_eq!(
        ctx.get_merge_sides("file.txt").unwrap_err().code,
        Code::BinaryConflict
    );
    assert_eq!(
        ctx.save_merge_draft("file.txt", "chosen", "")
            .unwrap_err()
            .code,
        Code::BinaryConflict
    );
    assert_eq!(std::fs::read(ctx.repo_path().join(path)).unwrap(), working);
    assert_eq!(repo.index().unwrap().get_path(path, 3).unwrap().id, binary);
    assert_eq!(
        repo.index()
            .unwrap()
            .iter()
            .filter(|entry| entry.path == b"file.txt")
            .count(),
        3
    );
}

#[cfg(unix)]
#[test]
fn stage_all_stages_a_utf8_sibling_of_a_non_utf8_conflict_path() {
    use std::os::unix::ffi::OsStrExt;
    let ctx = conflicted_file_txt();
    let repo = ctx.repo();
    let mut index = repo.index().unwrap();
    let name = b"version-\xff.txt";
    let file = std::path::Path::new(std::ffi::OsStr::from_bytes(name));
    let text = std::path::Path::new("file.txt");
    for stage in 1..=3 {
        index
            .add(&git2::IndexEntry {
                path: name.to_vec(),
                ..index.get_path(text, stage).unwrap()
            })
            .unwrap();
    }
    index.write().unwrap();
    let sibling = "version-�.txt";
    std::fs::write(ctx.repo_path().join(sibling), "new file").unwrap();

    ctx.stage_all().unwrap();

    index.read(true).unwrap();
    assert_eq!(ctx.staged_bytes(sibling), b"new file");
    assert!(index.get_path(file, 0).is_none());
    let recorded = |path| [1, 2, 3].map(|stage| index.get_path(path, stage).unwrap().id);
    assert_eq!(recorded(file), recorded(text));
}

#[test]
fn save_merge_result_refuses_a_conflict_between_two_links() {
    let ctx = conflicted_file_txt();
    record_both_sides_as(&ctx, "file.txt", 0o120_000);
    let before = std::fs::read(ctx.repo_path().join("file.txt")).unwrap();

    let err = ctx.save_merge_result("file.txt", "resolved").unwrap_err();

    assert_eq!(err.code, Code::LinkConflict);
    assert_eq!(
        std::fs::read(ctx.repo_path().join("file.txt")).unwrap(),
        before,
        "a refused save must not write the path"
    );
}

#[test]
fn save_merge_result_writes_and_stages() {
    let ctx = conflicted_file_txt();

    let result = ctx.save_merge_result("file.txt", "resolved content");
    assert!(result.is_ok(), "expected Ok, got: {result:?}");

    let content = std::fs::read_to_string(ctx.repo_path().join("file.txt")).unwrap();
    assert_eq!(
        content, "resolved content",
        "file on disk should contain resolved content"
    );

    let repo = ctx.repo();
    let index = repo.index().unwrap();
    assert!(
        !index.has_conflicts(),
        "index should have no conflicts after staging"
    );
    assert_eq!(ctx.staged_content("file.txt"), "resolved content");
}

#[cfg(unix)]
#[test]
fn save_merge_result_preserves_a_link_that_replaced_the_working_copy() {
    let ctx = conflicted_file_txt();
    let revision = ctx.get_merge_sides("file.txt").unwrap().revision;
    let outside = tempfile::tempdir().unwrap();
    let secret = outside.path().join("secret.txt");
    std::fs::write(&secret, "secret").unwrap();
    let file = ctx.repo_path().join("file.txt");
    std::fs::remove_file(&file).unwrap();
    std::os::unix::fs::symlink(&secret, &file).unwrap();

    let err = ctx
        .save_merge_draft("file.txt", "resolved content", &revision)
        .unwrap_err();
    assert_eq!(err.code, Code::ConflictChanged);
    assert_eq!(std::fs::read_to_string(&secret).unwrap(), "secret");
    assert!(file.is_symlink());
    assert!(ctx.repo().index().unwrap().has_conflicts());
}

#[cfg(unix)]
#[test]
fn save_merge_result_says_why_the_working_copy_cannot_be_read() {
    use std::os::unix::fs::PermissionsExt as _;

    let ctx = conflicted_file_txt();
    let revision = ctx.get_merge_sides("file.txt").unwrap().revision;
    let file = ctx.repo_path().join("file.txt");
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o000)).unwrap();

    let err = ctx
        .save_merge_draft("file.txt", "resolved content", &revision)
        .unwrap_err();

    assert_eq!(err.code, Code::IoError);
    assert_eq!(err.message, "file.txt: Permission denied (os error 13)");
}

#[cfg(unix)]
#[test]
fn save_merge_result_refuses_a_file_inside_a_linked_directory() {
    let ctx = conflicted_on("dir/file.txt");
    let revision = ctx.get_merge_sides("dir/file.txt").unwrap().revision;
    let outside = tempfile::tempdir().unwrap();
    std::fs::write(outside.path().join("file.txt"), "secret").unwrap();
    let dir = ctx.repo_path().join("dir");
    std::fs::remove_dir_all(&dir).unwrap();
    std::os::unix::fs::symlink(outside.path(), &dir).unwrap();

    let err = ctx
        .save_merge_draft("dir/file.txt", "resolved content", &revision)
        .unwrap_err();

    assert_eq!(err.code, Code::ConflictChanged);
    assert_eq!(
        std::fs::read_to_string(outside.path().join("file.txt")).unwrap(),
        "secret"
    );
}

#[test]
fn save_merge_result_refuses_a_conflict_where_one_side_deleted_the_file() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_removed_file("file.txt")
        .with_commit("Delete the file")
        .checkout("main")
        .with_file("file.txt", "main content")
        .with_commit("Main commit")
        .with_conflict("feature")
        .build();

    let err = ctx.save_merge_result("file.txt", "").unwrap_err();

    assert_eq!(err.code, Code::DeleteConflict);
    let kept = std::fs::read_to_string(ctx.repo_path().join("file.txt")).unwrap();
    assert_eq!(
        kept, "main content",
        "a refused save must not write the file"
    );
    assert_eq!(
        ctx.get_merge_sides("file.txt").unwrap_err().code,
        Code::DeleteConflict,
        "a refused save must leave the conflict in the index"
    );
}

#[test]
fn save_merge_result_refuses_once_the_conflict_is_gone() {
    let ctx = conflicted_file_txt();

    ctx.merge_abort().unwrap();

    let err = ctx
        .save_merge_result("file.txt", "resolved content")
        .unwrap_err();

    assert_eq!(err.code, Code::NotConflicted);
    let restored = std::fs::read_to_string(ctx.repo_path().join("file.txt")).unwrap();
    assert_eq!(
        restored, "main content",
        "the abort's restored content must survive a stale save"
    );
}

#[test]
fn save_merge_result_keeps_the_resolution_while_another_writer_stages_meanwhile() {
    let mut ctx = conflicted_file();

    ctx.act_while_another_writer_stages("a.txt", |ctx| {
        ctx.save_merge_result("file.txt", "resolved content")
    })
    .expect("save_merge_result failed");

    let index = ctx.repo().index().unwrap();
    assert!(!index.has_conflicts(), "the conflict came back");
    assert!(
        index.get_path(std::path::Path::new("a.txt"), 0).is_some(),
        "the other writer's file was lost"
    );
}
