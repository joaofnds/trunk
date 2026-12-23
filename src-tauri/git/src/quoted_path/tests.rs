use super::*;

#[test]
fn a_path_without_quotes_is_itself() {
    assert_eq!(unquote(b"a file.txt"), Ok(b"a file.txt".to_vec()));
}

#[test]
fn an_escaped_quote_and_backslash_are_themselves() {
    assert_eq!(unquote(br#""a\"b\\c""#), Ok(br#"a"b\c"#.to_vec()));
}

#[test]
fn a_named_escape_is_its_control_character() {
    assert_eq!(
        unquote(br#""\a\b\t\n\v\f\r""#),
        Ok(b"\x07\x08\t\n\x0b\x0c\r".to_vec())
    );
}

#[test]
fn three_octal_digits_are_one_byte() {
    assert_eq!(unquote(br#""\303\251\377""#), Ok(b"\xc3\xa9\xff".to_vec()));
}

mod a_broken_quoting_is_refused {
    use super::*;

    #[test]
    fn without_its_closing_quote() {
        assert!(unquote(br#""a"#).is_err());
    }

    #[test]
    fn when_it_ends_in_a_backslash() {
        assert!(unquote(br#""a\""#).is_err());
    }

    #[test]
    fn at_an_unknown_escape() {
        assert_eq!(unquote(br#""\x""#), Err(UNKNOWN_ESCAPE));
    }

    #[test]
    fn at_an_octal_escape_past_one_byte() {
        assert_eq!(unquote(br#""\477""#), Err(UNKNOWN_ESCAPE));
    }

    #[test]
    fn at_an_octal_escape_cut_short() {
        assert_eq!(unquote(br#""\30""#), Err(BROKEN_OCTAL));
    }

    #[test]
    fn at_an_octal_escape_with_a_digit_past_seven() {
        assert_eq!(unquote(br#""\308""#), Err(BROKEN_OCTAL));
    }
}
