use std::sync::{Condvar, Mutex};

use serde_json::{Value, json};
use trunk_lib::repo_changed::{RepoChanged, WhatChanged};

#[derive(Default)]
pub(crate) struct Told {
    pub notices: Mutex<Vec<Value>>,
    pub more: Condvar,
}

pub(crate) fn connected() -> Value {
    json!({ "machine": "delta", "connected": true, "reason": null, "needs_a_change": false })
}

pub(crate) fn not_connected(why: Option<&str>) -> Value {
    json!({ "machine": "delta", "connected": false, "reason": why, "needs_a_change": false })
}

pub(crate) fn replaced(path: &str) -> [Value; 2] {
    let change = RepoChanged {
        repo: format!("tailnet://delta{path}").into(),
        change: WhatChanged::ServerReplaced,
    };

    [serde_json::to_value(change).unwrap(), Value::Null]
}
