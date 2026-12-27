use std::ops::ControlFlow;
use std::path::Path;
use std::sync::mpsc::{self, Receiver};
use std::thread::{self, JoinHandle};

use crate::batch::Batch;
use crate::watch::{Requests, Watch};

/// With a watch that registers with no file system.
///
/// # Panics
///
/// When the watch cannot start.
#[must_use]
pub fn followed(root: &Path) -> (Requests, Receiver<Batch>, JoinHandle<()>) {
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
