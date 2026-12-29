mod sent_paths;

use super::GitPath;
use sent_paths::sent;

#[test]
fn a_path_sent_as_text_is_the_bytes_of_the_text() {
    assert_eq!(sent(r#""café.txt""#).as_bytes(), "café.txt".as_bytes());
}

#[test]
fn a_path_that_is_text_is_written_as_text() {
    let path = GitPath::from("café.txt");

    assert_eq!(serde_json::to_string(&path).unwrap(), r#""café.txt""#);
}

#[test]
fn a_path_that_is_not_utf8_is_written_as_its_bytes() {
    let path = GitPath::from(b"caf\xe9".as_slice());

    assert_eq!(serde_json::to_string(&path).unwrap(), "[99,97,102,233]");
}

#[test]
fn a_path_that_is_not_utf8_is_shown_with_its_bytes_escaped() {
    let path = GitPath::from(b"caf\xe9.txt".as_slice());

    assert_eq!(path.to_string(), r"caf\xe9.txt");
}

#[test]
fn a_path_sent_as_bytes_is_those_bytes() {
    assert_eq!(sent("[99, 97, 102, 233]").as_bytes(), b"caf\xe9");
}
