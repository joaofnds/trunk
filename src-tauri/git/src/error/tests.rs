use super::*;

fn converted(code: git2::ErrorCode) -> TrunkError {
    git2::Error::new(code, git2::ErrorClass::Reference, "boom").into()
}

#[test]
fn keeps_the_libgit2_classification_in_the_code() {
    assert_eq!(converted(git2::ErrorCode::NotFound).code, "git_not_found");
}

#[test]
fn spells_an_unborn_branch_apart_from_a_missing_object() {
    assert_eq!(
        converted(git2::ErrorCode::UnbornBranch).code,
        "git_unborn_branch"
    );
}

#[test]
fn leaves_an_unclassified_failure_as_git_error() {
    assert_eq!(converted(git2::ErrorCode::GenericError).code, "git_error");
}

#[test]
fn leaves_the_pull_safety_copy_out_of_the_json_when_there_is_none() {
    let json: serde_json::Value =
        serde_json::from_str(&TrunkError::new("remote_error", "boom").to_json()).unwrap();

    assert_eq!(
        json,
        serde_json::json!({"code": "remote_error", "message": "boom"})
    );
}

#[test]
fn names_the_pull_safety_copy_in_the_json_the_frontend_reads() {
    let error = TrunkError::new("rebase_conflict", "stopped")
        .with_pull_safety_copy("Trunk: changes before pull");

    let json: serde_json::Value = serde_json::from_str(&error.to_json()).unwrap();

    assert_eq!(json["pull_safety_copy"], "Trunk: changes before pull");
}

#[test]
fn carries_the_libgit2_message_through() {
    let err: TrunkError = git2::Error::new(
        git2::ErrorCode::Conflict,
        git2::ErrorClass::Checkout,
        "1 conflict prevents checkout",
    )
    .into();

    assert_eq!(err.message, "1 conflict prevents checkout");
}
