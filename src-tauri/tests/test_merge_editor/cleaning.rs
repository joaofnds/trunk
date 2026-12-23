#[cfg(unix)]
use trunk_git::error::Code;

#[cfg(unix)]
use crate::common::context::TestContext;
use crate::fixtures::conflicts::{conflicted_file_txt, record_both_sides_as};

#[test]
fn the_approved_working_text_uses_the_paths_git_clean_conversion_when_staged() {
    let ctx = conflicted_file_txt();
    std::fs::write(
        ctx.repo_path().join(".gitattributes"),
        "file.txt text eol=crlf\n",
    )
    .unwrap();

    ctx.save_merge_result("file.txt", "chosen\r\n").unwrap();

    assert_eq!(
        std::fs::read(ctx.repo_path().join("file.txt")).unwrap(),
        b"chosen\r\n"
    );
    let repo = ctx.repo();
    let index = repo.index().unwrap();
    let entry = index.get_path(std::path::Path::new("file.txt"), 0).unwrap();
    assert_eq!(repo.find_blob(entry.id).unwrap().content(), b"chosen\n");
}

#[test]
fn a_staged_resolution_keeps_the_current_executable_mode_when_filemode_is_disabled() {
    let ctx = conflicted_file_txt();
    record_both_sides_as(&ctx, "file.txt", 0o100_755);
    ctx.repo()
        .config()
        .unwrap()
        .set_bool("core.filemode", false)
        .unwrap();

    ctx.save_merge_result("file.txt", "edited").unwrap();

    assert_eq!(ctx.staged_mode("file.txt"), 0o100_755);
}

#[cfg(unix)]
#[test]
fn a_configured_clean_filter_receives_the_approved_draft() {
    let ctx = conflicted_file_txt();
    ctx.repo()
        .config()
        .unwrap()
        .set_str("filter.uppercase.clean", "tr a-z A-Z")
        .unwrap();
    std::fs::write(
        ctx.repo_path().join(".gitattributes"),
        "file.txt filter=uppercase\n",
    )
    .unwrap();

    ctx.save_merge_result("file.txt", "approved\n").unwrap();

    assert_eq!(ctx.staged_bytes("file.txt"), b"APPROVED\n");
    assert_eq!(
        std::fs::read(ctx.repo_path().join("file.txt")).unwrap(),
        b"approved\n"
    );
}

#[cfg(unix)]
#[test]
fn a_clean_filter_can_stage_an_independent_file_before_index_publication() {
    let ctx = conflicted_file_txt();
    std::fs::write(ctx.repo_path().join("notes"), "independent").unwrap();
    std::fs::write(
        ctx.repo_path().join(".gitattributes"),
        "file.txt filter=stage-notes\n",
    )
    .unwrap();
    let mut config = ctx.repo().config().unwrap();
    config
        .set_bool("filter.stage-notes.required", true)
        .unwrap();
    config
        .set_str("filter.stage-notes.clean", "git add -- notes && cat")
        .unwrap();

    ctx.save_merge_result("file.txt", "chosen").unwrap();

    assert_eq!(ctx.staged_bytes("notes"), b"independent");
    assert_eq!(ctx.staged_bytes("file.txt"), b"chosen");
}

#[cfg(unix)]
#[test]
fn a_working_edit_during_cleaning_is_preserved_without_a_stale_retry_revision() {
    let ctx = conflicted_file_txt();
    std::fs::write(
        ctx.repo_path().join(".gitattributes"),
        "file.txt filter=late-edit\n",
    )
    .unwrap();
    ctx.repo()
        .config()
        .unwrap()
        .set_str(
            "filter.late-edit.clean",
            "printf 'new edit' > file.txt && cat",
        )
        .unwrap();

    let error = ctx.save_merge_result("file.txt", "chosen").unwrap_err();

    assert_eq!(error.code, Code::ConflictChanged);
    assert!(error.working_revision.is_none());
    assert_eq!(
        std::fs::read(ctx.repo_path().join("file.txt")).unwrap(),
        b"new edit"
    );
    assert!(ctx.repo().index().unwrap().has_conflicts());
}

