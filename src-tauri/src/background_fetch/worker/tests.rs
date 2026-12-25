#![cfg(unix)]

mod scripted_worker;

use scripted_worker::{ScriptedWorker, assert_reaped};
use trunk_git::error::Code;

#[tokio::test]
async fn a_worker_that_cannot_start_says_why() {
    let worker = ScriptedWorker::new();

    let error = worker.cannot_start().await;

    assert_eq!(
        error.message,
        "Fetch worker could not start: No such file or directory (os error 2)"
    );
}

#[tokio::test]
async fn a_deadline_ends_and_reaps_a_worker_that_never_answers() {
    let worker = ScriptedWorker::new();
    let started = worker.reports("worker");
    worker.runs("echo $$ > worker; exec /bin/cat blocked");

    let (error, pid) = worker.outlasts_its_deadline(started.pid).await;

    assert_eq!(error.code, Code::TimedOut);
    assert_reaped(pid);
}

#[tokio::test]
async fn a_deadline_covers_output_a_worker_leaves_open_after_it_exits() {
    let worker = ScriptedWorker::new();
    let exiting = worker.reports("worker");
    let descendant = worker.reports("descendant");
    worker.runs(
        "/bin/cat > /dev/null; echo $$ > worker
         /bin/sh -c 'exec 3> descendant; echo $$ >&3; read ignored < blocked' &",
    );

    let both = async { (exiting.pid.await, descendant.pid.await).0 };
    let (error, pid) = worker.outlasts_its_deadline(both).await;

    assert_eq!(error.code, Code::TimedOut);
    assert_reaped(pid);
    assert_eq!(descendant.rest.await, Ok(String::new()));
}
