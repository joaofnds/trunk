use std::os::unix::net::UnixStream;

use crate::reviewdb::events::{self, StoreEvent};

use crate::reviewdb::tests::fixtures::full_queue::FullQueue;
use crate::reviewdb::tests::fixtures::store_feed::{
    StoreFeed, bound_socket, only_socket, ring_dir,
};
use crate::test_review::ReviewRepo;

/// A pid above any system's ceiling, so no process can hold it.
const NOBODYS_PID: u32 = 999_999;

#[test]
fn a_peer_that_connects_and_says_nothing_holds_no_announcement_back() {
    let repo = ReviewRepo::new();
    let feed = StoreFeed::on(&repo);
    let _silent_peer = UnixStream::connect(only_socket(&repo)).unwrap();

    repo.comment("behind a silent peer");

    let revision = repo.revision();
    assert_eq!(feed.announced(), [StoreEvent::Changed { revision }]);
}

#[test]
fn a_subscriber_that_refused_a_doorbell_hears_the_next_one() {
    let repo = ReviewRepo::new();
    let feed = StoreFeed::on(&repo);
    let socket = only_socket(&repo);
    let full = FullQueue::at(&socket);

    events::ring(repo.context.data_dir());

    assert!(socket.exists());
    drop(full);
    repo.comment("after a refusal");
    let revision = repo.revision();
    assert_eq!(feed.announced(), [StoreEvent::Changed { revision }]);
}

#[test]
fn a_doorbell_does_not_wait_for_a_subscriber_that_stopped_answering() {
    let repo = ReviewRepo::new();
    let socket = ring_dir(&repo).join(format!("{}-0.sock", std::process::id()));
    let _suspended = bound_socket(&socket);
    let _full = FullQueue::at(&socket);

    events::ring(repo.context.data_dir());

    assert!(socket.exists());
}

#[test]
fn a_feed_is_not_reported_dead_while_its_full_queue_drains() {
    let repo = ReviewRepo::new();
    let feed = StoreFeed::on(&repo);
    let full = FullQueue::at(&only_socket(&repo));

    drop(full);

    assert!(feed.is_live());
}

#[test]
fn a_doorbell_removes_a_socket_whose_owner_is_gone() {
    let repo = ReviewRepo::new();
    let orphan = ring_dir(&repo).join(format!("{NOBODYS_PID}-0.sock"));
    drop(bound_socket(&orphan));
    assert!(orphan.exists());

    events::ring(repo.context.data_dir());

    assert!(!orphan.exists());
}

/// `subscribe` binds its socket before it reads the revision and starts to accept, and a
/// doorbell in between is not lost only because the system queues it.
#[test]
fn a_doorbell_is_queued_by_a_socket_that_is_bound_but_not_yet_accepting() {
    let repo = ReviewRepo::new();
    let socket = ring_dir(&repo).join(format!("{}-0.sock", std::process::id()));
    let listener = bound_socket(&socket);

    events::ring(repo.context.data_dir());

    assert!(socket.exists());
    listener.set_nonblocking(true).unwrap();
    listener.accept().expect("the doorbell waits to be taken");
}
