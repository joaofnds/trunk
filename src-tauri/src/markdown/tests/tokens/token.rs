use crate::markdown::tokens::Token;

pub(super) fn tag(text: &str) -> Token {
    Token::Tag(text.to_string())
}

pub(super) fn word(text: &str) -> Token {
    Token::Word(text.to_string())
}

pub(super) fn space() -> Token {
    Token::Space(" ".to_string())
}
