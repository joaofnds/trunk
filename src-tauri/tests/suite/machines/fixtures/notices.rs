use serde_json::{Value, json};
use std::sync::{Condvar, Mutex};

/// What the window was told, and what wakes a test that waits to be told more.
#[derive(Default)]
pub(crate) struct Told {
    pub notices: Mutex<Vec<Value>>,
    pub more: Condvar,
}

pub(crate) fn connected() -> Value {
    json!({ "machine": "delta", "connected": true, "reason": null, "needs_a_change": false })
}

/// What the window is told while delta is not connected, with `why` the last try at
/// it failed, when one was made.
pub(crate) fn not_connected(why: Option<&str>) -> Value {
    json!({ "machine": "delta", "connected": false, "reason": why, "needs_a_change": false })
}

/// What the window is told when the repository at `path` has a new server: that its
/// server was replaced, and that the review store there may have been written.
pub(crate) fn replaced(path: &str) -> [Value; 2] {
    [
        json!({ "repo": format!("tailnet://delta{path}"), "paths": [], "server_replaced": true }),
        Value::Null,
    ]
}
