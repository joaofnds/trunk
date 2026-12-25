use trunk_git::error::Code;
use trunk_lib::merge_editor::{self, MarkConfirmation};

use crate::common::conflicts::conflicted_file_txt;
use crate::common::context::TestContext;
use crate::fixtures::conflicts::conflicted_file;
use crate::fixtures::conflicts::conflicted_files;
use crate::fixtures::conflicts::record_both_sides_as;

fn prepare_mark(ctx: &TestContext, paths: &[&str]) -> MarkConfirmation {
    MarkConfirmation::read(
        &ctx.repo(),
        &paths.iter().map(|p| (*p).to_owned()).collect::<Vec<_>>(),
    )
    .unwrap()
}

fn mark(
    ctx: &TestContext,
    confirmation: &MarkConfirmation,
) -> Result<(), trunk_git::error::TrunkError> {
    merge_editor::mark_resolved(&ctx.repo(), &confirmation.files)
}

#[cfg(unix)]
#[test]
fn mark_keeps_the_conflict_when_its_clean_filter_changes_configuration() {
    let ctx = conflicted_file_txt();
    std::fs::write(ctx.repo_path().join("file.txt"), "chosen\n").unwrap();
    std::fs::write(
        ctx.repo_path().join(".gitattributes"),
        "file.txt filter=change-rules\n",
    )
    .unwrap();
    ctx.repo()
        .config()
        .unwrap()
        .set_str(
            "filter.change-rules.clean",
            "git config filter.change-rules.clean 'tr a-z A-Z' && cat",
        )
        .unwrap();
    let confirmation = prepare_mark(&ctx, &["file.txt"]);

    let error = mark(&ctx, &confirmation).unwrap_err();

    assert_eq!(error.code, Code::StageFailed);
    assert!(ctx.repo().index().unwrap().has_conflicts());
    mark(&ctx, &prepare_mark(&ctx, &["file.txt"])).unwrap();
    assert_eq!(ctx.staged_bytes("file.txt"), b"CHOSEN\n");
}

#[test]
fn approving_a_marker_warning_cannot_stage_an_unrelated_edit_after_external_resolution() {
    let ctx = conflicted_file();
    let confirmation = prepare_mark(&ctx, &["file.txt"]);
    assert_eq!(confirmation.marked, ["file.txt"]);
    ctx.merge_abort().unwrap();
    std::fs::write(ctx.repo_path().join("file.txt"), b"unrelated edit").unwrap();

    assert_eq!(
        mark(&ctx, &confirmation).unwrap_err().code,
        Code::NotConflicted
    );
    assert_eq!(ctx.staged_bytes("file.txt"), b"main content");
    assert_eq!(
        std::fs::read(ctx.repo_path().join("file.txt")).unwrap(),
        b"unrelated edit"
    );
}

#[test]
fn changing_one_file_rejects_the_whole_confirmed_conflict_batch() {
    let ctx = conflicted_files(&["a", "b"]);
    let confirmation = prepare_mark(&ctx, &["a", "b"]);
    assert_eq!(confirmation.marked, ["a", "b"]);
    std::fs::write(ctx.repo_path().join("b"), "external replacement").unwrap();

    assert_eq!(
        mark(&ctx, &confirmation).unwrap_err().code,
        Code::ConflictChanged
    );
    let repo = ctx.repo();
    assert_eq!(repo.index().unwrap().conflicts().unwrap().count(), 2);

    let reviewed = prepare_mark(&ctx, &["a", "b"]);
    mark(&ctx, &reviewed).unwrap();
    assert_eq!(ctx.staged_bytes("b"), b"external replacement");
    assert!(!ctx.repo().index().unwrap().has_conflicts());
}

#[test]
fn marking_the_confirmed_deletion_removes_all_conflict_stages() {
    let ctx = conflicted_file_txt();
    std::fs::remove_file(ctx.repo_path().join("file.txt")).unwrap();

    let confirmation = prepare_mark(&ctx, &["file.txt"]);
    assert_eq!(confirmation.marked, Vec::<String>::new());
    mark(&ctx, &confirmation).unwrap();

    let index = ctx.repo().index().unwrap();
    assert!(!index.has_conflicts());
    assert!(
        index
            .get_path(std::path::Path::new("file.txt"), 0)
            .is_none()
    );
}

