use serde_json::json;

use super::*;

fn request(arguments: Value) -> Option<Request> {
    Request::of("get_status", &InvokeBody::Json(arguments))
}

#[test]
fn a_command_for_another_machine_carries_the_path_on_that_machine() {
    let request = request(json!({ "path": "tailnet://delta/Users/ada/trunk", "limit": 5 }));

    assert_eq!(
        request,
        Some(Request {
            machine: "delta".into(),
            command: "get_status".into(),
            arguments: json!({ "path": "/Users/ada/trunk", "limit": 5 })
                .as_object()
                .unwrap()
                .clone(),
        })
    );
}

#[test]
fn a_command_for_a_path_on_this_machine_is_no_request() {
    assert_eq!(request(json!({ "path": "/Users/ada/trunk" })), None);
}

fn redo(expected: &str) -> Request {
    let arguments = json!({
        "path": "tailnet://delta/Users/ada/trunk",
        "expectedRepoPath": expected,
    });

    Request::of("redo_commit", &InvokeBody::Json(arguments)).unwrap()
}

#[test]
fn a_redo_for_the_repository_its_undo_ran_in_expects_the_path_on_that_machine() {
    let request = redo("tailnet://delta/Users/ada/trunk");

    assert_eq!(request.arguments["expectedRepoPath"], "/Users/ada/trunk");
}

#[test]
fn a_redo_whose_undo_ran_on_a_third_machine_still_expects_that_one() {
    let request = redo("tailnet://gamma/Users/ada/trunk");

    assert_eq!(
        request.arguments["expectedRepoPath"],
        "tailnet://gamma/Users/ada/trunk"
    );
}
