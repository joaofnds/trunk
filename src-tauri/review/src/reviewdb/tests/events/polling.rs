use crate::reviewdb::tests::fixtures::polled_store::PolledStore;
use crate::test_review::ReviewRepo;

const NEVER_OPENED: &str = "on-a-machine-trunk-never-ran-on";

#[test]
fn a_commit_through_another_connection_is_announced_on_the_next_cycle() {
    let repo = ReviewRepo::new();
    let poll = PolledStore::under(repo.context.data_dir());

    repo.comment("from another process");

    assert_eq!(poll.changes_after_a_cycle(), 1);
}

#[test]
fn a_draft_autosave_announces_nothing() {
    let repo = ReviewRepo::new();
    let poll = PolledStore::under(repo.context.data_dir());

    repo.autosave_a_draft();

    assert_eq!(poll.changes_after_a_cycle(), 0);
}

#[test]
fn the_first_commit_is_announced_where_the_store_had_no_folder_when_polling_began() {
    let repo = ReviewRepo::new();
    let never_opened = repo.context.data_dir().join(NEVER_OPENED);
    let poll = PolledStore::under(&never_opened);

    let repo = repo.storing_under(&never_opened);
    repo.comment("the first comment on this machine");

    assert_eq!(poll.changes_after_a_cycle(), 1);
}

#[test]
fn creating_the_store_announces_nothing() {
    let repo = ReviewRepo::new();
    let never_opened = repo.context.data_dir().join(NEVER_OPENED);
    let poll = PolledStore::under(&never_opened);

    let _created = repo.storing_under(&never_opened);

    assert_eq!(poll.changes_after_a_cycle(), 0);
}

#[test]
fn the_poll_baseline_is_read_on_the_calling_thread() {
    let repo = ReviewRepo::new();

    let poll = PolledStore::under(repo.context.data_dir());

    assert_eq!(poll.baseline_thread(), Some(std::thread::current().id()));
}