#[cfg(unix)]
#[test]
fn marking_a_link_stages_the_target_bytes_without_filtering() {
    let ctx = conflicted_file_txt();
    record_both_sides_as(&ctx, "file.txt", 0o120_000);
    let path = ctx.repo_path().join("file.txt");
    std::fs::remove_file(&path).unwrap();
    std::os::unix::fs::symlink("missing target", path).unwrap();
    std::fs::write(
        ctx.repo_path().join(".gitattributes"),
        "file.txt filter=upper\n",
    )
    .unwrap();
    ctx.repo()
        .config()
        .unwrap()
        .set_str("filter.upper.clean", "tr a-z A-Z")
        .unwrap();

    let confirmation = prepare_mark(&ctx, &["file.txt"]);
    assert_eq!(confirmation.marked, Vec::<String>::new());
    mark(&ctx, &confirmation).unwrap();

    assert_eq!(ctx.staged_bytes("file.txt"), b"missing target");
    assert_eq!(ctx.staged_mode("file.txt"), 0o120_000);
}

#[test]
fn marking_a_link_checked_out_as_a_plain_file_stages_a_link_when_symlinks_are_disabled() {
    let ctx = conflicted_file_txt();
    record_both_sides_as(&ctx, "file.txt", 0o120_000);
    std::fs::write(ctx.repo_path().join("file.txt"), "target").unwrap();
    ctx.repo()
        .config()
        .unwrap()
        .set_bool("core.symlinks", false)
        .unwrap();

    let confirmation = prepare_mark(&ctx, &["file.txt"]);
    mark(&ctx, &confirmation).unwrap();

    assert_eq!(ctx.staged_bytes("file.txt"), b"target");
    assert_eq!(ctx.staged_mode("file.txt"), 0o120_000);
}

#[test]
fn marking_a_file_keeps_the_current_executable_mode_when_filemode_is_disabled() {
    let ctx = conflicted_file_txt();
    record_both_sides_as(&ctx, "file.txt", 0o100_755);
    std::fs::write(ctx.repo_path().join("file.txt"), "chosen").unwrap();
    ctx.repo()
        .config()
        .unwrap()
        .set_bool("core.filemode", false)
        .unwrap();

    let confirmation = prepare_mark(&ctx, &["file.txt"]);
    mark(&ctx, &confirmation).unwrap();

    assert_eq!(ctx.staged_mode("file.txt"), 0o100_755);
}

#[cfg(unix)]
#[test]
fn marking_the_working_file_runs_its_clean_filter_with_the_confirmed_bytes() {
    let ctx = conflicted_file_txt();
    std::fs::write(
        ctx.repo_path().join(".gitattributes"),
        "file.txt filter=upper\n",
    )
    .unwrap();
    ctx.repo()
        .config()
        .unwrap()
        .set_str("filter.upper.clean", "tr a-z A-Z")
        .unwrap();
    std::fs::write(ctx.repo_path().join("file.txt"), "chosen text").unwrap();

    let confirmation = prepare_mark(&ctx, &["file.txt"]);
    mark(&ctx, &confirmation).unwrap();

    assert_eq!(ctx.staged_bytes("file.txt"), b"CHOSEN TEXT");
    assert_eq!(
        std::fs::read(ctx.repo_path().join("file.txt")).unwrap(),
        b"chosen text"
    );
}

#[test]
fn marking_several_files_stages_what_each_one_holds() {
    let files = ["a", "b", "c", "d"];
    let ctx = conflicted_files(&files);
    std::fs::write(ctx.repo_path().join("a"), "first").unwrap();
    std::fs::remove_file(ctx.repo_path().join("b")).unwrap();
    std::fs::write(ctx.repo_path().join("c"), "third").unwrap();
    std::fs::write(ctx.repo_path().join("d"), "fourth").unwrap();

    let confirmation = prepare_mark(&ctx, &files);
    mark(&ctx, &confirmation).unwrap();

    assert_eq!(
        ["a", "c", "d"].map(|path| ctx.staged_content(path)),
        ["first", "third", "fourth"]
    );
}

