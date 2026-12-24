use super::*;

fn pressed(combo: &str) -> Key {
    combo.parse().expect("a key the drive can press")
}

fn refusal(combo: &str) -> String {
    combo
        .parse::<Key>()
        .expect_err("a combination the drive refuses")
        .to_string()
}

#[test]
fn a_letter_types_itself() {
    let key = pressed("a");

    assert_eq!((key.code, key.typed, key.label), (0, 'a', 'a'));
    assert_eq!(key.held, Held::default());
}

#[test]
fn shift_types_the_capital_letter() {
    let key = pressed("Shift+a");

    assert_eq!((key.code, key.typed, key.label), (0, 'A', 'A'));
}

#[test]
fn shift_types_the_upper_symbol_of_a_key() {
    assert_eq!(pressed("Shift+/").typed, '?');
}

#[test]
fn a_symbol_only_shift_types_holds_shift() {
    assert_eq!(pressed("?"), pressed("Shift+/"));
}

#[test]
fn a_capital_letter_holds_shift() {
    assert_eq!(pressed("A"), pressed("Shift+a"));
}

#[test]
fn control_types_the_control_character_of_a_letter() {
    let key = pressed("Ctrl+a");

    assert_eq!((key.typed, key.label), ('\u{1}', 'a'));
}

#[test]
fn every_modifier_is_held_together() {
    assert_eq!(
        pressed("Meta+Shift+Ctrl+Alt+z").held,
        Held {
            meta: true,
            shift: true,
            ctrl: true,
            alt: true,
        }
    );
}

#[test]
fn a_named_key_types_the_character_appkit_gives_it() {
    let key = pressed("ArrowLeft");

    assert_eq!((key.code, key.typed), (123, '\u{f702}'));
}

#[test]
fn shift_tab_types_a_back_tab() {
    assert_eq!(pressed("Shift+Tab").typed, '\u{19}');
}

#[test]
fn the_plus_key_is_named_after_its_modifiers() {
    assert_eq!(pressed("Meta++").typed, '+');
}

mod refuses {
    use super::*;

    #[test]
    fn a_name_that_is_no_modifier() {
        assert_eq!(refusal("Super+z"), "Super is not Meta, Shift, Ctrl or Alt");
    }

    #[test]
    fn a_name_that_is_no_key() {
        assert_eq!(
            refusal("Meta+Launch"),
            "Launch is not a key the drive can press"
        );
    }

    #[test]
    fn a_character_no_ansi_key_types() {
        assert_eq!(refusal("é"), "é is not a key the drive can press");
    }

    #[test]
    fn no_key_at_all() {
        assert_eq!(refusal(""), "name a key to press");
    }
}
