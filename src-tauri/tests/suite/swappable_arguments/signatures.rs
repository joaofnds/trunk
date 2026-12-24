use std::path::{Path, PathBuf};

use proc_macro2::{TokenStream, TokenTree};
use quote::ToTokens;
use syn::visit::{self, Visit};
use syn::{
    Attribute, FnArg, ImplItem, Item, ItemFn, ItemImpl, ItemMod, Pat, Signature, TraitItemFn,
};

use crate::shipped_code::{file_of, is_test_only, items_of, workspace_crate_roots};

/// The pairs whose order readers already know, so a call that swaps them reads as wrong.
const CONVENTIONS: [(&str, &str); 17] = [
    ("a", "b"),
    ("before", "after"),
    ("before", "now"),
    ("deleted", "added"),
    ("first", "last"),
    ("first", "second"),
    ("key", "value"),
    ("low", "high"),
    ("offset", "limit"),
    ("old", "new"),
    ("one", "other"),
    ("ours", "theirs"),
    ("staged", "unstaged"),
    ("start", "end"),
    ("start", "lines"),
    ("width", "height"),
    ("x", "y"),
];

/// Each pair of arguments a call to a function in `source` could swap.
pub(super) fn swappable_in(source: &str) -> Vec<String> {
    let mut reader = Reader::default();
    reader.visit_file(&syn::parse_file(source).unwrap());

    reader.found.into_iter().map(|found| found.pair).collect()
}

/// Each such pair in the code this workspace ships, after the file that holds it. The
/// crate that builds the fixture corpus is no part of it.
pub(super) fn swappable_in_the_workspace() -> Vec<String> {
    let mut reader = Reader::default();
    let mut crate_roots = workspace_crate_roots();
    crate_roots.retain(|root| !root.ends_with("fixtures"));
    for crate_root in crate_roots {
        reader.folder = crate_root.join("src");
        for file in ["lib.rs", "main.rs"].map(|name| reader.folder.join(name)) {
            if file.is_file() {
                reader.read(file);
            }
        }
    }

    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    reader
        .found
        .into_iter()
        .map(|Found { file, pair }| {
            let file = file.strip_prefix(manifest).unwrap();
            format!("{}: {pair}", file.display())
        })
        .collect()
}

struct Found {
    file: PathBuf,
    pair: String,
}

#[derive(Default)]
struct Reader {
    /// Where the files of the modules declared here are.
    folder: PathBuf,
    file: PathBuf,
    found: Vec<Found>,
}

impl Reader {
    fn read(&mut self, file: PathBuf) {
        let declaring = std::mem::replace(&mut self.file, file);
        for item in items_of(&self.file) {
            self.visit_item(&item);
        }
        self.file = declaring;
    }

    fn check(&mut self, signature: &Signature) {
        let arguments: Vec<_> = signature.inputs.iter().filter_map(named).collect();
        for pair in arguments.windows(2) {
            let [(first, first_type), (second, second_type)] = pair else {
                continue;
            };
            if first_type == second_type && !is_conventional(first, second) {
                self.found.push(Found {
                    file: self.file.clone(),
                    pair: format!("{}({first}, {second})", signature.ident),
                });
            }
        }
    }
}

impl<'ast> Visit<'ast> for Reader {
    fn visit_item(&mut self, item: &'ast Item) {
        if !is_test_only(item) {
            visit::visit_item(self, item);
        }
    }

    fn visit_item_mod(&mut self, module: &'ast ItemMod) {
        let file = file_of(module, &self.folder);
        self.folder.push(module.ident.to_string());
        if module.content.is_some() {
            visit::visit_item_mod(self, module);
        } else {
            self.read(file);
        }
        self.folder.pop();
    }

    fn visit_item_fn(&mut self, function: &'ast ItemFn) {
        if !is_command(&function.attrs) {
            self.check(&function.sig);
        }
        visit::visit_item_fn(self, function);
    }

    fn visit_item_impl(&mut self, block: &'ast ItemImpl) {
        if block.trait_.is_none() {
            for item in &block.items {
                if let ImplItem::Fn(method) = item {
                    self.check(&method.sig);
                }
            }
        }
        visit::visit_item_impl(self, block);
    }

    fn visit_trait_item_fn(&mut self, method: &'ast TraitItemFn) {
        self.check(&method.sig);
        visit::visit_trait_item_fn(self, method);
    }
}

/// An argument's name and its type without lifetimes, or `None` for a receiver.
fn named(argument: &FnArg) -> Option<(String, String)> {
    let FnArg::Typed(typed) = argument else {
        return None;
    };
    let name = match typed.pat.as_ref() {
        Pat::Ident(name) => name.ident.to_string(),
        pattern => pattern.to_token_stream().to_string(),
    };

    Some((name, without_lifetimes(typed.ty.to_token_stream())))
}

fn without_lifetimes(tokens: TokenStream) -> String {
    let mut words = Vec::new();
    let mut tokens = tokens.into_iter();
    while let Some(token) = tokens.next() {
        match token {
            TokenTree::Punct(mark) if mark.as_char() == '\'' => {
                tokens.next();
            }
            TokenTree::Group(group) => {
                let inside = without_lifetimes(group.stream());
                words.push(format!("{:?}({inside})", group.delimiter()));
            }
            token => words.push(token.to_string()),
        }
    }

    words.join(" ")
}

/// Whether the two names, less an ending they share, are a pair in the usual order.
fn is_conventional(first: &str, second: &str) -> bool {
    let stems = match (first.rsplit_once('_'), second.rsplit_once('_')) {
        (Some((first, ending)), Some((second, other))) if ending == other => (first, second),
        _ => (first, second),
    };

    CONVENTIONS.contains(&stems)
}

/// Whether the window calls the function, which it does with each argument under its name.
fn is_command(attributes: &[Attribute]) -> bool {
    attributes.iter().any(|attribute| {
        let segments = &attribute.path().segments;

        segments.last().is_some_and(|last| last.ident == "command")
    })
}
