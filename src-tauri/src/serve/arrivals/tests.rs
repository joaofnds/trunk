mod tries;

use std::time::Duration;

use tokio::time::Instant;

use crate::serve::refusals::{self, test_reasons::reasons};
use tries::{arrivals_of, out_of_files};

#[tokio::test(start_paused = true)]
async fn each_failed_try_waits_a_second_before_the_next() {
    let directory = tempfile::tempdir().unwrap();
    let mut arrivals = arrivals_of(
        directory.path(),
        vec![out_of_files(), out_of_files(), Ok(7)],
    );
    let started = Instant::now();

    let connection = arrivals.next().await;

    assert_eq!((connection, started.elapsed()), (7, Duration::from_secs(2)));
}

#[tokio::test(start_paused = true)]
async fn failures_in_a_row_are_logged_once_and_again_after_a_connection_came() {
    let directory = tempfile::tempdir().unwrap();
    let mut arrivals = arrivals_of(
        directory.path(),
        vec![out_of_files(), out_of_files(), Ok(1), out_of_files(), Ok(2)],
    );

    arrivals.next().await;
    arrivals.next().await;

    let line = "could not take a connection: too many open files";
    assert_eq!(
        reasons(&refusals::within(directory.path())),
        vec![line, line]
    );
}
