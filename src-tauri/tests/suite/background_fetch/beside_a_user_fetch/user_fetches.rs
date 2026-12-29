use std::thread;
use std::thread::JoinHandle;

use serde_json::{Value, json};

use crate::background_fetch::fixtures::blocked_fetch::BlockedFetch;
use crate::common::application::invoke;

pub(super) fn user_fetch_behind(blocked: &BlockedFetch) -> JoinHandle<Result<Value, Value>> {
    let caller = blocked.harness.caller();
    let path = blocked.path().to_owned();
    let user = thread::spawn(move || invoke(&caller, "git_fetch", json!({ "path": path })));
    blocked.until_another_waits();

    user
}
