use crate::reviewdb::fixtures::polled_store::PolledStore;
use crate::reviewdb::fixtures::review_repo::ReviewRepo;

const NEVER_OPENED: &str = "on-a-machine-trunk-never-ran-on";

#[test]
fn poll_announces_a_foreign_commit_on_the_next_cycle() {
    let repo = ReviewRepo::new();
    let poll = PolledStore::under(repo.ctx.data_dir());

    repo.comment("from another process");

    assert_eq!(poll.changes_after_a_cycle(), 1);
}

#[test]
fn a_draft_write_triggers_no_emit() {
    let repo = ReviewRepo::new();
    let poll = PolledStore::under(repo.ctx.data_dir());

    repo.autosave_a_draft();

    assert_eq!(poll.changes_after_a_cycle(), 0);
}

#[test]
fn poll_started_before_the_stores_directory_exists_announces_the_first_commit() {
    let repo = ReviewRepo::new();
    let never_opened = repo.ctx.data_dir().join(NEVER_OPENED);
    let poll = PolledStore::under(&never_opened);

    let repo = repo.storing_under(&never_opened);
    repo.comment("the first comment on this machine");

    assert_eq!(poll.changes_after_a_cycle(), 1);
}

#[test]
fn poll_stays_silent_when_another_connection_only_creates_the_store() {
    let repo = ReviewRepo::new();
    let never_opened = repo.ctx.data_dir().join(NEVER_OPENED);
    let poll = PolledStore::under(&never_opened);

    let _created = repo.storing_under(&never_opened);

    assert_eq!(poll.changes_after_a_cycle(), 0);
}

/// Read on the poll's own thread, the baseline would take in a commit that landed before that
/// thread first ran, and never announce it.
#[test]
fn the_poll_baseline_is_read_on_the_calling_thread() {
    let repo = ReviewRepo::new();

    let poll = PolledStore::under(repo.ctx.data_dir());

    assert_eq!(poll.baseline_thread(), Some(std::thread::current().id()));
}
