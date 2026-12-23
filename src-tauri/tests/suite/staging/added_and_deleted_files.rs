#[cfg(target_os = "macos")]
use trunk_git::error::Code;
#[cfg(unix)]
use trunk_git::test_repo::make_executable;

#[cfg(target_os = "macos")]
use crate::staging::fixtures::editor::{open_draft, save_again};
use crate::staging::fixtures::files::committed;
use crate::staging::fixtures::index::staged_paths;

#[cfg(unix)]
#[test]
fn staging_a_hunk_of_an_untracked_executable_stages_it_executable() {
    let ctx = committed("README.md", "hello\n");
    let file = ctx.repo_path().join("run.sh");
    std::fs::write(&file, "echo one\n").unwrap();
    make_executable(&file);

    ctx.stage_hunk("run.sh", 0).unwrap();

    assert_eq!(ctx.staged_mode("run.sh"), 0o100_755);
}

#[test]
fn staging_the_hunk_of_a_deleted_file_stages_its_deletion() {
    let ctx = committed("gone.txt", "a\nb\n");
    std::fs::remove_file(ctx.repo_path().join("gone.txt")).unwrap();

    ctx.stage_hunk("gone.txt", 0).unwrap();

    assert_eq!(staged_paths(&ctx), vec!["README.md".to_string()]);
}

#[test]
fn staging_some_lines_of_a_deleted_file_stages_only_their_removal() {
    let ctx = committed("gone.txt", "a\nb\n");
    std::fs::remove_file(ctx.repo_path().join("gone.txt")).unwrap();

    ctx.stage_lines("gone.txt", 0, &[0]).unwrap();

    assert_eq!(ctx.staged_content("gone.txt"), "b\n");
}

#[test]
fn discarding_the_hunk_of_a_deleted_file_restores_it() {
    let ctx = committed("gone.txt", "a\nb\n");
    let file = ctx.repo_path().join("gone.txt");
    std::fs::remove_file(&file).unwrap();

    ctx.discard_hunk("gone.txt", 0).unwrap();

    assert_eq!(std::fs::read_to_string(&file).unwrap(), "a\nb\n");
}

#[test]
fn unstaging_the_hunk_of_a_staged_new_file_leaves_it_untracked() {
    let ctx = committed("README.md", "hello\n");
    let file = ctx.repo_path().join("new.txt");
    std::fs::write(&file, "a\nb\n").unwrap();
    ctx.stage_file("new.txt").unwrap();

    ctx.unstage_hunk("new.txt", 0).unwrap();

    assert_eq!(staged_paths(&ctx), vec!["README.md".to_string()]);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "a\nb\n");
}

#[test]
fn unstaging_some_lines_of_a_staged_new_file_keeps_the_rest_staged() {
    let ctx = committed("README.md", "hello\n");
    std::fs::write(ctx.repo_path().join("new.txt"), "a\nb\n").unwrap();
    ctx.stage_file("new.txt").unwrap();

    ctx.unstage_lines("new.txt", 0, &[0]).unwrap();

    assert_eq!(ctx.staged_content("new.txt"), "b\n");
}

#[test]
fn unstaging_the_hunk_of_a_staged_deletion_stages_the_file_again() {
    let ctx = committed("gone.txt", "a\nb\n");
    std::fs::remove_file(ctx.repo_path().join("gone.txt")).unwrap();
    ctx.stage_file("gone.txt").unwrap();

    ctx.unstage_hunk("gone.txt", 0).unwrap();

    assert_eq!(ctx.staged_content("gone.txt"), "a\nb\n");
}

#[test]
fn discarding_the_hunk_of_an_untracked_file_deletes_it() {
    let ctx = committed("README.md", "hello\n");
    let file = ctx.repo_path().join("scratch.txt");
    std::fs::write(&file, "a\nb\n").unwrap();

    ctx.discard_hunk("scratch.txt", 0).unwrap();

    assert!(!file.exists(), "the untracked file is gone");
}

#[cfg(target_os = "macos")]
#[test]
fn discarding_an_untracked_hunk_preserves_an_open_editors_next_save() {
    let ctx = committed("README.md", "hello\n");
    let path = ctx.repo_path().join("draft.txt");
    let editor = open_draft(&path, "shown\n");

    let result = ctx.discard_hunk("draft.txt", 0);
    save_again(editor);

    assert_eq!(result.unwrap_err().code, Code::LineApplyFailed);
    assert_eq!(std::fs::read(&path).unwrap(), b"shown\nlater\n");

    ctx.discard_hunk("draft.txt", 0).unwrap();
    assert!(!path.exists());
}
