use super::*;
use tempfile::TempDir;

/// A private directory per call, so concurrent `cargo test` runs in one
/// working tree cannot append to or delete each other's sample file.
///
/// The sample file sits one level below the temp root, in a subdirectory
/// that does not exist yet: that missing parent is what makes the
/// directory-creating behaviour observable. The returned guard owns the
/// temp root, so hold it for the whole test.
fn scratch() -> (TempDir, std::path::PathBuf) {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("trunk-perf").join("samples.jsonl");
    (dir, path)
}

#[test]
fn appending_creates_the_directory_and_writes_one_line_each() {
    let (_dir, path) = scratch();

    assert!(!path.parent().unwrap().exists());

    append(&path, &[r#"{"a":1}"#.into(), r#"{"a":2}"#.into()]).unwrap();

    let written = std::fs::read_to_string(&path).unwrap();
    assert_eq!(written, "{\"a\":1}\n{\"a\":2}\n");
}

#[test]
fn appending_keeps_what_is_already_there() {
    let (_dir, path) = scratch();
    append(&path, &[r#"{"a":1}"#.into()]).unwrap();

    append(&path, &[r#"{"a":2}"#.into()]).unwrap();

    let written = std::fs::read_to_string(&path).unwrap();
    assert_eq!(written, "{\"a\":1}\n{\"a\":2}\n");
}

#[test]
fn truncating_empties_the_file_without_removing_it() {
    let (_dir, path) = scratch();
    append(&path, &[r#"{"a":1}"#.into()]).unwrap();

    start_over(&path).unwrap();

    assert_eq!(std::fs::read_to_string(&path).unwrap(), "");
}

#[test]
fn truncating_a_file_that_was_never_written_is_not_an_error() {
    let (_dir, path) = scratch();

    start_over(&path).unwrap();

    assert_eq!(std::fs::read_to_string(&path).unwrap(), "");
}
