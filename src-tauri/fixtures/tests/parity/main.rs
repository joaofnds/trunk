mod git_cli;
mod scenarios;
mod sides;
mod verbs;

use trunk_fixtures::repo::{Identity, Repo};

use sides::{assert_same_fingerprint, build_both};

const FIXTURE: Identity = Identity {
    name: "Trunk Fixture",
    email: "fixture@trunk.test",
};

#[test]
fn the_repo_verbs_write_the_bytes_git_writes() {
    trunk_fixtures::isolate();
    let root = tempfile::tempdir().unwrap();

    build_both(root.path(), scenarios::every_verb);

    assert_same_fingerprint(root.path(), "git", "repo");
}

#[test]
fn a_stopped_merge_without_a_message_matches_git() {
    trunk_fixtures::isolate();
    let root = tempfile::tempdir().unwrap();

    build_both(root.path(), scenarios::stopped_merge_without_message);

    assert_same_fingerprint(root.path(), "git", "repo");
    assert_eq!(
        std::fs::read_to_string(root.path().join("repo/.git/MERGE_MSG")).unwrap(),
        std::fs::read_to_string(root.path().join("git/.git/MERGE_MSG")).unwrap()
    );
}

#[test]
fn a_merge_stopped_before_its_commit_matches_git() {
    trunk_fixtures::isolate();
    let root = tempfile::tempdir().unwrap();

    build_both(root.path(), scenarios::merge_without_commit);

    assert_same_fingerprint(root.path(), "git", "repo");
    let read = |side: &str, file: &str| {
        std::fs::read_to_string(root.path().join(side).join(".git").join(file)).unwrap()
    };
    assert_eq!(read("repo", "MERGE_MSG"), read("git", "MERGE_MSG"));
    assert_eq!(read("repo", "MERGE_MODE"), read("git", "MERGE_MODE"));
}

#[test]
fn the_stopped_merge_files_are_byte_identical_to_gits() {
    trunk_fixtures::isolate();
    let root = tempfile::tempdir().unwrap();

    build_both(root.path(), scenarios::stopped_merge);

    let read = |side: &str, file: &str| {
        std::fs::read_to_string(root.path().join(side).join(".git").join(file)).unwrap()
    };
    assert_eq!(read("repo", "MERGE_MSG"), read("git", "MERGE_MSG"));
    assert_eq!(read("repo", "MERGE_MODE"), read("git", "MERGE_MODE"));
    assert_eq!(read("repo", "MERGE_HEAD"), read("git", "MERGE_HEAD"));
}

#[test]
fn a_merge_that_does_not_conflict_is_an_error() {
    trunk_fixtures::isolate();
    let root = tempfile::tempdir().unwrap();
    let mut repo = Repo::init(root.path(), "main", FIXTURE);
    repo.write("a.txt", "a\n");
    repo.add_all();
    repo.commit(FIXTURE.on_day(0), "a");
    repo.branch("topic");
    repo.checkout("topic");
    repo.write("b.txt", "b\n");
    repo.add_all();
    repo.commit(FIXTURE.on_day(1), "b");
    repo.checkout("main");

    let outcome = repo.merge_stopped(None, "topic");

    assert_eq!(outcome.unwrap_err().branch, "topic");
}

#[test]
fn the_stash_reflog_is_byte_identical_to_gits() {
    trunk_fixtures::isolate();
    let root = tempfile::tempdir().unwrap();

    build_both(root.path(), scenarios::stashes);

    let log = |side: &str| {
        std::fs::read_to_string(root.path().join(side).join(".git/logs/refs/stash")).unwrap()
    };
    assert_eq!(log("repo"), log("git"));
}
