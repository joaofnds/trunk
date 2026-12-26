use std::path::Path;

use proc_macro2::{TokenStream, TokenTree};

use crate::shipped_code::shipped_files;

const WINDOW_WORDS: [&str; 8] = [
    "tab", "tabs", "panel", "panels", "editor", "editors", "draft", "drafts",
];

/// A string without a space is a name, as of a script or an environment variable, and no
/// one reads it as a message.
fn names_the_window(text: &str) -> bool {
    text.contains(' ')
        && text
            .split(|letter: char| !letter.is_alphanumeric())
            .any(|word| WINDOW_WORDS.contains(&word.to_lowercase().as_str()))
}

fn messages_naming_the_window(source: &str) -> Vec<String> {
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

fn is_a_doc_comment(attribute: TokenStream) -> bool {
    matches!(attribute.into_iter().next(), Some(TokenTree::Ident(name)) if name == "doc")
}

#[test]
fn a_message_naming_a_part_of_the_window_is_found() {
    let source = r#"
        /// Shown in the editor.
        fn f() -> Error {
            Error::new(format!("{path} is open in a tab: close it"))
        }
        const SCRIPT: &str = "editor.sh";
        const STALE: &str = "The table changed after it was read";
    "#;

    assert_eq!(
        messages_naming_the_window(source),
        ["{path} is open in a tab: close it"]
    );
}

#[test]
fn trunk_git_says_what_happened_and_leaves_the_window_to_its_callers() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("git/src/lib.rs");

    let messages: Vec<String> = shipped_files(&root)
        .iter()
        .flat_map(|file| messages_naming_the_window(&std::fs::read_to_string(file).unwrap()))
        .collect();

    assert_eq!(
        messages,
        Vec::<String>::new(),
        "the terminal app shows these too. Say what happened here, and what to do about it in src/lib/window-words.ts"
    );
}
