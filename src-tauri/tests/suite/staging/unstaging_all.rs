use crate::common::conflicts::conflicted_file_txt;
use crate::common::context::TestContext;
use crate::staging::fixtures::index::staged_rows;
use crate::staging::fixtures::renames::staged_rename_with_one_edit;

#[test]
fn unstaging_everything_unstages_both_paths_of_a_staged_rename() {
    let ctx = staged_rename_with_one_edit();

    ctx.unstage_all().unwrap();

    assert_eq!(staged_rows(&ctx), Vec::<String>::new());
}

#[test]
fn unstaging_everything_unstages_a_file_named_like_a_comment() {
    let ctx = TestContext::builder()
        .with_file("anchor", "base")
        .with_commit("base")
        .build();
    std::fs::write(ctx.repo_path().join("#notes.md"), "notes").unwrap();
    std::fs::write(ctx.repo_path().join("plain.md"), "plain").unwrap();
    ctx.stage_all().unwrap();

    ctx.unstage_all().unwrap();

    assert_eq!(staged_rows(&ctx), Vec::<String>::new());
}

#[cfg(unix)]
#[test]
fn unstaging_everything_unstages_a_file_whose_name_is_not_utf8() {
    let ctx = TestContext::builder()
        .with_file("anchor", "base")
        .with_commit("base")
        .build();
    ctx.stage_only_in_the_index(b"name-\xff", b"raw");

    ctx.unstage_all().unwrap();

    assert_eq!(staged_rows(&ctx), Vec::<String>::new());
}

#[test]
fn unstaging_everything_keeps_a_conflict_for_the_user_to_resolve() {
    let ctx = conflicted_file_txt();
    std::fs::write(ctx.repo_path().join("plain.md"), "plain").unwrap();
    ctx.stage_file("plain.md").unwrap();

    ctx.unstage_all().unwrap();

    let status = ctx.get_status().unwrap();
    assert_eq!(staged_rows(&ctx), Vec::<String>::new());
    assert_eq!(status.conflicted.len(), 1);
}

#[test]
fn unstaging_everything_before_the_first_commit_leaves_nothing_staged() {
    let ctx = TestContext::builder().build();
    std::fs::write(ctx.repo_path().join("plain.md"), "plain").unwrap();
    ctx.stage_all().unwrap();

    ctx.unstage_all().unwrap();

    assert_eq!(staged_rows(&ctx), Vec::<String>::new());
}
