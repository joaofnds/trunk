use std::fs;
use std::path::Path;

use git2::{ErrorClass, Oid, Repository};
use tempfile::TempDir;

use super::Ignores;
use trunk_git::index_entry::index_entry;
use trunk_git::test_repo::{commit_files, fixture};

fn ignoring_build_output() -> TempDir {
    let (dir, repo) = fixture();
    commit_files(
        &repo,
        &[
            (".gitignore", Some("target/\n*.log\n")),
            ("kept.log", Some("tracked\n")),
        ],
    );

    dir
}

fn answers_for(dir: &TempDir) -> Ignores {
    Ignores::of(&dir.path().canonicalize().unwrap())
}

fn ignored_by(answers: &mut Ignores, dir: &TempDir, relative: &str) -> bool {
    let path = dir.path().canonicalize().unwrap().join(relative);

    answers.view().is_ok_and(|mut view| view.ignores(&path))
}

fn ignores(dir: &TempDir, relative: &str) -> bool {
    ignored_by(&mut answers_for(dir), dir, relative)
}

/// Answers for `dir` that have read it once, so a later answer comes from what the
/// first one kept.
fn watching(dir: &TempDir) -> Ignores {
    let mut answers = answers_for(dir);
    ignored_by(&mut answers, dir, "target/x");

    answers
}

fn set_config(dir: &TempDir, name: &str, value: &str) {
    let repo = Repository::open(dir.path()).unwrap();
    repo.config().unwrap().set_str(name, value).unwrap();
}

fn track(dir: &TempDir, relative: &str) {
    let repo = Repository::open(dir.path()).unwrap();
    fs::create_dir_all(dir.path().join(relative).parent().unwrap()).unwrap();
    fs::write(dir.path().join(relative), "output\n").unwrap();
    let mut index = repo.index().unwrap();
    index.add_path(Path::new(relative)).unwrap();
    index.write().unwrap();
}

#[test]
fn a_file_under_an_ignored_directory_is_ignored() {
    let dir = ignoring_build_output();

    assert!(ignores(&dir, "target/debug/app"));
}

#[test]
fn a_file_a_rule_re_includes_under_an_ignored_directory_is_ignored() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[(".gitignore", Some("target/\n!target/kept\n"))]);

    assert!(ignores(&dir, "target/kept"));
}

#[test]
fn a_file_a_rule_re_includes_beside_ignored_files_is_not_ignored() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[(".gitignore", Some("target/*\n!target/kept\n"))]);

    assert!(!ignores(&dir, "target/kept"));
}

#[test]
fn a_file_matching_an_ignored_pattern_is_ignored() {
    let dir = ignoring_build_output();

    assert!(ignores(&dir, "trace.log"));
}

#[test]
fn a_file_no_rule_matches_is_not_ignored() {
    let dir = ignoring_build_output();

    assert!(!ignores(&dir, "src/main.rs"));
}

#[test]
fn a_tracked_file_an_ignore_rule_matches_is_not_ignored() {
    let dir = ignoring_build_output();

    assert!(!ignores(&dir, "kept.log"));
}

#[test]
fn a_directory_holding_a_tracked_file_is_not_ignored() {
    let (dir, repo) = fixture();
    fs::create_dir(dir.path().join("vendor")).unwrap();
    commit_files(
        &repo,
        &[
            (".gitignore", Some("vendor\n")),
            ("vendor/lib.rs", Some("x\n")),
        ],
    );

    assert!(!ignores(&dir, "vendor"));
}

#[test]
fn a_path_inside_a_submodule_is_not_ignored() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[(".gitignore", Some("deps/\n"))]);
    let mut index = repo.index().unwrap();
    index
        .add(&index_entry(
            b"deps/lib",
            Oid::from_str("0123456789012345678901234567890123456789").unwrap(),
            0o160_000,
        ))
        .unwrap();
    index.write().unwrap();

    assert!(!ignores(&dir, "deps/lib/src/a.rs"));
}

#[test]
fn an_ignore_file_its_own_rules_match_is_not_ignored() {
    let (dir, _repo) = fixture();
    fs::write(dir.path().join(".gitignore"), "*\n").unwrap();

    assert!(!ignores(&dir, ".gitignore"));
}

#[test]
fn a_path_in_the_git_directory_is_not_ignored() {
    let dir = ignoring_build_output();

    assert!(!ignores(&dir, ".git/index"));
}

#[test]
fn a_path_climbing_out_of_an_ignored_directory_is_not_ignored() {
    let dir = ignoring_build_output();

    assert!(!ignores(&dir, "target/../src/main.rs"));
}

#[test]
fn a_path_outside_the_worktree_is_not_ignored() {
    let dir = ignoring_build_output();
    let mut answers = answers_for(&dir);
    let mut view = answers.view().unwrap();

    let ignored = view.ignores(Path::new("/elsewhere/target/x"));

    assert!(!ignored);
}

