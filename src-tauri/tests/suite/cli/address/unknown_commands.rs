use crate::cli::fixtures::binary::trunk_review;

pub(super) fn assert_unknown(verb: &str) {
    let scratch = tempfile::tempdir().unwrap();

    let answer = trunk_review(&[verb, "SOMEID"], scratch.path());

    assert_eq!(answer.status.code(), Some(2));
}
