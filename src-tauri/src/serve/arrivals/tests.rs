use std::io::Error;
use std::time::Duration;

use tokio::time::Instant;

use super::*;
use crate::serve::refusals;

/// Arrivals whose every try takes the next of `tries`, logging in `directory`.
fn arrivals_of(
    directory: &std::path::Path,
    tries: Vec<io::Result<u8>>,
) -> Arrivals<impl AsyncFnMut() -> io::Result<u8>> {
    let mut tries = tries.into_iter();

    Arrivals::new(
        async move || tries.next().expect("a try the test gives"),
        Deadlines::by_the_clock(),
        Arc::new(Refusals::at(refusals::within(directory), || {
            std::time::SystemTime::UNIX_EPOCH
        })),
    )
}

fn out_of_files() -> io::Result<u8> {
    Err(Error::other("too many open files"))
}

fn logged(directory: &std::path::Path) -> Vec<String> {
    std::fs::read_to_string(refusals::within(directory))
        .unwrap()
        .lines()
        .map(|line| line.split_once(' ').unwrap().1.to_owned())
        .collect()
}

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
    assert_eq!(logged(directory.path()), vec![line, line]);
}