#[test]
fn a_path_under_the_canonical_form_of_a_root_reached_through_a_symlink_is_answered() {
    let dir = ignoring_build_output();
    let beside = TempDir::new().unwrap();
    let link = beside.path().join("link");
    std::os::unix::fs::symlink(dir.path(), &link).unwrap();
    let mut answers = Ignores::of(&link);
    let mut view = answers.view().unwrap();

    let ignored = view.ignores(&dir.path().canonicalize().unwrap().join("target/x"));

    assert!(ignored);
}

#[test]
fn a_rule_added_after_the_first_batch_holds_in_the_next() {
    let dir = ignoring_build_output();
    let mut answers = watching(&dir);

    fs::write(dir.path().join(".gitignore"), "target/\n*.log\n*.tmp\n").unwrap();

    assert!(ignored_by(&mut answers, &dir, "swap.tmp"));
}

#[test]
fn a_rule_removed_after_the_first_batch_no_longer_holds_in_the_next() {
    let dir = ignoring_build_output();
    let mut answers = watching(&dir);

    fs::write(dir.path().join(".gitignore"), "*.log\n").unwrap();

    assert!(!ignored_by(&mut answers, &dir, "target/x"));
}

#[test]
fn a_file_tracked_after_the_first_batch_is_not_ignored_in_the_next() {
    let dir = ignoring_build_output();
    let mut answers = watching(&dir);

    track(&dir, "target/kept");

    assert!(!ignored_by(&mut answers, &dir, "target/kept"));
}

#[test]
fn a_tracked_file_is_ignored_again_once_the_index_file_is_gone() {
    let dir = ignoring_build_output();
    track(&dir, "target/kept");
    let mut answers = watching(&dir);

    fs::remove_file(dir.path().join(".git/index")).unwrap();

    assert!(ignored_by(&mut answers, &dir, "target/kept"));
}

#[test]
fn an_excludes_file_named_after_the_first_batch_holds_in_the_next() {
    let dir = ignoring_build_output();
    let excludes = TempDir::new().unwrap();
    let file = |name: &str| excludes.path().join(name).to_string_lossy().into_owned();
    fs::write(excludes.path().join("ignoring"), "notes/\n").unwrap();
    fs::write(excludes.path().join("empty"), "").unwrap();
    set_config(&dir, "core.excludesFile", &file("ignoring"));
    let mut answers = watching(&dir);
    assert!(ignored_by(&mut answers, &dir, "notes/scratch.txt"));

    set_config(&dir, "core.excludesFile", &file("empty"));

    assert!(!ignored_by(&mut answers, &dir, "notes/scratch.txt"));
}

#[test]
fn turning_on_ignore_case_after_the_first_batch_holds_in_the_next() {
    let dir = ignoring_build_output();
    set_config(&dir, "core.ignoreCase", "false");
    track(&dir, "target/kept");
    let mut answers = watching(&dir);
    assert!(ignored_by(&mut answers, &dir, "target/KEPT"));

    set_config(&dir, "core.ignoreCase", "true");

    assert!(!ignored_by(&mut answers, &dir, "target/KEPT"));
}

#[test]
fn a_repository_that_never_sets_ignore_case_still_ignores() {
    let dir = ignoring_build_output();
    fs::write(dir.path().join(".git/config"), "[core]\n\tbare = false\n").unwrap();

    assert!(ignores(&dir, "trace.log"));
}

#[test]
fn reports_the_configuration_error_where_ignore_case_is_set_to_no_boolean() {
    let dir = ignoring_build_output();
    set_config(&dir, "core.ignoreCase", "maybe");

    let error = answers_for(&dir).view().err().map(|error| error.class());

    assert_eq!(error, Some(ErrorClass::Config));
}

#[test]
fn reports_the_configuration_error_batch_after_batch_while_it_will_not_parse() {
    let dir = ignoring_build_output();
    let mut answers = watching(&dir);
    fs::write(dir.path().join(".git/config"), "[core\n").unwrap();
    drop(answers.view());

    let error = answers.view().err().map(|error| error.class());

    assert_eq!(error, Some(ErrorClass::Config));
}

#[test]
fn reports_the_index_error_while_the_index_will_not_read() {
    let dir = ignoring_build_output();
    let mut answers = watching(&dir);

    fs::write(
        dir.path().join(".git/index"),
        "an index file longer than its checksum that no parser accepts",
    )
    .unwrap();

    let error = answers.view().err().map(|error| error.class());

    assert_eq!(error, Some(ErrorClass::Index));
}

#[test]
fn reports_the_repository_error_where_no_repository_reads() {
    let dir = TempDir::new().unwrap();

    let error = answers_for(&dir).view().err().map(|error| error.class());

    assert_eq!(error, Some(ErrorClass::Repository));
}
