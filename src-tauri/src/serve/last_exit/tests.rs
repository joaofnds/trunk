use super::*;

#[test]
fn the_line_a_listener_writes_reads_back_as_its_reason_on_one_line() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("data").join(NAME);

    write(
        &path,
        "this Mac has more than one account\na person can sign in to",
    )
    .unwrap();

    assert_eq!(
        read(&path).as_deref(),
        Some("this Mac has more than one account a person can sign in to")
    );
}

#[test]
fn the_line_starts_with_the_unix_time_it_was_written() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join(NAME);
    let before = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();

    write(&path, "ended when told to").unwrap();

    let line = std::fs::read_to_string(&path).unwrap();
    let (at, _reason) = line.split_once(' ').unwrap();
    assert!(at.parse::<u64>().unwrap() >= before, "{line:?}");
}

#[test]
fn a_later_exit_overwrites_the_line() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join(NAME);

    write(&path, "first").unwrap();
    write(&path, "second").unwrap();

    assert_eq!(std::fs::read_to_string(&path).unwrap().lines().count(), 1);
    assert_eq!(read(&path).as_deref(), Some("second"));
}

#[test]
fn no_line_reads_as_none() {
    let directory = tempfile::tempdir().unwrap();

    assert_eq!(read(&directory.path().join(NAME)), None);
}
