use crate::commands::tokens_of;
use proc_macro2::{Delimiter, TokenStream, TokenTree};

/// Every function in a source that takes the whole `Invoke`, which is how a command
/// is written without `#[tauri::command]`.
pub(crate) fn functions_given_the_invoke(source: &str) -> Vec<String> {
    let mut found = Vec::new();
    collect_given_the_invoke(tokens_of(source), &mut found);
    found
}

pub(crate) fn collect_given_the_invoke(stream: TokenStream, found: &mut Vec<String>) {
    let tokens: Vec<TokenTree> = stream.into_iter().collect();
    for (index, token) in tokens.iter().enumerate() {
        if let TokenTree::Group(group) = token {
            collect_given_the_invoke(group.stream(), found);
        }

        let (true, Some(TokenTree::Ident(name))) =
            (token.to_string() == "fn", tokens.get(index + 1))
        else {
            continue;
        };
        let parameters = tokens[index + 2..].iter().find_map(|token| match token {
            TokenTree::Group(group) if group.delimiter() == Delimiter::Parenthesis => {
                Some(group.stream())
            }
            _ => None,
        });
        let takes_the_invoke = parameters.is_some_and(|parameters| {
            parameters
                .into_iter()
                .any(|token| matches!(token, TokenTree::Ident(named) if named == "Invoke"))
        });
        if takes_the_invoke {
            found.push(name.to_string());
        }
    }
}
