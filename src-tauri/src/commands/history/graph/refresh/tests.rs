mod published_repository;

use trunk_git::test_repo::delete_loose_object;

use super::*;
use published_repository::PublishedRepository;

const NOTHING_SHOWN: GraphRevision = GraphRevision::numbered(0);

#[test]
fn a_worktree_refresh_reuses_history_without_reading_its_objects() {
    let repository = PublishedRepository::new();
    delete_loose_object(&repository.open(), repository.root);
    repository.save_a_file();

    let refreshed = repository.refresh(NOTHING_SHOWN).unwrap();

    assert_eq!(refreshed.commits.len(), 2);
    assert_eq!(refreshed.commits[1].summary, "root");
}

#[test]
fn a_refresh_that_changes_no_row_sends_none_to_a_caller_showing_them() {
    let repository = PublishedRepository::new();
    repository.save_a_file();
    let shown = repository.refresh(NOTHING_SHOWN).unwrap();
    repository.save_a_file();

    let refreshed = repository.refresh(shown.revision);

    assert!(refreshed.is_none());
}

#[test]
fn a_refresh_sends_the_rows_to_a_caller_showing_an_older_graph() {
    let repository = PublishedRepository::new();
    let shown = repository.refresh(NOTHING_SHOWN).unwrap();
    repository.save_a_file();

    let refreshed = repository.refresh(shown.revision).unwrap();

    assert!(refreshed.revision > shown.revision);
    assert_eq!(refreshed.commits.len(), 2);
}
