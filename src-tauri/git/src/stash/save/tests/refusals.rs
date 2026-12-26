use std::path::Path;

use git2::Repository;

use crate::error::{Code, TrunkError};
use crate::stash::save_staged;
use crate::stash::tests::fixture::stashes;
use crate::test_repo::TestRepository;
use crate::test_repo::histories::{one_commit, with_a_file_marked_intent_to_add};
use crate::test_repo::stops::merge_stopped_on_a_conflict;

fn refusal(repository: &TestRepository) -> TrunkError {
    save_staged(&repository.repo(), "wip").unwrap_err()
}

#[test]
fn refuses_when_nothing_is_staged() {
    let repository = one_commit();

    let refused = refusal(&repository);

    assert_eq!(
        refused,
        TrunkError::new(
            Code::NothingToStash,
            "Nothing to stash. Stage changes first."
        )
    );
}

#[test]
fn refuses_unstaged_changes_alone_and_leaves_them() {
    let repository = one_commit();
    repository.write("file.txt", "unstaged edit");
    repository.write("untracked.txt", "untracked");
    let before = repository.changed_paths();

    let refused = refusal(&repository);

    assert_eq!(refused.code, Code::NothingToStash);
    assert_eq!(stashes(&repository), []);
    assert_eq!(repository.changed_paths(), before);
    repository.assert_file_content("file.txt", "unstaged edit");
}

#[test]
fn refuses_a_file_marked_intent_to_add_alone() {
    let repository = with_a_file_marked_intent_to_add("new.txt");

    let refused = refusal(&repository);

    assert_eq!(refused.code, Code::NothingToStash);
}

#[test]
fn refuses_while_a_conflict_is_unresolved() {
    let repository = merge_stopped_on_a_conflict();

    let refused = refusal(&repository);

    assert_eq!(refused.code, Code::ConflictedIndex);
    assert_eq!(stashes(&repository), []);
}

#[test]
fn refuses_before_the_first_commit() {
    let repository = TestRepository::new_empty();

    assert_eq!(refusal(&repository).code, Code::UnbornBranch);
}

#[test]
fn refuses_in_a_bare_repository() {
    let dir = tempfile::tempdir().unwrap();
    let repo = Repository::init_bare(dir.path()).unwrap();

    let refused = save_staged(&repo, "wip").unwrap_err();

    assert_eq!(refused.code, Code::BareRepo);
}

mod a_staged_submodule {
    use super::*;

    fn assert_refused_and_left_staged(repository: &TestRepository) {
        let refused = refusal(repository);

        assert_eq!(refused.code, Code::Unsupported);
        assert_eq!(stashes(repository), []);
        repository.assert_file_staged("module");
    }

    fn unstage_path(repository: &TestRepository, name: &str) {
        let mut index = repository.repo().index().unwrap();
        index.remove_path(Path::new(name)).unwrap();
        index.write().unwrap();
    }

    #[test]
    fn is_refused_when_it_moved_to_another_commit() {
        let repository = one_commit();
        repository.commit_submodule("module");
        repository.move_submodule("module");
        crate::test_repo::stage_path(&repository.repo(), "module");

        assert_refused_and_left_staged(&repository);
    }

    #[test]
    fn is_refused_when_its_removal_is_staged() {
        let repository = one_commit();
        repository.commit_submodule("module");
        std::fs::remove_dir_all(repository.repo_path().join("module")).unwrap();
        unstage_path(&repository, "module");

        assert_refused_and_left_staged(&repository);
    }

    #[test]
    fn is_refused_when_it_replaces_a_file() {
        let repository = TestRepository::builder()
            .with_file("module", "a file")
            .with_commit("base")
            .build();
        std::fs::remove_file(repository.repo_path().join("module")).unwrap();
        repository.stage_submodule("module");

        assert_refused_and_left_staged(&repository);
    }
}
