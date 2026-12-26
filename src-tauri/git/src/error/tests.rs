use super::*;

fn converted(code: git2::ErrorCode) -> TrunkError {
    git2::Error::new(code, git2::ErrorClass::Reference, "boom").into()
}

#[test]
fn keeps_the_libgit2_classification_in_the_code() {
    assert_eq!(converted(git2::ErrorCode::NotFound).code, Code::GitNotFound);
}

#[test]
fn spells_an_unborn_branch_apart_from_a_missing_object() {
    assert_eq!(
        converted(git2::ErrorCode::UnbornBranch).code,
        Code::GitUnbornBranch
    );
}

#[test]
fn leaves_an_unclassified_failure_as_git_error() {
    assert_eq!(
        converted(git2::ErrorCode::GenericError).code,
        Code::GitError
    );
}

#[test]
fn leaves_the_pull_safety_copy_out_of_the_json_when_there_is_none() {
    let json = serde_json::to_value(TrunkError::new(Code::RemoteError, "boom")).unwrap();

    assert_eq!(
        json,
        serde_json::json!({"code": "remote_error", "message": "boom"})
    );
}

#[test]
fn names_the_pull_safety_copy_in_the_json_the_frontend_reads() {
    let error = TrunkError {
        pull_safety_copy: Some(CopyAfterPull::Kept {
            name: "Trunk: changes before pull".to_owned(),
        }),
        ..TrunkError::new(Code::Cancelled, "stopped")
    };

    let json = serde_json::to_value(&error).unwrap();

    assert_eq!(
        json["pull_safety_copy"],
        serde_json::json!({"kind": "kept", "name": "Trunk: changes before pull"})
    );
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

#[test]
fn an_io_failure_keeps_what_the_system_said() {
    let failed = std::io::Error::other("the disk is full");

    assert_eq!(
        TrunkError::from(failed),
        TrunkError::new(Code::IoError, "the disk is full")
    );
}
