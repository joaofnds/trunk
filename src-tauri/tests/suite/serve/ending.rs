use serde_json::Value;
use serde_json::json;

use crate::common::context::TestContext;
use crate::common::serve::answer::Answer;
use crate::common::serve::hung_login_shell::HungLoginShell;
use crate::serve::fixtures::answers::neither_events_nor_beats;
use crate::serve::fixtures::held_commit::HeldCommit;
use crate::serve::fixtures::held_commit::hold_a_commit;
use crate::serve::fixtures::server::harness;
use crate::serve::fixtures::server::repository;

fn head_summary(repository: &TestContext) -> String {
    let repo = repository.repo();
    let head = repo.head().unwrap().peel_to_commit().unwrap();
    head.summary().unwrap().unwrap().to_owned()
}

fn told_to_terminate(repository: &TestContext) -> HeldCommit {
    let mut held = hold_a_commit(repository);
    held.server.terminate();
    held.viewer.send_until_refused(
        "ending",
        "get_user_name",
        &json!({ "path": repository.path() }),
    );
    held
}

#[test]
fn finishes_a_commit_a_hook_holds_when_its_input_closes_then_ends() {
    let repository = repository();
    let mut held = hold_a_commit(&repository);

    held.viewer.close();
    held.hook.let_go();
    let committed = held.viewer.answer(held.commit);
    let to_the_end_of_output = held.viewer.rest();
    let status = held.server.exit();

    assert_eq!(committed, Answer::Ok(Value::Null));
    assert_eq!(
        neither_events_nor_beats(&to_the_end_of_output),
        Vec::<Value>::new()
    );
    assert_eq!(status.code(), Some(0));
    assert_eq!(head_summary(&repository), "held by a hook");
    assert!(!held.server.left_a_process_running());
}

#[test]
fn finishes_a_commit_a_hook_holds_when_it_is_told_to_terminate_then_ends() {
    let repository = repository();
    let mut held = told_to_terminate(&repository);

    held.hook.let_go();
    let committed = held.viewer.answer(held.commit);
    let to_the_end_of_output = held.viewer.rest();
    let status = held.server.exit();

    assert_eq!(committed, Answer::Ok(Value::Null));
    assert_eq!(
        neither_events_nor_beats(&to_the_end_of_output),
        Vec::<Value>::new()
    );
    assert_eq!(status.code(), Some(0));
    assert_eq!(head_summary(&repository), "held by a hook");
    assert!(!held.server.left_a_process_running());
}

#[test]
fn exits_at_once_when_it_is_told_to_terminate_a_second_time() {
    let repository = repository();
    let mut held = told_to_terminate(&repository);

    held.server.terminate();
    let status = held.server.exit();

    held.hook.let_go_if_still_running();
    assert_eq!(status.code(), Some(1));
}

#[test]
fn leaves_no_login_shell_behind_when_it_ends_while_one_is_still_starting() {
    let repository = repository();
    let shell = HungLoginShell::install();
    let (mut server, mut viewer) = harness().with_login_shell(&shell.path()).serve();
    viewer.call("open_repo", json!({ "path": repository.path() }));
    shell.wait_until_started();

    viewer.close();
    let status = server.exit();

    shell.wait_until_gone();
    assert_eq!(status.code(), Some(0));
}
