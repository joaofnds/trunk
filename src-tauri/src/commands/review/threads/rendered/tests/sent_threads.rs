use serde_json::{Value, json};
use trunk_review::contents::StoredThread;
use trunk_review::target::Target;

use super::stored_threads::stored;
use crate::commands::review::threads::rendered::{Batch, RenderedThread};

pub(super) fn sent(stored: StoredThread) -> Value {
    serde_json::to_value(RenderedThread::of(stored, Batch { held: false })).unwrap()
}

pub(super) fn place(target: Target) -> Value {
    let sent = sent(stored(target));

    json!([
        sent["anchor"],
        sent["commit_oid"],
        sent["content_pin"],
        sent["whole_file"]
    ])
}
