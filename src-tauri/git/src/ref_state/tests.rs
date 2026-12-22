use super::RefState;

#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn repository_with_two_upstream_destinations() -> (tempfile::TempDir, git2::Repository) {
    let directory = tempfile::tempdir().unwrap();
    let repo = git2::Repository::init_bare(directory.path()).unwrap();
    let config = git2::Config::open(&repo.path().join("config")).unwrap();
    repo.set_config(&config).unwrap();
    let tree_oid = repo.treebuilder(None).unwrap().write().unwrap();
    let tree = repo.find_tree(tree_oid).unwrap();
    let first_signature = git2::Signature::new(
        "Fixture",
        "fixture@example.invalid",
        &git2::Time::new(1_000, 0),
    )
    .unwrap();
    let first = repo
        .commit(
            Some("refs/heads/main"),
            &first_signature,
            &first_signature,
            "first",
            &tree,
            &[],
        )
        .unwrap();
    let second_signature = git2::Signature::new(
        "Fixture",
        "fixture@example.invalid",
        &git2::Time::new(2_000, 0),
    )
    .unwrap();
    let second = repo
        .commit(
            None,
            &second_signature,
            &second_signature,
            "second",
            &tree,
            &[],
        )
        .unwrap();
    drop(tree);
    repo.set_head("refs/heads/main").unwrap();
    repo.reference("refs/remotes/origin/main", first, false, "fixture")
        .unwrap();
    repo.reference("refs/remotes/alternate/main", second, false, "fixture")
        .unwrap();
    repo.remote("origin", "file:///unused-fixture-remote")
        .unwrap();
    let mut config = repo.config().unwrap();
    config.set_str("branch.main.remote", "origin").unwrap();
    config
        .set_str("branch.main.merge", "refs/heads/main")
        .unwrap();

    (directory, repo)
}

#[test]
fn an_upstream_fetch_mapping_change_invalidates_captured_inputs() {
    let (_directory, repo) = repository_with_two_upstream_destinations();
    let before = RefState::read(&repo).unwrap();
    let previous_upstream = repo
        .find_branch("main", git2::BranchType::Local)
        .unwrap()
        .upstream()
        .unwrap()
        .get()
        .target();

    repo.config()
        .unwrap()
        .set_str(
            "remote.origin.fetch",
            "+refs/heads/*:refs/remotes/alternate/*",
        )
        .unwrap();
    let after = RefState::read(&repo).unwrap();
    let current_upstream = repo
        .find_branch("main", git2::BranchType::Local)
        .unwrap()
        .upstream()
        .unwrap()
        .get()
        .target();

    assert_ne!(previous_upstream, current_upstream);
    assert_ne!(
        before, after,
        "the capture stamp missed the changed upstream mapping"
    );
}

#[test]
fn reordered_fetch_mappings_invalidate_the_upstream_capture() {
    let (_directory, repo) = repository_with_two_upstream_destinations();
    let mut config = repo.config().unwrap();
    config
        .set_multivar(
            "remote.origin.fetch",
            "^$",
            "+refs/heads/*:refs/remotes/alternate/*",
        )
        .unwrap();
    let before = RefState::read(&repo).unwrap();
    let previous_upstream = repo
        .find_branch("main", git2::BranchType::Local)
        .unwrap()
        .upstream()
        .unwrap()
        .get()
        .target();

    config.remove_multivar("remote.origin.fetch", ".*").unwrap();
    config
        .set_multivar(
            "remote.origin.fetch",
            "^$",
            "+refs/heads/*:refs/remotes/alternate/*",
        )
        .unwrap();
    config
        .set_multivar(
            "remote.origin.fetch",
            "^$",
            "+refs/heads/*:refs/remotes/origin/*",
        )
        .unwrap();
    let after = RefState::read(&repo).unwrap();
    let current_upstream = repo
        .find_branch("main", git2::BranchType::Local)
        .unwrap()
        .upstream()
        .unwrap()
        .get()
        .target();

    assert_ne!(previous_upstream, current_upstream);
    assert_ne!(before, after, "the capture stamp lost fetch-spec ordering");
}

#[test]
fn reading_a_repository_without_a_stash_writes_no_stash_log_into_it() {
    let (_directory, repo) = crate::test_repo::fixture();
    crate::test_repo::commit_files(&repo, &[("a.txt", Some("a\n"))]);

    RefState::read(&repo).unwrap();

    assert!(!repo.path().join("logs/refs/stash").exists());
}
