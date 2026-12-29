use std::path::Path;

use quote::ToTokens;
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{File, ImplItem, Item, ItemImpl, ItemMod, Type, Visibility};

use super::words::words_of;
use crate::shipped_code::workspace_sources;

pub(super) fn misplaced_in_the_workspace() -> Vec<String> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));

    workspace_sources()
        .into_iter()
        .flat_map(|file| {
            let source = std::fs::read_to_string(&file).unwrap();
            let shown = file.strip_prefix(manifest).unwrap().display().to_string();

            misplaced_in(&source).into_iter().map(move |found| {
                format!(
                    "{shown}:{}: {}, first called at line {}",
                    found.line, found.helper, found.caller_line
                )
            })
        })
        .collect()
}

pub(super) fn misplaced_in(source: &str) -> Vec<Misplaced> {
    let mut reader = Reader::default();
    reader.visit_file(&syn::parse_file(source).unwrap());

    reader.misplaced
}

pub(super) struct Misplaced {
    pub(super) helper: String,
    pub(super) line: usize,
    pub(super) caller_line: usize,
}

#[derive(Default)]
struct Reader {
    misplaced: Vec<Misplaced>,
}

impl<'ast> Visit<'ast> for Reader {
    fn visit_file(&mut self, file: &'ast File) {
        self.read(&parts_of(&file.items), &OF_FUNCTIONS);
        visit::visit_file(self, file);
    }

    fn visit_item_mod(&mut self, module: &'ast ItemMod) {
        if let Some((_, items)) = &module.content {
            self.read(&parts_of(items), &OF_FUNCTIONS);
        }

        visit::visit_item_mod(self, module);
    }

    fn visit_item_impl(&mut self, block: &'ast ItemImpl) {
        if block.trait_.is_none() {
            self.read(&methods_of(block), &OF_METHODS);
        }

        visit::visit_item_impl(self, block);
    }
}

impl Reader {
    fn read(&mut self, parts: &[Part], calls: &Calls) {
        for (at, part) in parts.iter().enumerate() {
            let Some(helper) = &part.helper else {
                continue;
            };

            let (above, below) = (&parts[..at], &parts[at + 1..]);
            if above.iter().any(|other| other.uses(helper, calls.possible)) {
                continue;
            }

            let caller = below
                .iter()
                .find(|other| other.uses(helper, calls.certain) && !part.calls(other, calls));
            if let Some(caller) = caller {
                self.misplaced.push(Misplaced {
                    helper: helper.clone(),
                    line: part.line,
                    caller_line: caller.line,
                });
            }
        }
    }
}

/// How a call reads in an `impl` and outside of one. A method's name after a dot may be the
/// method of another type, so only a call on `self` is certain.
struct Calls {
    certain: IsCall,
    possible: IsCall,
}

type IsCall = fn(before: &[String], after: Option<&String>) -> bool;

const OF_FUNCTIONS: Calls = Calls {
    certain: is_call,
    possible: is_call,
};

const OF_METHODS: Calls = Calls {
    certain: is_call_on_self,
    possible: is_method_call,
};

/// A function, or whatever else a file or an `impl` holds beside it.
struct Part {
    /// The name of a function that nothing outside the file can call.
    helper: Option<String>,
    line: usize,
    words: Vec<String>,
}

impl Part {
    fn calls(&self, other: &Self, calls: &Calls) -> bool {
        other
            .helper
            .as_ref()
            .is_some_and(|name| self.uses(name, calls.certain))
    }

    fn uses(&self, name: &str, is_call: IsCall) -> bool {
        self.words
            .iter()
            .enumerate()
            .any(|(at, word)| word == name && is_call(&self.words[..at], self.words.get(at + 1)))
    }
}

fn parts_of(items: &[Item]) -> Vec<Part> {
    items
        .iter()
        .map(|item| Part {
            helper: match item {
                Item::Fn(function) => private_name(&function.vis, &function.sig.ident),
                _ => None,
            },
            line: item.span().start().line,
            words: words_of(item.to_token_stream()),
        })
        .collect()
}

fn methods_of(block: &ItemImpl) -> Vec<Part> {
    let owner = match block.self_ty.as_ref() {
        Type::Path(owner) => owner
            .path
            .segments
            .last()
            .map(|last| last.ident.to_string()),
        _ => None,
    };

    block
        .items
        .iter()
        .map(|item| Part {
            helper: match item {
                ImplItem::Fn(method) => private_name(&method.vis, &method.sig.ident),
                _ => None,
            },
            line: item.span().start().line,
            words: words_of(item.to_token_stream())
                .into_iter()
                .map(|word| {
                    if Some(&word) == owner.as_ref() {
                        "Self".into()
                    } else {
                        word
                    }
                })
                .collect(),
        })
        .collect()
}

fn private_name(visibility: &Visibility, name: &syn::Ident) -> Option<String> {
    matches!(visibility, Visibility::Inherited).then(|| name.to_string())
}

fn is_call(before: &[String], after: Option<&String>) -> bool {
    let follows_a_name_of_its_own = before
        .last()
        .is_some_and(|word| [".", "::", "fn", "let", "mut"].contains(&word.as_str()));

    !follows_a_name_of_its_own && after.is_none_or(|word| word != ":")
}

fn is_call_on_self(before: &[String], after: Option<&String>) -> bool {
    let owner = before.len().checked_sub(2).map(|at| before[at].as_str());

    matches!(owner, Some("self" | "Self")) && is_method_call(before, after)
}

fn is_method_call(before: &[String], after: Option<&String>) -> bool {
    match before {
        [.., owner, mark] if mark == "::" => owner == "Self",
        [.., mark] if mark == "." => after.is_some_and(|word| word == "("),
        _ => false,
    }
}
