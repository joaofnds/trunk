use super::super::{NAME, within};
use super::*;

fn reasons(path: &Path) -> Vec<String> {
    std::fs::read_to_string(path)
        .unwrap()
        .lines()
        .map(|line| line.split_once(' ').unwrap().1.to_owned())
        .collect()
}

fn unix_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

#[test]
fn each_line_is_the_unix_time_it_was_written_and_then_the_reason() {
    let directory = tempfile::tempdir().unwrap();
    let path = within(directory.path());

    let before = unix_seconds();
    Refusals::at(path.clone()).record("Tailscale failed");
    let after = unix_seconds();

    let log = std::fs::read_to_string(&path).unwrap();
    let (at, reason) = log.strip_suffix('\n').unwrap().split_once(' ').unwrap();
    let at: u64 = at.parse().unwrap();
    assert!(
        (before..=after).contains(&at),
        "{at} is not in {before}..={after}"
    );
    assert_eq!(reason, "Tailscale failed");
}

#[test]
fn the_log_keeps_the_latest_hundred_lines_and_lets_older_ones_go() {
    let directory = tempfile::tempdir().unwrap();
    let path = within(directory.path());
    let refusals = Refusals::at(path.clone());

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

    Refusals::at(path.clone()).record("Tailscale failed\nexit status: 1");

    assert_eq!(reasons(&path), vec!["Tailscale failed exit status: 1"]);
}

#[test]
fn a_long_reason_is_cut_to_its_first_five_hundred_bytes_on_a_character() {
    let directory = tempfile::tempdir().unwrap();
    let path = within(directory.path());

    Refusals::at(path.clone()).record(&format!("a{}", "é".repeat(300)));

    assert_eq!(reasons(&path), vec![format!("a{}…", "é".repeat(249))]);
}

#[test]
fn a_log_that_is_not_utf8_still_takes_the_next_reason() {
    let directory = tempfile::tempdir().unwrap();
    let path = within(directory.path());
    std::fs::write(&path, b"1 garbled \xff\n").unwrap();

    Refusals::at(path.clone()).record("Tailscale failed");

    assert_eq!(reasons(&path), vec!["garbled \u{fffd}", "Tailscale failed"]);
}

#[test]
fn writing_a_reason_leaves_nothing_but_the_log_in_its_folder() {
    let directory = tempfile::tempdir().unwrap();

    Refusals::at(within(directory.path())).record("Tailscale failed");

    let names: Vec<_> = std::fs::read_dir(directory.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(names, vec![NAME]);
}
