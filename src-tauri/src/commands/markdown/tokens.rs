/// One atom of an HTML fragment for the word-level merge. A `Tag` is a full
/// `<…>` span with its attributes intact (so `<img src=… alt="a b">` never
/// shatters); `Word` is a run of non-space visible text; `Space` is a run of
/// whitespace. Concatenating every token's inner string reproduces the original
/// fragment byte-for-byte. `Hash + Ord` are derived so a `&[Token]` can be diffed
/// by `similar::capture_diff_slices` (the density guard) and the enum ordering is
/// variant-then-string.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(super) enum Token {
    Tag(String),
    Word(String),
    Space(String),
}

/// Split a raw HTML fragment into atomic tokens. A `<` opens a tag that runs to
/// the next `>` (attributes and entities inside ride along untouched); the rest is
/// split into alternating whitespace `Space` runs and non-space `Word` runs. A `<`
/// with no closing `>` is treated as a trailing word so tokenization always
/// terminates and stays rejoinable.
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

/// Void / self-contained tags that never open a context (they have no matching
/// close). Treated as opaque passthrough content, diffable like a word.
pub(super) const VOID_TAGS: &[&str] = &[
    "area", "br", "col", "embed", "hr", "img", "input", "source", "wbr",
];

pub(super) enum TagClass {
    InlineOpen,
    InlineClose,
    Passthrough,
}

/// The lowercase element name of a tag string (`<a href="x">` → `a`, `</strong>` → `strong`).
pub(super) fn tag_name(tag: &str) -> String {
    tag.trim_start_matches('<')
        .trim_start_matches('/')
        .chars()
        .take_while(char::is_ascii_alphanumeric)
        .collect::<String>()
        .to_ascii_lowercase()
}

/// Categorize a full `<…>` tag string for the context stack. Self-closing (`<x/>`),
/// declarations (`<!…>`), void tags, and any non-inline element are passthrough
/// content; only paired inline elements open/close context.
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
