use proc_macro2::{TokenStream, TokenTree};

const WINDOW_WORDS: [&str; 8] = [
    "tab", "tabs", "panel", "panels", "editor", "editors", "draft", "drafts",
];

pub(super) fn messages_naming_the_window(source: &str) -> Vec<String> {
    let mut messages = Vec::new();
    collect_messages(source.parse().unwrap(), &mut messages);

    messages
}

/// Reads tokens, because a syntax visitor does not enter a macro's body.
fn collect_messages(stream: TokenStream, messages: &mut Vec<String>) {
    for token in stream {
        match token {
            TokenTree::Group(group) if !is_a_doc_comment(group.stream()) => {
                collect_messages(group.stream(), messages);
            }
            TokenTree::Literal(literal) => {
                if let syn::Lit::Str(text) = syn::Lit::new(literal)
                    && names_the_window(&text.value())
                {
                    messages.push(text.value());
                }
            }
            TokenTree::Group(_) | TokenTree::Ident(_) | TokenTree::Punct(_) => {}
        }
    }
}

/// A string without a space is a name, as of a script or an environment variable, and no
/// one reads it as a message.
fn names_the_window(text: &str) -> bool {
    text.contains(' ')
        && text
            .split(|letter: char| !letter.is_alphanumeric())
            .any(|word| WINDOW_WORDS.contains(&word.to_lowercase().as_str()))
}

fn is_a_doc_comment(attribute: TokenStream) -> bool {
    matches!(attribute.into_iter().next(), Some(TokenTree::Ident(name)) if name == "doc")
}
