use crate::interactive_rebase::fixtures::history::make_three_commit_ctx;

#[test]
fn an_inclusive_todo_resolves_its_base_to_the_clicked_commits_parent() {
    let (ctx, oids) = make_three_commit_ctx();

    let todo = ctx.get_rebase_todo(&oids[1].to_string(), true).unwrap();

    assert_eq!(todo.base_oid, Some(oids[0].to_string()));
    assert_eq!(
        todo.items
            .iter()
            .map(|i| i.summary.as_str())
            .collect::<Vec<_>>(),
        vec!["Second commit", "Third commit"]
    );
}

#[test]
fn an_inclusive_todo_prefers_a_local_branch_at_its_resolved_parent() {
    let (ctx, oids) = make_three_commit_ctx();
    let repo = ctx.repo();
    repo.reference("refs/remotes/origin/release", oids[0], false, "")
        .unwrap();
    repo.reference("refs/heads/release", oids[0], false, "")
        .unwrap();

    let todo = ctx.get_rebase_todo(&oids[1].to_string(), true).unwrap();

    assert_eq!(todo.base_branch.as_deref(), Some("release"));
}

#[test]
fn an_inclusive_todo_names_the_remote_tracking_branch_at_its_resolved_parent() {
    let (ctx, oids) = make_three_commit_ctx();
    let repo = ctx.repo();
    repo.reference_symbolic(
        "refs/remotes/origin/HEAD",
        "refs/remotes/origin/base",
        false,
        "",
    )
    .unwrap();
    repo.reference("refs/remotes/origin/base", oids[0], false, "")
        .unwrap();

    let todo = ctx.get_rebase_todo(&oids[1].to_string(), true).unwrap();

    assert_eq!(todo.base_branch.as_deref(), Some("origin/base"));
}

#[test]
fn an_inclusive_todo_names_a_remote_branch_whose_path_ends_in_head() {
    let (ctx, oids) = make_three_commit_ctx();
    let repo = ctx.repo();
    repo.reference("refs/remotes/origin/release/HEAD", oids[0], false, "")
        .unwrap();

    let todo = ctx.get_rebase_todo(&oids[1].to_string(), true).unwrap();

    assert_eq!(todo.base_branch.as_deref(), Some("origin/release/HEAD"));
}

#[test]
fn an_unloadable_remote_keeps_its_head_alias_out_of_the_sidebar_and_rebase_label() {
    let (ctx, oids) = make_three_commit_ctx();
    let repo = ctx.repo();
    repo.remote("my/fork", "file:///elsewhere").unwrap();
    repo.config()
        .unwrap()
        .set_str("remote.my/fork.fetch", "refs/heads/*:refs/remotes/my/fork")
        .unwrap();
    assert!(repo.find_remote("my/fork").is_err());
    repo.reference("refs/remotes/my/fork/topic", oids[0], false, "")
        .unwrap();
    repo.reference_symbolic(
        "refs/remotes/my/fork/HEAD",
        "refs/remotes/my/fork/topic",
        false,
        "",
    )
    .unwrap();

    let refs = ctx.list_refs().unwrap();
    let todo = ctx.get_rebase_todo(&oids[1].to_string(), true).unwrap();

    let names: Vec<&str> = refs
        .remote
        .iter()
        .map(|branch| branch.name.as_str())
        .collect();
    assert_eq!(todo.base_branch.as_deref(), Some("my/fork/topic"));
    assert_eq!(names, ["my/fork/topic"]);
}

#[test]
fn an_inclusive_todo_at_the_root_commit_has_no_base() {
    let (ctx, oids) = make_three_commit_ctx();

    let todo = ctx.get_rebase_todo(&oids[0].to_string(), true).unwrap();

    assert_eq!(todo.base_oid, None);
    assert_eq!(
        todo.items
            .iter()
            .map(|i| i.summary.as_str())
            .collect::<Vec<_>>(),
        vec!["Initial commit", "Second commit", "Third commit"]
    );
}
