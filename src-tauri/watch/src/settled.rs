//! A barrier for a test that writes files and then starts a watch of them.

use std::path::Path;
use std::sync::mpsc;

use notify::{RecommendedWatcher, RecursiveMode, Watcher};

/// Returns once the system has numbered every file event made before the call, so a
/// watch started afterwards begins past them.
///
/// macOS numbers each file event in fseventsd, in the order the writes happened, and a
/// watch begins at the latest number fseventsd has given out. A write made just before
/// the watch began, while fseventsd was still behind, gets a number past that start, so
/// the watch reports it as a change made after it began, and a test that expects its own
/// write alone sees the setup's writes merged in. Waiting for the event of a write made
/// here, under a watch of its own, waits until fseventsd has numbered every write before
/// it. Other systems report only what happens after a watch begins, so this returns at
/// once there.
///
/// It waits with no timer of its own: the test runner ends a test that stops making
/// progress, as it ends any other.
///
/// # Panics
///
/// Panics when the barrier's watch cannot start, or ends before its file's event
/// arrives.
pub fn file_events_settled() {
    if cfg!(target_os = "macos") {
        let dir = tempfile::tempdir().expect("a directory for the barrier's file");
        let root = dir
            .path()
            .canonicalize()
            .expect("the barrier's directory resolves");
        await_own_write(&root);
    }
}

fn await_own_write(root: &Path) {
    let (events, received) = mpsc::channel();
    let mut watcher = RecommendedWatcher::new(
        move |event| drop(events.send(event)),
        notify::Config::default(),
    )
    .expect("the barrier's watch starts");
    watcher
        .watch(root, RecursiveMode::Recursive)
        .expect("the barrier's directory is watched");

    let marker = root.join("settled");
    std::fs::write(&marker, "").expect("the barrier's file is written");

    let reported = received
        .iter()
        .any(|event| event.is_ok_and(|event| event.paths.contains(&marker)));
    assert!(
        reported,
        "the barrier's watch ended before its own write was reported"
    );
}
