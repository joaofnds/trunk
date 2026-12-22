//! Reads every `#[tauri::command]` out of the application's own sources.
//!
//! The scan reads tokens, because a syntax visitor does not enter a macro's body.

#![allow(
    dead_code,
    reason = "each suite that includes this file uses a part of it"
)]

#[path = "sources.rs"]
pub mod sources;

use std::path::Path;

use proc_macro2::{Delimiter, TokenStream, TokenTree};
use quote::ToTokens;
use syn::punctuated::Punctuated;

/// The application's own sources, each as its path under `src` and its text.
pub fn sources() -> Vec<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    sources::rust_sources(&root)
        .into_iter()
        .map(|path| {
            let file: Vec<_> = path
                .strip_prefix(&root)
                .unwrap()
                .iter()
                .map(|part| part.to_string_lossy())
                .collect();
            (file.join("/"), std::fs::read_to_string(&path).unwrap())
        })
        .collect()
}

pub fn tokens_of(source: &str) -> TokenStream {
    source.parse().expect("the guard must lex every source")
}

/// A function carrying `#[tauri::command]`.
#[derive(Debug, PartialEq, Eq)]
pub struct Declared {
    pub name: String,
    pub is_async: bool,
    /// Each parameter, the ones Tauri fills in included.
    pub parameters: Vec<Parameter>,
    /// The type it answers with when it succeeds, as written without spaces.
    pub reply: String,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Parameter {
    pub name: String,
    /// Its type as written, without spaces.
    pub written: String,
}

/// Every `#[tauri::command]` in a source. One the sets cannot name carries what is
/// wrong with it: the attribute is not on a function, or it renames the command, and a
/// set names a command by its function.
pub fn declared_commands(source: &str) -> Vec<Result<Declared, String>> {
    let mut found = Vec::new();
    collect_commands(tokens_of(source), &mut found);
    found
}

fn collect_commands(stream: TokenStream, found: &mut Vec<Result<Declared, String>>) {
    let tokens: Vec<TokenTree> = stream.into_iter().collect();
    for (index, token) in tokens.iter().enumerate() {
        let TokenTree::Group(group) = token else {
            continue;
        };
        collect_commands(group.stream(), found);

        let is_attribute = group.delimiter() == Delimiter::Bracket
            && index
                .checked_sub(1)
                .is_some_and(|before| tokens[before].to_string() == "#");
        if !is_attribute {
            continue;
        }

        let path: String = group
            .stream()
            .into_iter()
            .take_while(|token| !matches!(token, TokenTree::Group(_)))
            .map(|token| token.to_string())
            .collect();
        let renamed = mentions(group.stream(), "rename") > 0;
        let after = &tokens[index + 1..];
        match (path.as_str(), function_after(after)) {
            ("tauri::command" | "command", Some(declared)) if renamed => {
                found.push(Err(format!(
                    "answers `{}` under another name",
                    declared.name
                )));
            }
            ("tauri::command" | "command", Some(declared)) => found.push(Ok(declared)),
            ("tauri::command", None) => {
                let written: Vec<String> = after.iter().take(6).map(ToString::to_string).collect();
                found.push(Err(format!("is on `{}`", written.join(" "))));
            }
            // clap's `#[command(..)]` sits on a type or a field, never on a function.
            _ => {}
        }
    }
}

/// The function an attribute sits on, past the other attributes and the visibility.
fn function_after(tokens: &[TokenTree]) -> Option<Declared> {
    let mut words = tokens
        .iter()
        .enumerate()
        .filter_map(|(index, token)| match token {
            TokenTree::Ident(word) => Some((index, word.to_string())),
            _ => None,
        })
        .skip_while(|(_, word)| word == "pub")
        .peekable();
    let is_async = words.next_if(|(_, word)| word == "async").is_some();
    if words.next()?.1 != "fn" {
        return None;
    }
    let (at, name) = words.next()?;

    Some(Declared {
        name,
        is_async,
        parameters: parameters_after(&tokens[at..]),
        reply: reply_after(&tokens[at..]),
    })
}

/// What the first parameter list in `tokens` declares.
fn parameters_after(tokens: &[TokenTree]) -> Vec<Parameter> {
    let listed = tokens.iter().find_map(|token| match token {
        TokenTree::Group(group) if group.delimiter() == Delimiter::Parenthesis => {
            Some(group.stream())
        }
        _ => None,
    });
    let parsed = listed.and_then(|listed| {
        syn::parse::Parser::parse2(
            Punctuated::<syn::FnArg, syn::Token![,]>::parse_terminated,
            listed,
        )
        .ok()
    });

    parsed
        .iter()
        .flatten()
        .filter_map(|parameter| match parameter {
            syn::FnArg::Typed(typed) => match typed.pat.as_ref() {
                syn::Pat::Ident(named) => Some(Parameter {
                    name: named.ident.to_string(),
                    written: typed.ty.to_token_stream().to_string().replace(' ', ""),
                }),
                _ => None,
            },
            syn::FnArg::Receiver(_) => None,
        })
        .collect()
}

/// The name the window gives the argument a command declares as `parameter`.
pub fn as_the_window_writes(parameter: &str) -> String {
    let mut words = parameter.split('_');
    let first = words.next().unwrap_or_default().to_string();

    words.fold(first, |written, word| {
        let (initial, rest) = word.split_at(word.len().min(1));
        written + &initial.to_uppercase() + rest
    })
}

/// One `#[tauri::command]` in the application's sources.
pub struct CommandSite {
    pub file: String,
    pub declared: Result<Declared, String>,
}

pub fn command_sites() -> Vec<CommandSite> {
    sources()
        .into_iter()
        .flat_map(|(file, source)| {
            declared_commands(&source)
                .into_iter()
                .map(move |declared| CommandSite {
                    file: file.clone(),
                    declared,
                })
        })
        .collect()
}

/// How many times a source names `word`, at any depth.
pub fn mentions(stream: TokenStream, word: &str) -> usize {
    stream
        .into_iter()
        .map(|token| match token {
            TokenTree::Ident(named) => usize::from(named == word),
            TokenTree::Group(group) => mentions(group.stream(), word),
            _ => 0,
        })
        .sum()
}

/// The type written after the arrow in the signature `tokens` start with, without the
/// `Result` around it, or `()` where there is no arrow.
fn reply_after(tokens: &[TokenTree]) -> String {
    let written: String = tokens
        .iter()
        .take_while(|token| {
            !matches!(token, TokenTree::Group(group) if group.delimiter() == Delimiter::Brace)
        })
        .skip_while(|token| token.to_string() != "-")
        .skip(2)
        .map(|token| token.to_string().replace(' ', ""))
        .collect();
    let answered = written
        .strip_prefix("Result<")
        .and_then(|rest| rest.strip_suffix('>'))
        .and_then(|rest| rest.rsplit_once(','))
        .map(|(reply, _)| reply);

    match answered.unwrap_or(&written) {
        "" => "()".to_owned(),
        reply => reply.to_owned(),
    }
}
