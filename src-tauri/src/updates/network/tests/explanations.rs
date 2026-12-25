use trunk_git::error::TrunkError;

/// A transport error prints the address it was for, and a release's address is signed.
pub(super) fn assert_says_why_without_the_address(error: &TrunkError, what: &str) {
    let why = error.message.strip_prefix(&format!("{what}: "));

    assert!(why.is_some_and(|why| !why.is_empty()), "{error}");
    assert!(!error.message.contains("private-test-token"), "{error}");
}
