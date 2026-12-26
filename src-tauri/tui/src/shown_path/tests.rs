use super::*;

#[test]
fn a_path_that_is_not_utf_8_reads_with_a_replacement_character() {
    assert_eq!(shown_path(&b"caf\xe9"[..].into()), "caf\u{fffd}");
}
