use std::ops::ControlFlow;
use std::path::Path;
use std::sync::mpsc::{self, Receiver};

use trunk_watch::batch::Batch;
use trunk_watch::watch::Watch;

use super::*;

/// What asks things of a watch of the repository at `root`, followed on a thread of its
/// own, and the batches it delivers.
fn followed(root: &Path) -> (Requests, Receiver<Batch>) {
    let root = root.to_owned();
    let (delivered, batches) = mpsc::channel();
    let (started, asking) = mpsc::channel();
    std::thread::spawn(move || {
        let watch = Watch::of(&root, |_, _| Ok(())).unwrap();
        started.send(watch.requests()).unwrap();
        watch.follow(|batch| {
            delivered.send(batch).unwrap();
            ControlFlow::Continue(())
        });
    });

    (asking.recv().unwrap(), batches)
}

#[tokio::test]
async fn an_abandoned_full_refresh_requests_a_catch_up() {
    let directory = tempfile::tempdir().unwrap();
    let repo = git2::Repository::init(directory.path()).unwrap();
    let turn = trunk_git::write_gate::wait_for_turn(&repo);
    let (watch, batches) = followed(directory.path());

    let refresh = WatchRefresh::request(watch).await;
    drop(refresh);
    drop(turn);

    assert_eq!(batches.recv(), Ok(Batch::Unscoped));
}
