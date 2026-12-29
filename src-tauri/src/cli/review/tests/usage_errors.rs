use super::parses::try_parse;

pub(super) fn assert_refuses_state(words: &[&str]) {
    let error = try_parse(&[words, &["--state", "open"]].concat()).unwrap_err();

    assert_eq!(
        error.kind(),
        clap::error::ErrorKind::UnknownArgument,
        "{error}"
    );
}

pub(super) fn assert_misses_a_positional(words: &[&str]) {
    let error = try_parse(words).unwrap_err();

    assert_eq!(
        error.kind(),
        clap::error::ErrorKind::MissingRequiredArgument,
        "{error}"
    );
}
