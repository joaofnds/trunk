use serde_json::Value;
use trunk_lib::watcher::WatcherState;

use crate::common::application::invoke;
use crate::host::fixtures::application::boot;

pub(super) fn refusal(command: &str, args: Value) -> Value {
    let host = boot(WatcherState::disabled());

    invoke(host.caller(), command, args).unwrap_err()["code"].clone()
}
