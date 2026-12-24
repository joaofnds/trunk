use crate::commands::tokens_of;
use proc_macro2::{Delimiter, TokenStream, TokenTree};
use syn::punctuated::Punctuated;

/// Where each method of Tauri's `Emitter` takes the event name, and how many arguments
/// the method takes. A method of the same name with another count is not the emitter's.
pub(crate) const EMITTERS: [(&str, usize, usize); 6] = [
    ("emit", 0, 2),
    ("emit_str", 0, 2),
    ("emit_filter", 0, 3),
    ("emit_str_filter", 0, 3),
    ("emit_to", 1, 3),
    ("emit_str_to", 1, 3),
];

/// The event name one emit call passes, as far as the source states it. A computed
/// name carries the call's arguments as written.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Emitted {
    Literal(String),
    Constant(String),
    Computed(String),
}

pub(crate) fn emitted_events(source: &str) -> Vec<Emitted> {
    let mut found = Vec::new();
    collect_emits(tokens_of(source), &mut found);
    found
}

pub(crate) fn collect_emits(stream: TokenStream, found: &mut Vec<Emitted>) {
    let tokens: Vec<TokenTree> = stream.into_iter().collect();
    for (index, token) in tokens.iter().enumerate() {
        let TokenTree::Group(group) = token else {
            continue;
        };
        collect_emits(group.stream(), found);

        let Some((name_index, name)) = called_before(&tokens, index) else {
            continue;
        };
        let emitter = EMITTERS.iter().find(|(method, ..)| *method == name);
        let (Some(&(_, position, arity)), Delimiter::Parenthesis) = (emitter, group.delimiter())
        else {
            continue;
        };
        let before_name = name_index
            .checked_sub(1)
            .map(|before| tokens[before].to_string());
        let receiver_arguments = match before_name.as_deref() {
            Some("fn") => continue,
            Some(".") => 0,
            _ => 1,
        };

        let written = group.stream().to_string();
        let Ok(arguments) = syn::parse::Parser::parse2(
            Punctuated::<syn::Expr, syn::Token![,]>::parse_terminated,
            group.stream(),
        ) else {
            found.push(Emitted::Computed(written));
            continue;
        };
        if arguments.len() == arity + receiver_arguments {
            let name = &arguments[position + receiver_arguments];
            found.push(stated_name(name).unwrap_or(Emitted::Computed(written)));
        }
    }
}

/// The name written before the argument list at `arguments`, past a turbofish, with
/// where it is.
pub(crate) fn called_before(tokens: &[TokenTree], arguments: usize) -> Option<(usize, String)> {
    let before = arguments.checked_sub(1)?;
    let name = if is_punctuation(&tokens[before], '>') {
        before_turbofish(tokens, before)?
    } else {
        before
    };

    match &tokens[name] {
        TokenTree::Ident(called) => Some((name, called.to_string())),
        _ => None,
    }
}

/// Where the name is that the turbofish closing at `close` follows.
pub(crate) fn before_turbofish(tokens: &[TokenTree], close: usize) -> Option<usize> {
    let mut unclosed = 0_usize;
    let mut open = None;
    for index in (0..=close).rev() {
        if is_punctuation(&tokens[index], '>') {
            unclosed += 1;
        } else if is_punctuation(&tokens[index], '<') {
            unclosed -= 1;
        }
        if unclosed == 0 {
            open = Some(index);
            break;
        }
    }

    let name = open?.checked_sub(3)?;
    let is_turbofish =
        is_punctuation(&tokens[name + 1], ':') && is_punctuation(&tokens[name + 2], ':');
    is_turbofish.then_some(name)
}

pub(crate) fn is_punctuation(token: &TokenTree, mark: char) -> bool {
    matches!(token, TokenTree::Punct(punctuation) if punctuation.as_char() == mark)
}

pub(crate) fn stated_name(expression: &syn::Expr) -> Option<Emitted> {
    match expression {
        syn::Expr::Lit(syn::ExprLit {
            lit: syn::Lit::Str(name),
            ..
        }) => Some(Emitted::Literal(name.value())),
        syn::Expr::Path(constant) => {
            let name = constant.path.segments.last()?;
            Some(Emitted::Constant(name.ident.to_string()))
        }
        syn::Expr::Reference(borrowed) => stated_name(&borrowed.expr),
        syn::Expr::Paren(wrapped) => stated_name(&wrapped.expr),
        _ => None,
    }
}
