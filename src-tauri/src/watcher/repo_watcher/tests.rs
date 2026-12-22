use std::path::PathBuf;

use trunk_watch::changes::Paths;

use super::*;
use crate::watcher::start::open_for_watching;

fn paths(names: &[&str]) -> Changes {
    Changes::Paths(Paths::of(names.iter().map(PathBuf::from)).unwrap())
}

#[test]
fn a_full_refresh_covers_queued_changes_and_leaves_later_ones() {
    let directory = tempfile::tempdir().unwrap();
    let repo = git2::Repository::init(directory.path()).unwrap();
    let (_, writers) = open_for_watching(directory.path()).unwrap();
    let turn = trunk_git::write_gate::wait_for_turn(&repo);
    let (outbox, inbox) = mpsc::channel();
    let (covered, receipt) = oneshot::channel();
    let (delivered, changes) = mpsc::channel();
    outbox.send(Message::CatchUp).unwrap();
    outbox.send(Message::CoverPending(covered)).unwrap();
    outbox
        .send(Message::Changes(paths(&["later.txt"])))
        .unwrap();

    let watcher = std::thread::spawn(move || {
        pace(&inbox, Some(&writers), |batch| {
            delivered.send(batch).is_ok()
        });
    });
    let covered = receipt.blocking_recv().unwrap();
    drop(turn);
    let released = changes.recv();
    outbox.send(Message::Stop).unwrap();
    watcher.join().unwrap();

    assert_eq!((covered, released.unwrap()), (true, paths(&["later.txt"])));
}

#[test]
fn a_read_reaches_no_pacer() {
    let (pacer, inbox) = mpsc::channel();
    let read = notify::Event::new(notify::EventKind::Access(notify::event::AccessKind::Read))
        .add_path("/repo/a".into());

    forward_changes(&pacer, Ok(read));

    assert!(inbox.try_recv().is_err());
}
