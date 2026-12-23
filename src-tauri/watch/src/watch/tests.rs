use std::ops::ControlFlow;
use std::path::Path;
use std::sync::mpsc::{self, Receiver};
use std::thread::{self, JoinHandle};

use tempfile::TempDir;
use trunk_git::test_repo::fixture;
use trunk_git::write_gate::wait_for_turn;

use super::{Requests, Watch};
use crate::batch::Batch;
use crate::error::WatchError;

/// A watch of the worktree at `root` followed on a thread of its own, which ends once the
/// watch stops: what asks things of it, and the batches it delivers. It registers no path,
/// so only what a test asks of it reaches it.
fn followed(root: &Path) -> (Requests, Receiver<Batch>, JoinHandle<()>) {
    let root = root.to_owned();
    let (delivered, batches) = mpsc::channel();
    let (started, asking) = mpsc::channel();
    let following = thread::spawn(move || {
        let watch = Watch::of(&root, |_, _| Ok(())).unwrap();
        started.send(watch.requests()).unwrap();
        watch.follow(|batch| {
            delivered.send(batch).unwrap();
            ControlFlow::Continue(())
        });
    });

    (asking.recv().unwrap(), batches, following)
}

#[test]
fn a_watch_first_delivers_the_catch_up() {
    let (dir, _repo) = fixture();

    let (_requests, batches, _following) = followed(dir.path());

    assert_eq!(batches.recv(), Ok(Batch::Unscoped));
}

#[test]
fn a_catch_up_asked_for_later_is_delivered_too() {
    let (dir, _repo) = fixture();
    let (requests, batches, _following) = followed(dir.path());
    batches.recv().unwrap();

    requests.catch_up();

    assert_eq!(batches.recv(), Ok(Batch::Unscoped));
}

#[test]
fn covering_what_is_pending_answers_that_a_held_batch_was_covered() {
    let (dir, repo) = fixture();
    let _turn = wait_for_turn(&repo);
    let (requests, _batches, _following) = followed(dir.path());

    let (covered, receipt) = mpsc::channel();
    requests.cover_pending(move |held| covered.send(held).is_ok());

    assert_eq!(receipt.recv(), Ok(true));
}

#[test]
fn a_watch_told_to_stop_ends() {
    let (dir, _repo) = fixture();
    let (requests, batches, following) = followed(dir.path());
    batches.recv().unwrap();

    requests.stop();

    assert!(following.join().is_ok());
}

#[test]
fn a_watch_whose_listener_breaks_ends() {
    let (dir, _repo) = fixture();
    let mut delivered = Vec::new();

    Watch::of(dir.path(), |_, _| Ok(()))
        .unwrap()
        .follow(|batch| {
            delivered.push(batch);
            ControlFlow::Break(())
        });

    assert_eq!(delivered, [Batch::Unscoped]);
}

#[test]
fn a_watch_registers_the_worktree() {
    let (dir, _repo) = fixture();
    let mut registered = Vec::new();

    let watch = Watch::of(dir.path(), |_, paths| {
        registered.extend_from_slice(paths);
        Ok(())
    });

    assert!(watch.is_ok());
    assert_eq!(registered, [dir.path()]);
}

mod when_it_cannot_start {
    use super::*;

    #[test]
    fn a_path_holding_no_repository_gives_gits_reason() {
        let dir = TempDir::new().unwrap();

        let error = Watch::of(dir.path(), |_, _| Ok(())).err().unwrap();

        assert!(
            matches!(&error, WatchError::Open(git) if git.code() == git2::ErrorCode::NotFound),
            "{error:?}"
        );
    }

    #[test]
    fn a_git_file_naming_a_missing_directory_gives_gits_reason() {
        let dir = TempDir::new().unwrap();
        std::fs::write(dir.path().join(".git"), "gitdir: gone\n").unwrap();

        let error = Watch::of(dir.path(), |_, _| Ok(())).err().unwrap();

        assert!(matches!(&error, WatchError::Open(_)), "{error:?}");
    }

    #[test]
    fn a_failed_registration_gives_the_watchers_reason() {
        let (dir, _repo) = fixture();

        let error = Watch::of(dir.path(), |_, _| Err(notify::Error::generic("refused")))
            .err()
            .unwrap();

        assert!(
            matches!(&error, WatchError::Watch(_)) && error.to_string() == "refused",
            "{error:?}"
        );
    }
}
