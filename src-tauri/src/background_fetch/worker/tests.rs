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
        "read request; echo $$ > worker
         /bin/sh -c 'exec 3> descendant; echo $$ >&3; read ignored < blocked' &",
    );

    let both = async { (exiting.pid.await, descendant.pid.await).0 };
    let (error, pid) = worker.outlasts_its_deadline(both).await;

    assert_eq!(error.code, Code::TimedOut);
    assert_reaped(pid);
    assert_eq!(descendant.rest.await, Ok(String::new()));
}

#[tokio::test]
async fn a_deadline_ends_and_reaps_a_worker_that_never_finishes_writing() {
    let worker = ScriptedWorker::new();
    let writing = worker.reports("worker");
    worker.runs(
        "read request; echo 'asks to write'; read may
         echo $$ > worker; exec /bin/cat blocked",
    );

    let (error, pid) = worker.outlasts_its_deadline(writing.pid).await;

    assert_eq!(error.code, Code::TimedOut);
    assert_reaped(pid);
}

#[tokio::test]
async fn the_writes_have_a_deadline_of_their_own() {
    let worker = ScriptedWorker::new();
    let downloading = worker.reports("downloading");
    let writing = worker.reports("writing");
    worker.runs(
        "read request; echo $$ > downloading; read go < blocked
         echo 'asks to write'; read may
         echo $$ > writing; read go < blocked
         echo '{\"error\":null,\"metadata_written\":true}'",
    );

    let outcome = worker
        .takes_most_of_a_deadline_at_each([downloading.pid, writing.pid])
        .await;

    assert!(outcome.unwrap().metadata_written);
}

#[tokio::test]
async fn a_worker_that_asks_once_the_fetch_was_cancelled_is_not_let_write() {
    let worker = ScriptedWorker::new();
    let asking = worker.reports("worker");
    worker.runs(
        "read request; exec 3> worker; echo $$ >&3; read go < blocked
         echo 'asks to write'; read may && echo \"$may\" >&3",
    );

    let error = worker.is_cancelled_before_it_asks(asking.pid).await;

    assert_eq!(error.code, Code::Cancelled);
    assert_eq!(asking.rest.await, Ok(String::new()));
}
