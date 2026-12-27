mod asset_requests;

use serde_json::json;

use crate::common::serve::answer::Answer;
use crate::serve::fixtures::server::harness;
use crate::serve::fixtures::server::repository;
use asset_requests::{asset_url, failure_code};

#[test]
fn answers_an_asset_request_with_the_files_bytes_and_its_type() {
    let image: &[u8] = b"\x89PNG\r\n\x1a\n\x00\xff{\"id\":1}\nnot a message\n";
    let repository = repository();
    repository.write("logo.png", image);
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
    let command = viewer.send(
        "get_status",
        json!({ "path": never_opened.path(), "ignoreWhitespace": false }),
    );
    let failures = [viewer.answer(asset), viewer.answer(command)];

    assert_eq!(failures.map(failure_code), ["not_open", "not_open"]);
}
