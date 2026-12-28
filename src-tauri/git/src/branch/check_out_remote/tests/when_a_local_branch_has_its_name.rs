use super::*;

#[test]
fn it_is_checked_out_where_it_is() {
    let repository = with_topic_on("origin");
    git(repository.repo_path(), &["branch", "topic", "main"]);
    let main = repository.id_of("main");

    let name = check_out_remote(
        &repository.repo(),
        &remote_branch("origin/topic"),
        REFUSING_EDITS,
    )
    .unwrap();

    assert_eq!(name, branch("topic"));
    repository.assert_head_at("topic");
    assert_eq!(repository.id_of("topic"), main);
    assert_eq!(repository.branch_settings("topic"), []);
}

#[test]
fn one_a_linked_worktree_holds_is_refused_before_any_file_moves() {
    let repository = with_topic_on("origin");
    git(repository.repo_path(), &["branch", "topic", "feature"]);
    repository.add_linked_worktree("wt", "topic");

    let refused = check_out_remote(
        &repository.repo(),
        &remote_branch("origin/topic"),
        REFUSING_EDITS,
    )
    .unwrap_err();

    assert_eq!(refused.code, Code::BranchInWorktree);
    repository.assert_head_at("main");
    repository.assert_file_content("a", "base");
}

#[test]
fn an_edit_it_would_overwrite_is_refused() {
    let repository = with_topic_on("origin");
    git(repository.repo_path(), &["branch", "topic", "feature"]);
    repository.write("a", "edit");

    let refused = check_out_remote(
        &repository.repo(),
        &remote_branch("origin/topic"),
        REFUSING_EDITS,
    )
    .unwrap_err();

    assert_eq!(refused.code, Code::DirtyWorkdir);
    repository.assert_head_at("main");
    repository.assert_file_content("a", "edit");
}
