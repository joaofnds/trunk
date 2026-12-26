use crate::cli::fixtures::binary::{trunk, trunk_review};

pub(super) fn assert_prints_without_a_window(word: &str, expected: &str) {
    let scratch = tempfile::TempDir::new().unwrap();

    let out = trunk(scratch.path(), &[word], scratch.path());

    assert_eq!(out.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains(expected), "{stdout}");
}

pub(super) fn assert_refuses_json(words: &[&str]) {
    let scratch = tempfile::TempDir::new().unwrap();

    let out = trunk_review(&[words, &["--json"]].concat(), scratch.path());

    assert_eq!(
        out.status.code(),
        Some(2),
        "stdout {:?} stderr {:?}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
    );
}
