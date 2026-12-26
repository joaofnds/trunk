use serde_json::Value;
use tauri_plugin_updater::Update;
use trunk_git::error::{Code, TrunkError};
use trunk_update_release::Target;

use crate::updates::feed::offered;
use crate::updates::fixture::updating_app;

pub(super) fn offer(target: Target, feed: &Value) -> Result<Option<Update>, TrunkError> {
    let app = updating_app();

    offered(app.handle(), target, feed.to_string().as_bytes())
}

pub(super) fn code<T>(result: Result<T, TrunkError>) -> Option<Code> {
    result.err().map(|error| error.code)
}
