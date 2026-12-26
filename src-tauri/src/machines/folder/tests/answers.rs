use serde_json::{Value, json};

use crate::machines::folder::Folder;

pub(super) fn listed(answer: Value) -> Folder {
    Folder::answered("m5p", Ok(Some(Ok(answer))))
}

pub(super) fn folder(path: &str, entries: Value) -> Value {
    json!({ "path": path, "repository": false, "entries": entries })
}

pub(super) fn subfolder(name: &str, modified: u64) -> Value {
    json!({ "name": name, "repository": false, "hidden": false, "modified": modified })
}
