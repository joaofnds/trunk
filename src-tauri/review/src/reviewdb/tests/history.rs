use trunk_git::commit_id::CommitId;
use trunk_git::error::Code;

use crate::channel::Channel;
use crate::contents::StoredReviews;
use crate::reviewdb::history::StateChange;
use crate::reviewdb::statements::Statements;
use crate::reviewdb::tests::fixtures::sent_thread::a_sent_thread;
use crate::reviewdb::threads;
use crate::thread_state::ThreadState;

#[test]
fn a_state_change_records_who_made_it_and_when() {
    let (repo, thread) = a_sent_thread(ThreadState::Open);

    repo.store
        .write(|transaction| {
            let (state, from) = (ThreadState::Addressed, Channel::Agent);
            threads::set_state(transaction, &repo.canonical, &thread, state, from, 1_001)
        })
        .unwrap();

    assert_eq!(
        repo.thread(&thread).history,
        [StateChange {
            state: ThreadState::Addressed,
            channel: Channel::Agent,
            commit: None,
            created_at: 1_001,
        }]
    );
}

#[test]
fn an_addressed_claim_keeps_the_commit_it_names() {
    let (repo, thread) = a_sent_thread(ThreadState::Open);
    let fix = CommitId::repeating('b');

    repo.store
        .write(|transaction| {
            threads::set_state_at_commit(
                transaction,
                &repo.canonical,
                &thread,
                ThreadState::Addressed,
                Channel::Agent,
                Some(fix),
                1_001,
            )
        })
        .unwrap();

    assert_eq!(repo.thread(&thread).history[0].commit, Some(fix));
}

#[test]
fn a_refused_state_change_records_nothing() {
    let (repo, thread) = a_sent_thread(ThreadState::Open);

    let refused = repo.store.write(|transaction| {
        let (state, from) = (ThreadState::Done, Channel::Agent);
        threads::set_state(transaction, &repo.canonical, &thread, state, from, 1_001)
    });

    assert_eq!(
        refused.map_err(|error| error.code),
        Err(Code::IllegalTransition)
    );
    assert_eq!(repo.thread(&thread).history, []);
}

#[test]
fn a_deleted_thread_takes_its_history_with_it() {
    let (repo, thread) = a_sent_thread(ThreadState::Dismissed);

    repo.delete_thread(&thread);

    let left: i64 = repo
        .store
        .read(|connection| {
            connection.one("SELECT count(*) FROM thread_history", [], |row| row.get(0))
        })
        .unwrap();
    assert_eq!(left, 0);
}

#[test]
fn a_history_row_in_a_state_it_does_not_know_fails_the_thread_read() {
    let (repo, _) = a_sent_thread(ThreadState::Done);
    repo.store
        .write(|transaction| transaction.run("UPDATE thread_history SET state = 'bogus'", []))
        .unwrap();

    let refused = StoredReviews::read(&repo.store, &repo.canonical)
        .err()
        .unwrap();

    assert_eq!(refused.code, Code::Store);
}

#[test]
fn a_thread_from_before_history_was_kept_records_its_next_change() {
    let (repo, thread) = a_sent_thread(ThreadState::Open);
    let upgraded = repo.upgraded_from(9);

    upgraded.mark(&thread, ThreadState::Dismissed, 1_002);

    let history = upgraded.thread(&thread).history;
    assert_eq!(history[0].state, ThreadState::Dismissed);
}
