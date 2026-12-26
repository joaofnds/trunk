use git2::{BranchType, Oid, Repository};
use tempfile::TempDir;

use super::RefState;
use crate::test_repo::{add_to_config, commit_files, fixture, head_commit};
#[cfg(unix)]
use crate::test_repo::{give_next_reader, make_unsized};

#[test]
fn an_upstream_fetch_mapping_change_invalidates_captured_inputs() {
    let (_directory, repo) = repository_with_two_upstream_destinations();
    let before = RefState::read(&repo).unwrap();
    let previous_upstream = upstream_of_main(&repo);

    repo.config()
        .unwrap()
        .set_str(
            "remote.origin.fetch",
            "+refs/heads/*:refs/remotes/alternate/*",
        )
        .unwrap();
    let after = RefState::read(&repo).unwrap();
    let current_upstream = upstream_of_main(&repo);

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
    let previous_upstream = upstream_of_main(&repo);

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
    let current_upstream = upstream_of_main(&repo);

    assert_ne!(previous_upstream, current_upstream);
    assert_ne!(before, after, "the capture stamp lost fetch-spec ordering");
}

#[test]
fn reading_a_repository_without_a_stash_writes_no_stash_log_into_it() {
    let (_directory, repo) = fixture();
    commit_files(&repo, &[("a.txt", Some("a\n"))]);

    RefState::read(&repo).unwrap();

    assert!(!repo.path().join("logs/refs/stash").exists());
}

#[cfg(unix)]
#[test]
fn a_graft_file_is_read_no_further_than_the_size_it_reports() {
    let (_directory, repo) = fixture();
    let shallow = repo.path().join("shallow");
    std::fs::write(&shallow, "").unwrap();
    let empty = RefState::read(&repo).unwrap();
    std::fs::remove_file(&shallow).unwrap();
    make_unsized(&shallow);

    let reader = give_next_reader(&shallow, "past the reported size\n");
    let read = RefState::read(&repo).unwrap();
    reader.join().unwrap();

    assert_eq!(read, empty);
}

#[test]
fn an_upstream_with_no_value_is_read() {
    let (_directory, repo) = fixture();
    let before = RefState::read(&repo).unwrap();

    add_to_config(&repo, "[branch \"main\"]\n\tmerge\n");
    let after = RefState::read(&repo).unwrap();

    assert_ne!(before, after);
}

fn repository_with_two_upstream_destinations() -> (TempDir, Repository) {
    let (directory, repo) = fixture();
    commit_files(&repo, &[("a.txt", Some("first\n"))]);
    let first = head_commit(&repo);
    commit_files(&repo, &[("a.txt", Some("second\n"))]);
    let second = head_commit(&repo);
    for (name, target) in [
        ("refs/heads/main", second),
        ("refs/remotes/origin/main", first),
        ("refs/remotes/alternate/main", second),
    ] {
        repo.reference(name, target, true, "fixture").unwrap();
    }

    repo.remote("origin", "file:///unused-fixture-remote")
        .unwrap();
    let mut config = repo.config().unwrap();
    config.set_str("branch.main.remote", "origin").unwrap();
    config
        .set_str("branch.main.merge", "refs/heads/main")
        .unwrap();

    (directory, repo)
}

fn upstream_of_main(repo: &Repository) -> Option<Oid> {
    repo.find_branch("main", BranchType::Local)
        .unwrap()
        .upstream()
        .unwrap()
        .get()
        .target()
}
