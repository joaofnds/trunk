//! One scenario built twice, once through `Repo` and once through the `git` binary the
//! shell corpus used, and compared by fingerprint. The OIDs are the acceptance: a verb that
//! writes different bytes from git moves every fixture built with it.

use std::fmt::Write as _;
use std::path::Path;

use trunk_fixtures::fingerprint;
use trunk_fixtures::repo::{Identity, Repo};

use git_cli::GitCli;
use verbs::Build;

mod git_cli;
mod scenarios;
mod verbs;

const FIXTURE: Identity = Identity {
    name: "Trunk Fixture",
    email: "fixture@trunk.test",
};

/// The working repository and every bare repository beside it, as the fingerprint lists
/// them.
fn side(root: &Path, name: &str) -> Vec<String> {
    let remotes = match std::fs::read_dir(root.join(format!("{name}.remotes"))) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return vec![name.to_owned()],
        Err(e) => panic!("list {name}.remotes: {e}"),
    };
    let mut bare: Vec<String> = remotes
        .map(|entry| {
            let file = entry.unwrap().file_name();
            format!("{name}.remotes/{}", file.to_str().unwrap())
        })
        .collect();
    bare.sort();
    let mut paths = vec![name.to_owned()];
    paths.extend(bare);

    paths
}

fn as_strs(paths: &[String]) -> Vec<&str> {
    paths.iter().map(String::as_str).collect()
}

fn assert_same_fingerprint(root: &Path, git_side: &str, repo_side: &str) {
    let git_paths = side(root, git_side);
    let repo_paths = side(root, repo_side);
    let expected = fingerprint::fingerprint(root, &as_strs(&git_paths)).unwrap();
    let actual = fingerprint::fingerprint(root, &as_strs(&repo_paths)).unwrap();
    let strip = |text: &str| {
        text.lines()
            .filter(|line| !line.starts_with("repo "))
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let (expected, actual) = (strip(&expected), strip(&actual));
    if expected != actual {
        let mut report = String::from("git and Repo disagree:\n");
        for (want, got) in expected.iter().zip(&actual) {
            if want != got {
                writeln!(report, "  git:  {want}\n  repo: {got}").unwrap();
            }
        }
        if expected.len() != actual.len() {
            writeln!(
                report,
                "  git printed {} lines, repo {}",
                expected.len(),
                actual.len()
            )
            .unwrap();
        }
        panic!("{report}");
    }
}

/// A scenario built on both sides, under `root/git` and `root/repo`.
fn build_both(root: &Path, scenario: fn(&mut dyn Build)) {
    let mut git = GitCli::init(&root.join("git"), "main", FIXTURE);
    let mut repo = Repo::init(&root.join("repo"), "main", FIXTURE);
    repo.config("commit.gpgsign", "false");

    scenario(&mut git);
    scenario(&mut repo);
}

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

    build_both(root.path(), scenarios::every_verb);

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

    build_both(root.path(), scenarios::every_verb);

    let log = |side: &str| {
        std::fs::read_to_string(root.path().join(side).join(".git/logs/refs/stash")).unwrap()
    };
    assert_eq!(log("repo"), log("git"));
}
