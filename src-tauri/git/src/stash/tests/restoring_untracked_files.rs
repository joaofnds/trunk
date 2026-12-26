use std::fs;

use super::fixture::stash_with_untracked_files;
use crate::commit_id::CommitId;
use crate::error::Code;
use crate::stash::apply;
use crate::test_repo::histories::one_commit;
use crate::test_repo::{TestRepository, commit_files};

/// The stash changed `file.txt` and holds `new.txt`, which was untracked.
fn with_an_untracked_file_stashed() -> (TestRepository, CommitId) {
    let repository = one_commit();
    repository.write("file.txt", "stashed");
    repository.write("new.txt", "stashed untracked");
    let stash = stash_with_untracked_files(&repository);

    (repository, stash)
}

fn commit(repository: &TestRepository, path: &str, content: &str) {
    commit_files(&repository.repo(), &[(path, Some(content))]);
}

#[test]
fn brings_the_file_back_untracked() {
    let (repository, stash) = with_an_untracked_file_stashed();

    apply(&mut repository.repo(), stash).unwrap();

    repository.assert_file_content("file.txt", "stashed");
    repository.assert_file_content("new.txt", "stashed untracked");
    repository.assert_file_unstaged("new.txt");
}

#[test]
fn accepts_the_same_file_committed_since() {
    let (repository, stash) = with_an_untracked_file_stashed();
    commit(&repository, "new.txt", "stashed untracked");

    apply(&mut repository.repo(), stash).unwrap();

    repository.assert_file_content("file.txt", "stashed");
    repository.assert_file_content("new.txt", "stashed untracked");
}

#[test]
fn leaves_the_file_untracked_when_a_tracked_one_conflicts() {
    let (repository, stash) = with_an_untracked_file_stashed();
    commit(&repository, "file.txt", "committed since");

    let conflicted = apply(&mut repository.repo(), stash).unwrap_err();

    assert_eq!(conflicted.code, Code::ConflictState);
    repository.assert_file_content("new.txt", "stashed untracked");
    repository.assert_file_unstaged("new.txt");
}

mod when_the_apply_is_refused {
    use super::*;

    #[test]
    fn writes_no_untracked_file() {
        let (repository, stash) = with_an_untracked_file_stashed();
        repository.write("file.txt", "edit");

        let refused = apply(&mut repository.repo(), stash).unwrap_err();

        assert_eq!(refused.code, Code::StashOverwritesChanges);
        assert!(!fs::exists(repository.repo_path().join("new.txt")).unwrap());
    }

    #[test]
    fn keeps_an_ignored_file_in_the_way() {
        let (repository, stash) = with_an_untracked_file_stashed();
        commit(&repository, ".gitignore", "new.txt\n");
        repository.write("new.txt", "ignored");

        let refused = apply(&mut repository.repo(), stash).unwrap_err();

        assert_eq!(refused.code, Code::StashOverwritesChanges);
        assert!(refused.message.contains("new.txt"), "{}", refused.message);
        repository.assert_file_content("new.txt", "ignored");
        repository.assert_file_content("file.txt", "hello");
    }

    #[test]
    fn keeps_a_file_committed_since_in_the_same_place() {
        let (repository, stash) = with_an_untracked_file_stashed();
        commit(&repository, "new.txt", "committed since");

        let refused = apply(&mut repository.repo(), stash).unwrap_err();

        assert_eq!(refused.code, Code::StashOverwritesChanges);
        assert!(refused.message.contains("new.txt"), "{}", refused.message);
        repository.assert_file_content("new.txt", "committed since");
        repository.assert_file_content("file.txt", "hello");
    }

    #[test]
    fn keeps_a_file_committed_since_where_the_stash_needs_a_folder() {
        let repository = one_commit();
        fs::create_dir(repository.repo_path().join("notes")).unwrap();
        repository.write("notes/new.txt", "stashed");
        let stash = stash_with_untracked_files(&repository);
        commit(&repository, "notes", "committed since");

        let refused = apply(&mut repository.repo(), stash).unwrap_err();

        assert_eq!(refused.code, Code::StashOverwritesChanges);
        repository.assert_file_content("notes", "committed since");
    }
}