#[test]
fn marking_a_file_kept_in_another_encoding_stages_it_as_utf_8() {
    let ctx = conflicted_file_txt();
    std::fs::write(
        ctx.repo_path().join(".gitattributes"),
        "file.txt working-tree-encoding=ISO-8859-1\n",
    )
    .unwrap();
    std::fs::write(ctx.repo_path().join("file.txt"), b"caf\xe9\n").unwrap();

    let confirmation = prepare_mark(&ctx, &["file.txt"]);
    mark(&ctx, &confirmation).unwrap();

    assert_eq!(ctx.staged_bytes("file.txt"), "café\n".as_bytes());
}

#[test]
fn replacing_a_confirmed_file_with_an_identical_copy_requires_new_confirmation() {
    let ctx = conflicted_file_txt();
    let confirmation = prepare_mark(&ctx, &["file.txt"]);
    let path = ctx.repo_path().join("file.txt");
    let replacement = ctx.repo_path().join("replacement");
    std::fs::copy(&path, &replacement).unwrap();
    std::fs::rename(replacement, path).unwrap();

    assert_eq!(
        mark(&ctx, &confirmation).unwrap_err().code,
        Code::ConflictChanged
    );
    assert!(ctx.repo().index().unwrap().has_conflicts());
}

#[test]
fn telling_git_not_to_merge_a_confirmed_file_requires_new_confirmation() {
    let ctx = conflicted_file_txt();
    let confirmation = prepare_mark(&ctx, &["file.txt"]);
    std::fs::write(ctx.repo_path().join(".gitattributes"), "file.txt -merge\n").unwrap();

    let error = mark(&ctx, &confirmation).unwrap_err();

    assert_eq!(error.code, Code::ConflictChanged);
}

#[test]
fn the_confirmation_lists_a_file_that_still_holds_the_merge_markers() {
    let ctx = conflicted_file();

    let found = prepare_mark(&ctx, &["file.txt"]).marked;

    assert_eq!(found, vec!["file.txt".to_string()]);
}

#[test]
fn the_confirmation_omits_a_file_whose_markers_were_edited_out() {
    let ctx = conflicted_file();
    std::fs::write(ctx.repo_path().join("file.txt"), "main content\n").unwrap();

    let found = prepare_mark(&ctx, &["file.txt"]).marked;

    assert_eq!(found, Vec::<String>::new());
}

#[test]
fn the_confirmation_omits_a_file_that_was_deleted() {
    let ctx = conflicted_file();
    std::fs::remove_file(ctx.repo_path().join("file.txt")).unwrap();

    let found = prepare_mark(&ctx, &["file.txt"]).marked;

    assert_eq!(found, Vec::<String>::new());
}

#[test]
fn the_confirmation_lists_a_file_holding_markers_of_the_size_the_attributes_set() {
    let ctx = conflicted_file();
    std::fs::write(
        ctx.repo_path().join(".gitattributes"),
        "file.txt conflict-marker-size=9\n",
    )
    .unwrap();
    std::fs::write(
        ctx.repo_path().join("file.txt"),
        "<<<<<<<<< HEAD\nmain content\n=========\nfeature content\n>>>>>>>>> feature\n",
    )
    .unwrap();

    let found = prepare_mark(&ctx, &["file.txt"]).marked;

    assert_eq!(found, vec!["file.txt".to_string()]);
}

/// A Markdown heading underlined with `=======` is not a conflict, so only a
/// file holding the opening and closing markers too is listed.
#[test]
fn the_confirmation_omits_a_file_with_only_a_separator_line() {
    let ctx = conflicted_file();
    std::fs::write(ctx.repo_path().join("file.txt"), "Title\n=======\n").unwrap();

    let found = prepare_mark(&ctx, &["file.txt"]).marked;

    assert_eq!(found, Vec::<String>::new());
}
