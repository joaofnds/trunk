use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::Read as _;

use git2::Repository;

use super::fixture::{is_conflicted, read, record_every_side_as, save, save_over};
use crate::conflict_resolution::{self, ConflictSides, Draft, MergeReadPurpose};
use crate::error::Code;
use crate::git_process::on_path;
use crate::test_repo::stops::merge_stopped_on_a_conflict;
use crate::test_repo::{TestRepository, git, git_that_stops};

#[test]
fn stages_what_it_writes() {
    let repository = merge_stopped_on_a_conflict();

    save(&repository, "file.txt", "resolved").unwrap();

    assert!(!is_conflicted(&repository));
    assert_eq!(repository.staged_content("file.txt"), "resolved");
    repository.assert_file_content("file.txt", "resolved");
}

#[test]
fn leaves_nothing_of_its_own_in_the_git_folder() {
    let repository = merge_stopped_on_a_conflict();
    let before = names_in_the_git_folder(&repository);

    save(&repository, "file.txt", "resolved").unwrap();

    assert_eq!(names_in_the_git_folder(&repository), before);
}

fn names_in_the_git_folder(repository: &TestRepository) -> BTreeSet<OsString> {
    fs::read_dir(repository.repo().path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect()
}

#[test]
fn reaches_a_program_that_has_the_file_open() {
    let repository = merge_stopped_on_a_conflict();
    let mut open = File::open(repository.repo_path().join("file.txt")).unwrap();

    save(&repository, "file.txt", "resolved").unwrap();

    let mut seen = String::new();
    open.read_to_string(&mut seen).unwrap();
    assert_eq!(seen, "resolved");
}

#[test]
fn reaches_the_files_second_name() {
    let repository = merge_stopped_on_a_conflict();
    let [first, second] = ["file.txt", "second.txt"].map(|name| repository.repo_path().join(name));
    fs::hard_link(first, second).unwrap();

    save(&repository, "file.txt", "resolved").unwrap();

    repository.assert_file_content("second.txt", "resolved");
}

#[test]
fn stages_an_executable_file_as_one_where_the_disk_cannot_tell() {
    let repository = merge_stopped_on_a_conflict();
    record_every_side_as(&repository, 0o100_755);
    repository.set_config(&[("core.fileMode", "false")]);

    save(&repository, "file.txt", "resolved").unwrap();

    assert_eq!(repository.staged_mode("file.txt"), 0o100_755);
}

#[test]
fn keeps_what_another_writer_staged_first() {
    let repository = merge_stopped_on_a_conflict();
    let revision = read(&repository, "file.txt").unwrap().revision;

    repository
        .act_while_another_writer_stages("a.txt", || {
            save_over(&repository, "file.txt", "resolved", &revision)
        })
        .unwrap();

    assert!(!is_conflicted(&repository));
    assert_eq!(repository.staged_content("a.txt"), "a.txt");
}

#[test]
fn stages_in_the_worktree_it_is_done_in_alone() {
    let repository = merge_stopped_on_a_conflict();
    let linked = repository.worktrees_dir().join("linked");
    git(
        repository.repo_path(),
        &["worktree", "add", linked.to_str().unwrap(), "feature"],
    );
    git_that_stops(&linked, &["merge", "main"]);
    let there = Repository::open(&linked).unwrap();
    let sides = ConflictSides::read(&there, "file.txt", MergeReadPurpose::Editor).unwrap();

    let draft = Draft {
        text: "resolved there",
        revision: &sides.revision,
    };
    conflict_resolution::save(&there, "file.txt", draft, on_path).unwrap();

    assert_eq!(git(&linked, &["show", ":file.txt"]), "resolved there");
    assert!(is_conflicted(&repository));
}

mod while_another_git_holds_the_index {
    use super::*;

    fn saved_but_not_staged() -> (TestRepository, String) {
        let repository = merge_stopped_on_a_conflict();
        let lock = repository.repo().path().join("index.lock");
        File::create_new(&lock).unwrap();

        let refused = save(&repository, "file.txt", "first draft").unwrap_err();
        fs::remove_file(lock).unwrap();

        assert_eq!(refused.code, Code::GitLocked);
        (repository, refused.working_revision.unwrap())
    }

    #[test]
    fn writes_the_file_and_leaves_the_conflict() {
        let (repository, _) = saved_but_not_staged();

        assert!(is_conflicted(&repository));
        repository.assert_file_content("file.txt", "first draft");
    }

    #[test]
    fn answers_the_revision_another_try_starts_from() {
        let (repository, revision) = saved_but_not_staged();

        save_over(&repository, "file.txt", "second draft", &revision).unwrap();

        assert_eq!(repository.staged_content("file.txt"), "second draft");
    }
}
