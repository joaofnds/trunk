#[cfg(unix)]
use trunk_git::error::Code;

use crate::common::context::TestContext;
use crate::staging::fixtures::files::committed;
use crate::staging::fixtures::index::staged_paths;
use crate::staging::fixtures::renames::staged_rename_with_one_edit_beside;

#[cfg(unix)]
fn committed_executable(path: &str, content: &str) -> TestContext {
    TestContext::builder()
        .with_file("README.md", "hello\n")
        .with_executable_file(path, content)
        .with_commit("add the files")
        .build()
}

#[cfg(unix)]
fn is_executable(path: &std::path::Path) -> bool {
    use std::os::unix::fs::PermissionsExt as _;

    std::fs::metadata(path).unwrap().permissions().mode() & 0o111 != 0
}

#[test]
fn unstaging_a_hunk_of_a_rename_between_paths_with_spaces_restores_the_old_path() {
    let ctx = staged_rename_with_one_edit_beside("util file.ts", "math util.ts", &[]);

    ctx.unstage_hunk("math util.ts", 0).unwrap();

    assert_eq!(staged_paths(&ctx), vec!["util file.ts".to_string()]);
}

#[test]
fn unstaging_a_hunk_of_a_rename_to_a_quoted_name_leaves_other_files_staged() {
    let ctx = staged_rename_with_one_edit_beside("util.ts", "\"x\"", &["x"]);

    ctx.unstage_hunk("\"x\"", 0).unwrap();

    assert_eq!(
        staged_paths(&ctx),
        vec!["util.ts".to_string(), "x".to_string()]
    );
}

#[test]
fn staging_a_hunk_of_a_file_whose_name_holds_a_newline_stages_it() {
    let ctx = committed("two\nlines.txt", "one\n");
    std::fs::write(ctx.repo_path().join("two\nlines.txt"), "one\ntwo\n").unwrap();

    ctx.stage_hunk("two\nlines.txt", 0).unwrap();

    assert_eq!(ctx.staged_content("two\nlines.txt"), "one\ntwo\n");
}

#[test]
fn staging_a_hunk_keeps_bytes_that_are_not_utf8() {
    let ctx = committed("notes.txt", "one\n");
    std::fs::write(ctx.repo_path().join("notes.txt"), b"one\ncaf\xe9\n").unwrap();

    ctx.stage_hunk("notes.txt", 0).unwrap();

    assert_eq!(ctx.staged_bytes("notes.txt"), b"one\ncaf\xe9\n");
}

#[test]
fn refuses_to_discard_a_byte_change_that_looks_identical_in_the_diff() {
    let ctx = committed("notes.txt", "one\n");
    let path = ctx.repo_path().join("notes.txt");
    std::fs::write(&path, b"one\ncaf\xe9\n").unwrap();
    let shown = ctx.shown_unstaged_hunk("notes.txt", 0);
    let edited = b"one\ncaf\xe8\n";
    std::fs::write(&path, edited).unwrap();

    let result = ctx.discard_shown_hunk("notes.txt", &shown);

    assert_eq!(result.unwrap_err().code, Code::StaleHunk);
    assert_eq!(std::fs::read(path).unwrap(), edited);
}

#[test]
fn refuses_to_unstage_a_byte_change_that_looks_identical_in_the_diff() {
    let ctx = committed("notes.txt", "one\n");
    let path = ctx.repo_path().join("notes.txt");
    std::fs::write(&path, b"one\ncaf\xe9\n").unwrap();
    ctx.stage_file("notes.txt").unwrap();
    let shown = ctx.shown_staged_hunk("notes.txt", 0);
    let edited = b"one\ncaf\xe8\n";
    std::fs::write(&path, edited).unwrap();
    ctx.stage_file("notes.txt").unwrap();

    let result = ctx.unstage_shown_hunk("notes.txt", &shown);

    assert_eq!(result.unwrap_err().code, Code::StaleHunk);
    assert_eq!(ctx.staged_bytes("notes.txt"), edited);
}

#[test]
fn discarding_a_hunk_restores_bytes_that_are_not_utf8() {
    let ctx = TestContext::builder()
        .with_binary_file("notes.txt", b"one\ncaf\xe9\n")
        .with_commit("add notes")
        .build();
    let file = ctx.repo_path().join("notes.txt");
    std::fs::write(&file, "one\n").unwrap();

    ctx.discard_hunk("notes.txt", 0).unwrap();

    assert_eq!(std::fs::read(&file).unwrap(), b"one\ncaf\xe9\n");
}

#[cfg(unix)]
#[test]
fn staging_a_hunk_of_an_executable_keeps_it_executable() {
    let ctx = committed_executable("run.sh", "echo one\n");
    std::fs::write(ctx.repo_path().join("run.sh"), "echo one\necho two\n").unwrap();

    ctx.stage_hunk("run.sh", 0).unwrap();

    assert_eq!(ctx.staged_mode("run.sh"), 0o100_755);
}

#[cfg(unix)]
#[test]
fn unstaging_a_hunk_of_an_executable_keeps_it_executable() {
    let ctx = committed_executable("run.sh", "echo one\n");
    std::fs::write(ctx.repo_path().join("run.sh"), "echo one\necho two\n").unwrap();
    ctx.stage_file("run.sh").unwrap();

    ctx.unstage_hunk("run.sh", 0).unwrap();

    assert_eq!(ctx.staged_mode("run.sh"), 0o100_755);
}

#[cfg(unix)]
#[test]
fn discarding_a_hunk_of_an_executable_keeps_it_executable() {
    let ctx = committed_executable("run.sh", "echo one\n");
    let file = ctx.repo_path().join("run.sh");
    std::fs::write(&file, "echo one\necho two\n").unwrap();

    ctx.discard_hunk("run.sh", 0).unwrap();

    assert_eq!(std::fs::read_to_string(&file).unwrap(), "echo one\n");
    assert!(is_executable(&file), "the discard kept the executable bits");
}
