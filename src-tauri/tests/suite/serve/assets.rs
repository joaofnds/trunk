use serde_json::Value;
use serde_json::json;

use crate::common::context::TestContext;
use crate::common::serve::answer::Answer;
use crate::serve::fixtures::server::harness;
use crate::serve::fixtures::server::repository;

fn asset_url(repository: &TestContext, path: &str) -> String {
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

/// The code of a failure, which a command rejects with as a string holding JSON.
fn failure_code(answer: Answer) -> String {
    let Answer::Err(Value::String(failure)) = answer else {
        panic!("not a failure as a command rejects with one: {answer:?}");
    };
    let failure: Value = serde_json::from_str(&failure).unwrap();
    failure["code"].as_str().unwrap().to_owned()
}

#[test]
fn answers_an_asset_request_with_the_files_bytes_and_its_type() {
    let image: &[u8] = b"\x89PNG\r\n\x1a\n\x00\xff{\"id\":1}\nnot a message\n";
    let repository = repository();
    std::fs::write(repository.repo_path().join("logo.png"), image).unwrap();
    let (_server, mut viewer) = harness().serve();
    viewer.call("open_repo", json!({ "path": repository.path() }));

    let asked = viewer.send_asset(&asset_url(&repository, "logo.png"));
    let next = viewer.send("get_user_name", json!({ "path": repository.path() }));
    viewer.close();

    assert_eq!(
        viewer.answer(asked),
        Answer::Raw {
            mime: "image/png".into(),
            bytes: image.to_vec()
        }
    );
    assert!(matches!(viewer.answer(next), Answer::Ok(_)));
}

#[test]
fn answers_an_asset_request_that_fails_as_a_command_that_fails_the_same_way() {
    let never_opened = repository();
    let (_server, mut viewer) = harness().serve();

    let asset = viewer.send_asset(&asset_url(&never_opened, "logo.png"));
    let command = viewer.send("get_status", json!({ "path": never_opened.path() }));
    let failures = [viewer.answer(asset), viewer.answer(command)];

    assert_eq!(failures.map(failure_code), ["not_open", "not_open"]);
}
