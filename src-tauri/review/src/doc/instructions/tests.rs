use std::path::Path;

use super::shell_word;

#[test]
fn a_safe_path_is_one_bare_shell_word() {
    assert_eq!(
        shell_word(Path::new("/Applications/Trunk.app/Contents/MacOS/trunk")),
        "/Applications/Trunk.app/Contents/MacOS/trunk"
    );
}

#[test]
fn a_path_with_a_space_or_a_quote_is_single_quoted() {
    assert_eq!(
        shell_word(Path::new("/a/My Tools/trunk")),
        "'/a/My Tools/trunk'"
    );
    assert_eq!(
        shell_word(Path::new("/a/it's/trunk")),
        "'/a/it'\\''s/trunk'"
    );
}
