mod sample_files;

use super::*;
use sample_files::scratch;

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
