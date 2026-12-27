/// Concatenating every token's inner string reproduces the original fragment byte for
/// byte. A `Tag` keeps its attributes, so `<img src=… alt="a b">` never shatters.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(super) enum Token {
    Tag(String),
    Word(String),
    Space(String),
}

pub(super) fn tokenize(fragment: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut rest = fragment;
    while let Some(first) = rest.chars().next() {
        if first == '<' {
            if let Some(end) = rest.find('>') {
                let (tag, tail) = rest.split_at(end + 1);
                tokens.push(Token::Tag(tag.to_string()));
                rest = tail;
            } else {
                tokens.push(Token::Word(rest.to_string()));
                rest = "";
            }
        } else if first.is_whitespace() {
            let end = rest
                .find(|c: char| !c.is_whitespace())
                .unwrap_or(rest.len());
            let (space, tail) = rest.split_at(end);
            tokens.push(Token::Space(space.to_string()));
            rest = tail;
        } else {
            let end = rest
                .find(|c: char| c.is_whitespace() || c == '<')
                .unwrap_or(rest.len());
            let (word, tail) = rest.split_at(end);
            tokens.push(Token::Word(word.to_string()));
            rest = tail;
        }
    }
    tokens
}

/// Inline elements whose open/close the word merge tracks as *context*: a del/ins
/// run must not straddle one, and a struck word keeps its wrapper (`<code>foo</code>`
/// rides inside the `<del>`). Any tag not listed here (block wrappers like `<p>`,
/// void tags) is passed through as opaque content and never enters the context stack.
const INLINE_TAGS: &[&str] = &[
    "a", "abbr", "b", "big", "cite", "code", "del", "em", "i", "ins", "kbd", "mark", "q", "s",
    "samp", "small", "span", "strong", "sub", "sup", "time", "tt", "u", "var",
];

pub(super) const VOID_TAGS: &[&str] = &[
    "area", "br", "col", "embed", "hr", "img", "input", "source", "wbr",
];

pub(super) enum TagClass {
    InlineOpen,
    InlineClose,
    Passthrough,
}

pub(super) fn tag_name(tag: &str) -> String {
    tag.trim_start_matches('<')
        .trim_start_matches('/')
        .chars()
        .take_while(char::is_ascii_alphanumeric)
        .collect::<String>()
        .to_ascii_lowercase()
}

pub(super) fn classify_tag(tag: &str) -> TagClass {
    let inner = tag.trim_start_matches('<').trim_end_matches('>');
    if inner.starts_with('!') || inner.ends_with('/') {
        return TagClass::Passthrough;
    }

    let is_close = inner.starts_with('/');
    let name = tag_name(tag);
    if !INLINE_TAGS.contains(&name.as_str()) || (!is_close && VOID_TAGS.contains(&name.as_str())) {
        return TagClass::Passthrough;
    }

    if is_close {
        TagClass::InlineClose
    } else {
        TagClass::InlineOpen
    }
}
