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
