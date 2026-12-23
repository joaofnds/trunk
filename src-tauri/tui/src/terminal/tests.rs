use super::{answered_attributes, from_env, from_xtversion};
use crate::rails::Glyphs;

fn env<'a>(vars: &'a [(&str, &str)]) -> impl Fn(&str) -> Option<String> + 'a {
    |name| {
        vars.iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| (*value).to_owned())
    }
}

#[test]
fn kitty_is_known_by_its_term() {
    assert_eq!(
        from_env(env(&[("TERM", "xterm-kitty")])),
        Some(Glyphs::Branch)
    );
}

#[test]
fn ghostty_is_known_by_its_term() {
    assert_eq!(
        from_env(env(&[("TERM", "xterm-ghostty")])),
        Some(Glyphs::Branch)
    );
}

#[test]
fn ghostty_is_known_by_its_program_name() {
    let vars = [("TERM", "xterm-256color"), ("TERM_PROGRAM", "ghostty")];

    assert_eq!(from_env(env(&vars)), Some(Glyphs::Branch));
}

#[test]
fn another_terminal_is_left_to_the_query() {
    let vars = [
        ("TERM", "xterm-256color"),
        ("TERM_PROGRAM", "Apple_Terminal"),
    ];

    assert_eq!(from_env(env(&vars)), None);
}

#[test]
fn the_override_wins_either_way() {
    let forced_box = [("TERM", "xterm-kitty"), ("TRUNK_TUI_GLYPHS", "box")];
    let forced_branch = [("TERM", "dumb"), ("TRUNK_TUI_GLYPHS", "branch")];

    assert_eq!(from_env(env(&forced_box)), Some(Glyphs::Box));
    assert_eq!(from_env(env(&forced_branch)), Some(Glyphs::Branch));
}

#[test]
fn rex_is_known_by_its_xtversion_reply() {
    assert_eq!(
        from_xtversion(b"\x1bP>|rex 1.0.0\x1b\\\x1b[?62;22c"),
        Glyphs::Branch
    );
}

#[test]
fn kitty_is_known_by_its_xtversion_reply() {
    assert_eq!(
        from_xtversion(b"\x1bP>|kitty(0.39.1)\x1b\\\x1b[?62;c"),
        Glyphs::Branch
    );
}

#[test]
fn ghostty_is_known_by_its_xtversion_reply() {
    assert_eq!(
        from_xtversion(b"\x1bP>|ghostty 1.2.0\x1b\\\x1b[?62;22c"),
        Glyphs::Branch
    );
}

#[test]
fn another_or_no_xtversion_reply_gets_the_box_set() {
    assert_eq!(
        from_xtversion(b"\x1bP>|tmux 3.5\x1b\\\x1b[?1;2c"),
        Glyphs::Box
    );
    assert_eq!(from_xtversion(b"\x1b[?1;2c"), Glyphs::Box);
    assert_eq!(from_xtversion(b""), Glyphs::Box);
}

#[test]
fn the_wait_ends_when_the_device_attributes_answer_is_whole() {
    assert!(!answered_attributes(b"\x1bP>|rex 1.0\x1b\\\x1b[?62;2"));
    assert!(answered_attributes(b"\x1bP>|rex 1.0\x1b\\\x1b[?62;22c"));
}
