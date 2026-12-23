use crate::commands::markdown::tokens::{Token, tokenize};

fn tag(text: &str) -> Token {
    Token::Tag(text.to_string())
}

fn word(text: &str) -> Token {
    Token::Word(text.to_string())
}

fn space() -> Token {
    Token::Space(" ".to_string())
}

#[test]
fn a_tag_with_several_attributes_is_one_token() {
    let image = r#"<img src="x" alt="a b">"#;

    assert_eq!(tokenize(image), [tag(image)]);
}

#[test]
fn text_splits_into_words_and_spaces_around_a_tag() {
    assert_eq!(
        tokenize("a<br>b c"),
        [word("a"), tag("<br>"), word("b"), space(), word("c")]
    );
}

#[test]
fn an_entity_stays_whole_inside_its_word() {
    assert_eq!(
        tokenize("a&amp;b &lt;"),
        [word("a&amp;b"), space(), word("&lt;")]
    );
}

#[test]
fn the_tokens_of_a_fragment_join_back_into_it() {
    let fragment =
        r#"<p>the <strong>quick</strong> <code>fox</code><br>&amp; <a href="x">jumps</a></p>"#;

    let joined: String = tokenize(fragment)
        .into_iter()
        .map(|token| match token {
            Token::Tag(text) | Token::Word(text) | Token::Space(text) => text,
        })
        .collect();

    assert_eq!(joined, fragment);
}
