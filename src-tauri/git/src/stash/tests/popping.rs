use super::fixture::{
    conflicting_with_a_commit, stashes, with_an_edit_in_the_way, with_another_file_staged,
    with_the_stashed_file_staged,
};
use crate::error::{Code, TrunkError};
use crate::stash::{POP_CONFLICT_MESSAGE, pop};

#[test]
fn brings_the_change_back_and_drops_the_entry() {
    let (repository, stash) = with_another_file_staged();

    pop(&mut repository.repo(), stash).unwrap();

    repository.assert_file_content("file.txt", "stashed");
    assert_eq!(stashes(&repository), []);
}

#[test]
fn keeps_another_file_staged() {
    let (repository, stash) = with_another_file_staged();

    pop(&mut repository.repo(), stash).unwrap();

    assert_eq!(repository.paths_staged_over_head(), ["other.txt"]);
}

mod keeps_the_entry {
    use super::*;

    #[test]
    fn when_it_conflicts_with_a_commit_made_since() {
        let (repository, stash) = conflicting_with_a_commit();

        let refused = pop(&mut repository.repo(), stash).unwrap_err();

        assert_eq!(
            refused,
            TrunkError::new(Code::ConflictState, POP_CONFLICT_MESSAGE)
        );
        assert_eq!(stashes(&repository)[0].oid, stash);
    }

    #[test]
    fn when_it_changes_a_staged_file() {
        let (repository, stash) = with_the_stashed_file_staged();

        let refused = pop(&mut repository.repo(), stash).unwrap_err();

        assert_eq!(refused.code, Code::StashOverlapsStaged);
        assert_eq!(stashes(&repository)[0].oid, stash);
    }

    #[test]
    fn when_an_unstaged_edit_is_in_the_way() {
        let (repository, stash) = with_an_edit_in_the_way();

        let refused = pop(&mut repository.repo(), stash).unwrap_err();

        assert_eq!(refused.code, Code::StashOverwritesChanges);
        assert_eq!(stashes(&repository)[0].oid, stash);
    }
}
