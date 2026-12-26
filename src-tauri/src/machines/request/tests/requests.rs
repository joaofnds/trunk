use serde_json::Value;
use tauri::ipc::InvokeBody;

use crate::machines::request::Request;

pub(super) fn request(arguments: Value) -> Option<Request> {
    Request::of("get_status", &InvokeBody::Json(arguments))
}
