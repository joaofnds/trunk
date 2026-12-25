use serde_json::Value;
use tauri::ipc::InvokeBody;
use trunk_lib::headless::{Answer, Caller};

pub(crate) fn answer(caller: &Caller, command: &str, arguments: Value) -> Answer {
    let (answered, answers) = std::sync::mpsc::sync_channel(1);

    caller.invoke(command, InvokeBody::Json(arguments), move |answer| {
        answered
            .send(answer)
            .expect("the caller waits for the answer");
    });

    answers.recv().expect("the application answers the command")
}

pub(crate) fn in_json(answer: Answer) -> Result<Value, Value> {
    answer.map(|body| {
        body.deserialize::<Value>()
            .expect("the command answers JSON")
    })
}
