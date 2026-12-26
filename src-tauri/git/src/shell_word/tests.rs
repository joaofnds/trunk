use super::*;

#[test]
fn is_bare_when_every_character_is_safe() {
    assert_eq!(
        shell_word(Path::new("/Applications/Trunk.app/Contents/MacOS/trunk")),
        "/Applications/Trunk.app/Contents/MacOS/trunk"
    );
}

#[test]
fn is_quoted_around_a_space() {
    assert_eq!(
        shell_word(Path::new("/a/My Tools/trunk")),
        "'/a/My Tools/trunk'"
    );
}

#[test]
fn escapes_a_quote_of_its_own() {
    assert_eq!(
        shell_word(Path::new("/a/it's/trunk")),
        "'/a/it'\\''s/trunk'"
    );
}
