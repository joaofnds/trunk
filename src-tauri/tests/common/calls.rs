//! Calling a command and waiting for its answer, which a test or a test host does.
//! `trunk serve` hands each answer on as it comes, so the wait is no part of `Caller`.

use serde_json::Value;
use tauri::ipc::InvokeBody;
use trunk_lib::headless::{Answer, Caller};

/// Deliver `command` with `arguments` as the webview would, and wait for its answer.
pub(crate) fn answer(caller: &Caller, command: &str, arguments: Value) -> Answer {
    let (answered, answers) = std::sync::mpsc::sync_channel(1);

    caller.invoke(command, InvokeBody::Json(arguments), move |answer| {
        answered
            .send(answer)
            .expect("the caller waits for the answer");
    });

    answers.recv().expect("the application answers the command")
}

/// The value a command answered, or the error it rejected with, read as JSON.
pub(crate) fn in_json(answer: Answer) -> Result<Value, Value> {
    answer.map(|body| {
        body.deserialize::<Value>()
            .expect("the command answers JSON")
    })
}