#[cfg(unix)]
#[test]
fn a_changed_clean_conversion_keeps_the_conflict_and_allows_a_fresh_save() {
    let ctx = conflicted_file_txt();
    std::fs::write(
        ctx.repo_path().join(".gitattributes"),
        "file.txt -text filter=change-rules\n",
    )
    .unwrap();
    ctx.repo()
        .config()
        .unwrap()
        .set_str(
            "filter.change-rules.clean",
            "echo 'file.txt text' > .gitattributes && cat",
        )
        .unwrap();
    let draft = "resolved\r\n";

    let error = ctx.save_merge_result("file.txt", draft).unwrap_err();

    assert_eq!(error.code, Code::StageFailed);
    assert!(ctx.repo().index().unwrap().has_conflicts());
    assert_eq!(
        std::fs::read(ctx.repo_path().join("file.txt")).unwrap(),
        draft.as_bytes()
    );
    ctx.save_merge_draft("file.txt", draft, &error.working_revision.unwrap())
        .unwrap();
    assert_eq!(ctx.staged_bytes("file.txt"), b"resolved\n");
}

#[cfg(unix)]
#[test]
fn drivers_named_like_git_attribute_states_remain_distinct() {
    for (driver, new_rule) in [
        ("unspecified", "!filter"),
        ("set", "filter"),
        ("unset", "-filter"),
    ] {
        let ctx = conflicted_file_txt();
        std::fs::write(
            ctx.repo_path().join(".gitattributes"),
            format!("file.txt filter={driver}\n"),
        )
        .unwrap();
        let mut config = ctx.repo().config().unwrap();
        config
            .set_str(
                "includeIf.hasconfig:remote.*.url:https://example.invalid/**.path",
                "optional-rules",
            )
            .unwrap();
        config
            .set_str(
                &format!("filter.{driver}.clean"),
                &format!("echo 'file.txt {new_rule}' > .gitattributes && tr a-z A-Z"),
            )
            .unwrap();

        let error = ctx.save_merge_result("file.txt", "lowercase").unwrap_err();

        assert!(ctx.repo().index().unwrap().has_conflicts());
        ctx.save_merge_draft("file.txt", "lowercase", &error.working_revision.unwrap())
            .unwrap();
        assert_eq!(ctx.staged_bytes("file.txt"), b"lowercase");
    }
}

#[cfg(unix)]
#[test]
fn a_literal_and_a_boolean_attribute_survive_git_displaying_the_same_name() {
    for (before, after, content) in [
        ("ident", "ident=set", "$Id: earlier $\n"),
        ("text", "text=set", "chosen\r\n"),
    ] {
        let ctx = conflicted_file_txt();
        let mut config = ctx.repo().config().unwrap();
        config
            .set_str(
                "includeIf.hasconfig:remote.*.url:https://example.invalid/**.path",
                "optional-rules",
            )
            .unwrap();
        config.set_bool("core.autocrlf", false).unwrap();
        config
            .set_str(
                "filter.change.clean",
                &format!(
                    "echo 'file.txt {after} filter=change' > .gitattributes && echo ran >> .git/calls && cat"
                ),
            )
            .unwrap();
        std::fs::write(
            ctx.repo_path().join(".gitattributes"),
            format!("file.txt {before} filter=change\n"),
        )
        .unwrap();

        let error = ctx.save_merge_result("file.txt", content).unwrap_err();

        assert_eq!(error.code, Code::StageFailed);
        assert!(ctx.repo().index().unwrap().has_conflicts());
        assert_eq!(
            std::fs::read(ctx.repo_path().join(".git/calls")).unwrap(),
            b"ran\n"
        );
        ctx.save_merge_draft("file.txt", content, &error.working_revision.unwrap())
            .unwrap();
        assert_eq!(ctx.staged_bytes("file.txt"), content.as_bytes());
    }
}

#[cfg(unix)]
#[test]
fn the_resolved_attributes_file_selects_its_own_clean_filter() {
    let file = ".gitattributes";
    let ctx = TestContext::builder()
        .with_file(file, "# base\n")
        .with_commit("base")
        .with_branch("feature")
        .checkout("feature")
        .with_file(file, "# theirs\n")
        .with_commit("feature")
        .checkout("main")
        .with_file(file, "# ours\n")
        .with_commit("main")
        .with_conflict("feature")
        .build();
    ctx.repo()
        .config()
        .unwrap()
        .set_str("filter.upper.clean", "tr a-z A-Z")
        .unwrap();

    ctx.save_merge_result(file, ".gitattributes filter=upper\n")
        .unwrap();

    assert_eq!(ctx.staged_bytes(file), b".GITATTRIBUTES FILTER=UPPER\n");
}
