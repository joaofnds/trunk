//! Calling a command and waiting for its answer, which a test or a test host does.
//! `trunk serve` hands each answer on as it comes, so the wait is no part of `Caller`.

use serde_json::Value;
use tauri::ipc::InvokeBody;
use trunk_lib::headless::{Answer, Caller};

/// Deliver `command` with `arguments` as the webview would, and wait for its answer.
///
/// # Panics
///
/// Panics when the application drops the command without answering it.
pub(crate) fn answer(caller: &Caller, command: &str, arguments: Value) -> Answer {
    let (answered, answers) = std::sync::mpsc::sync_channel(1);

    caller.invoke(command, InvokeBody::Json(arguments), move |answer| {
        answered
            .send(answer)
            .expect("the caller waits for the answer");
    });

    answers.recv().expect("the application answers the command")
}
