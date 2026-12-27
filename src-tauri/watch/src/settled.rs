use std::path::Path;
use std::sync::mpsc;

use notify::{RecommendedWatcher, RecursiveMode, Watcher};

/// macOS numbers each file event in fseventsd, and a watch begins at the latest number
/// given out, so a write made just before it, while fseventsd was behind, is reported as
/// made after.
///
/// Waiting for the event of a write made here waits until fseventsd has numbered every
/// write before it. Other systems report only what happens after a watch begins.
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
