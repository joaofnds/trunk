use std::time::Duration;

use super::super::{NAME, within};
use super::*;

fn reasons(path: &Path) -> Vec<String> {
    std::fs::read_to_string(path)
        .unwrap()
        .lines()
        .map(|line| line.split_once(' ').unwrap().1.to_owned())
        .collect()
}

fn log_at(path: &Path) -> Refusals {
    Refusals::at(path.to_owned(), || {
        UNIX_EPOCH + Duration::from_secs(1_700_000_000)
    })
}

#[test]
fn each_line_is_the_unix_time_it_was_written_and_then_the_reason() {
    let directory = tempfile::tempdir().unwrap();
    let path = within(directory.path());

    log_at(&path).record("Tailscale failed");

    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "1700000000 Tailscale failed\n"
    );
}

#[test]
fn the_log_keeps_the_latest_hundred_lines_and_lets_older_ones_go() {
    let directory = tempfile::tempdir().unwrap();
    let path = within(directory.path());
    let refusals = log_at(&path);

    for reason in 0..=100 {
        refusals.record(&reason.to_string());
    }

    let latest: Vec<String> = (1..=100).map(|reason| reason.to_string()).collect();
    assert_eq!(reasons(&path), latest);
}

#[test]
fn a_reason_over_several_lines_is_kept_on_one() {
    let directory = tempfile::tempdir().unwrap();
    let path = within(directory.path());

    log_at(&path).record("Tailscale failed\nexit status: 1");

    assert_eq!(reasons(&path), vec!["Tailscale failed exit status: 1"]);
}

#[test]
fn a_long_reason_is_cut_to_its_first_five_hundred_bytes_on_a_character() {
    let directory = tempfile::tempdir().unwrap();
    let path = within(directory.path());

    log_at(&path).record(&format!("a{}", "é".repeat(300)));

    assert_eq!(reasons(&path), vec![format!("a{}…", "é".repeat(249))]);
}

#[test]
fn a_log_that_is_not_utf8_still_takes_the_next_reason() {
    let directory = tempfile::tempdir().unwrap();
    let path = within(directory.path());
    std::fs::write(&path, b"1 garbled \xff\n").unwrap();

    log_at(&path).record("Tailscale failed");

    assert_eq!(reasons(&path), vec!["garbled \u{fffd}", "Tailscale failed"]);
}

#[test]
fn writing_a_reason_leaves_nothing_but_the_log_in_its_folder() {
    let directory = tempfile::tempdir().unwrap();

    log_at(&within(directory.path())).record("Tailscale failed");

    let names: Vec<_> = std::fs::read_dir(directory.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(names, vec![NAME]);
}
