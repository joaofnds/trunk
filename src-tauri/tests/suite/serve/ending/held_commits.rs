use serde_json::json;

use crate::common::context::TestContext;
use crate::serve::fixtures::held_commit::{HeldCommit, hold_a_commit};

pub(super) fn head_summary(repository: &TestContext) -> String {
    let repo = repository.repo();
    let head = repo.head().unwrap().peel_to_commit().unwrap();

    head.summary().unwrap().unwrap().to_owned()
}

pub(super) fn told_to_terminate(repository: &TestContext) -> HeldCommit {
    let mut held = hold_a_commit(repository);
    held.server.terminate();
    held.viewer.send_until_refused(
        "ending",
        "get_user_name",
        &json!({ "path": repository.path() }),
    );

    held
}
