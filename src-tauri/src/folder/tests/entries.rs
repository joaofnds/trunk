use std::time::SystemTime;

use crate::folder::{Entry, Folder};

pub(super) fn entry(name: &str, seconds: u64) -> Entry {
    Entry {
        name: name.into(),
        repository: false,
        hidden: false,
        modified: seconds,
    }
}

pub(super) fn entries(mut folder: Folder) -> Vec<Entry> {
    folder.entries.sort_by(|a, b| a.name.cmp(&b.name));
    folder.entries
}

pub(super) fn link_changed(path: &str) -> u64 {
    std::fs::symlink_metadata(path)
        .unwrap()
        .modified()
        .unwrap()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

pub(super) fn entries_named(entries: Vec<Entry>) -> Vec<String> {
    entries.into_iter().map(|entry| entry.name).collect()
}
