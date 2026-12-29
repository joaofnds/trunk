use serde_json::Value;

use crate::common::context::TestContext;
use crate::common::serve::answer::Answer;

pub(super) fn asset_url(repository: &TestContext, path: &str) -> String {
    tauri::Url::parse_with_params(
        "trunk-asset://asset/",
        [
            ("repo", repository.path().as_str()),
            ("rev", "working-tree"),
            ("path", path),
        ],
    )
    .unwrap()
    .into()
}

pub(super) fn failure_code(answer: Answer) -> String {
    let Answer::Err(Value::String(failure)) = answer else {
        panic!("not a failure as a command rejects with one: {answer:?}");
    };

    let failure: Value = serde_json::from_str(&failure).unwrap();

    failure["code"].as_str().unwrap().to_owned()
}
