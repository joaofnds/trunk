use std::fs;

use super::fixture::{
    conflicting_with_a_commit, stash_staged, stash_with_untracked_files, stashes,
    with_an_edit_in_the_way, with_another_file_staged, with_the_stashed_file_staged,
};
use crate::error::{Code, TrunkError};
use crate::stash::{APPLY_CONFLICT_MESSAGE, apply};
use crate::test_repo::histories::one_commit;
use crate::test_repo::{ChangedPaths, TestRepository, leave_out, stage, stage_removal};

#[test]
fn brings_the_change_back_and_keeps_the_entry() {
    let repository = one_commit();
    let stash = stash_staged(&repository, &[("new.txt", "stashed")]);

    apply(&mut repository.repo(), stash).unwrap();

    repository.assert_file_content("new.txt", "stashed");
    assert_eq!(stashes(&repository)[0].oid, stash);
}

#[test]
fn answers_a_conflict_with_a_commit_made_since() {
    let (repository, stash) = conflicting_with_a_commit();

    let refused = apply(&mut repository.repo(), stash).unwrap_err();

    assert_eq!(
        refused,
        TrunkError::new(Code::ConflictState, APPLY_CONFLICT_MESSAGE)
    );
    assert_eq!(stashes(&repository)[0].oid, stash);
}

#[cfg(unix)]
#[test]
fn leaves_a_link_that_replaced_a_file_unstaged() {
    let repository = one_commit();
    crate::test_repo::stage_link(&repository.repo(), "file.txt", "target");
    let stash = stash_staged(&repository, &[]);

    apply(&mut repository.repo(), stash).unwrap();

    assert_eq!(
        repository.changed_paths(),
        ChangedPaths {
            unstaged: vec!["file.txt".to_owned()],
            ..ChangedPaths::default()
        }
    );
}

#[test]
fn does_not_show_a_file_outside_the_sparse_checkout_as_deleted() {
    let repository = TestRepository::builder()
        .with_file("file.txt", "base")
        .with_file("left-out.txt", "left out")
        .with_commit("base")
        .build();
    leave_out(&repository.repo(), "left-out.txt");
    let stash = stash_staged(&repository, &[("file.txt", "stashed")]);
    stage(&repository.repo(), &[("other.txt", "staged")]);

    apply(&mut repository.repo(), stash).unwrap();

    assert_eq!(repository.changed_paths().unstaged, ["file.txt"]);
}

mod over_a_staged_file {
    use super::*;

    #[test]
    fn brings_the_change_back() {
        let (repository, stash) = with_another_file_staged();

        apply(&mut repository.repo(), stash).unwrap();

        repository.assert_file_content("file.txt", "stashed");
    }

    #[test]
    fn keeps_it_staged() {
        let (repository, stash) = with_another_file_staged();

        apply(&mut repository.repo(), stash).unwrap();

        assert_eq!(repository.paths_staged_over_head(), ["other.txt"]);
    }

    #[test]
    fn keeps_its_staged_content_under_an_unstaged_edit() {
        let (repository, stash) = with_another_file_staged();
        repository.write("other.txt", "edited after staging");

        apply(&mut repository.repo(), stash).unwrap();

        assert_eq!(repository.staged_content("other.txt"), "staged");
        repository.assert_file_content("other.txt", "edited after staging");
    }

    #[test]
    fn keeps_a_deletion_staged() {
        let repository = TestRepository::builder()
            .with_file("file.txt", "base")
            .with_file("gone.txt", "doomed")
            .with_commit("Initial commit")
            .build();
        let stash = stash_staged(&repository, &[("file.txt", "stashed")]);
        stage_removal(&repository.repo(), "gone.txt");

        apply(&mut repository.repo(), stash).unwrap();

        assert_eq!(repository.paths_staged_over_head(), ["gone.txt"]);
    }

    #[test]
    fn keeps_it_staged_when_an_edit_is_in_the_way() {
        let (repository, stash) = with_another_file_staged();
        repository.write("file.txt", "unstaged edit");

        apply(&mut repository.repo(), stash).unwrap_err();

        assert_eq!(repository.paths_staged_over_head(), ["other.txt"]);
    }
}

mod when_the_stash_changes_a_staged_file {
    use super::*;

    #[test]
    fn refuses_naming_the_file() {
        let (repository, stash) = with_the_stashed_file_staged();

        let refused = apply(&mut repository.repo(), stash).unwrap_err();

        assert_eq!(
            refused,
            TrunkError::new(
                Code::StashOverlapsStaged,
                "This stash changes files you have staged: file.txt. Commit or unstage them, then try again."
            )
        );
    }

    #[test]
    fn leaves_everything_staged_as_it_was() {
        let (repository, stash) = with_the_stashed_file_staged();

        apply(&mut repository.repo(), stash).unwrap_err();

        assert_eq!(
            repository.paths_staged_over_head(),
            ["file.txt", "other.txt"]
        );
        assert_eq!(repository.staged_content("file.txt"), "staged since");
    }

    #[test]
    fn refuses_a_file_the_stash_holds_untracked() {
        let repository = one_commit();
        repository.write("new.txt", "stashed untracked");
        let stash = stash_with_untracked_files(&repository);
        stage(&repository.repo(), &[("new.txt", "staged since")]);

        let refused = apply(&mut repository.repo(), stash).unwrap_err();

        assert_eq!(refused.code, Code::StashOverlapsStaged);
    }
}

mod when_a_conflict_is_in_progress {
    use super::*;

    #[test]
    fn refuses_and_leaves_the_conflict() {
        let (repository, conflicting) = conflicting_with_a_commit();
        let other = stash_staged(&repository, &[("other.txt", "stashed")]);
        apply(&mut repository.repo(), conflicting).unwrap_err();

        let refused = apply(&mut repository.repo(), other).unwrap_err();

        assert_eq!(refused.code, Code::UnresolvedConflicts);
        assert!(repository.repo().index().unwrap().has_conflicts());
        assert!(!fs::exists(repository.repo_path().join("other.txt")).unwrap());
    }
}

mod when_an_unstaged_edit_is_in_the_way {
    use super::*;

    #[test]
    fn refuses_naming_the_file_and_keeps_the_edit() {
        let (repository, stash) = with_an_edit_in_the_way();

        let refused = apply(&mut repository.repo(), stash).unwrap_err();

        assert_eq!(
            refused,
            TrunkError::new(
                Code::StashOverwritesChanges,
                "Applying this stash would overwrite file.txt. Commit, stash or move what is there, then try again."
            )
        );
        repository.assert_file_content("file.txt", "unstaged edit");
    }
}

#[test]
fn refuses_a_stash_dropped_since() {
    let repository = one_commit();
    let stash = stash_staged(&repository, &[("new.txt", "stashed")]);
    crate::stash::drop(&mut repository.repo(), stash).unwrap();

    let refused = apply(&mut repository.repo(), stash).unwrap_err();

    assert_eq!(refused.code, Code::StashNotFound);
    assert!(!fs::exists(repository.repo_path().join("new.txt")).unwrap());
}
