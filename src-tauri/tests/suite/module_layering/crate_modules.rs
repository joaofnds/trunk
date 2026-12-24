use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use proc_macro2::{TokenStream, TokenTree};
use quote::ToTokens;
use syn::{Item, ItemMod};

/// The modules at the root of a crate, each with the others its code names. Code only
/// tests build is left out.
pub(super) struct CrateModules(BTreeMap<String, BTreeSet<String>>);

impl CrateModules {
    /// Reads the crate whose root file is `root`, a path from this package's folder.
    pub(super) fn of(root: &str) -> Self {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join(root);
        let folder = root.parent().unwrap();
        let modules: BTreeMap<_, _> = shipped_modules(&items_of(&root))
            .map(|module| {
                let mut names = BTreeSet::new();
                collect_names(module, folder, 1, &mut names);
                (module.ident.to_string(), names)
            })
            .collect();

        Self::between(modules)
    }

    fn between(modules: BTreeMap<String, BTreeSet<String>>) -> Self {
        let known: BTreeSet<String> = modules.keys().cloned().collect();
        let imports = modules
            .into_iter()
            .map(|(module, names)| {
                let others = names
                    .into_iter()
                    .filter(|name| *name != module && known.contains(name))
                    .collect();
                (module, others)
            })
            .collect();

        Self(imports)
    }

    /// Each import whose module leads back to the one that imports it, as `one -> other`.
    pub(super) fn rings(&self) -> Vec<String> {
        self.0
            .iter()
            .flat_map(|(module, others)| others.iter().map(move |other| (module, other)))
            .filter(|(module, other)| self.leads(other, module))
            .map(|(module, other)| format!("{module} -> {other}"))
            .collect()
    }

    /// Whether following imports from `start` arrives at `end`.
    fn leads(&self, start: &str, end: &str) -> bool {
        let mut seen = BTreeSet::new();
        let mut ahead = vec![start];
        while let Some(module) = ahead.pop() {
            if module == end {
                return true;
            }
            if seen.insert(module) {
                ahead.extend(self.0[module].iter().map(String::as_str));
            }
        }

        false
    }
}

/// The names of root modules that `source` holds, for code `depth` modules below the root.
pub(super) fn names_in(source: &str, depth: usize) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for item in syn::parse_file(source).unwrap().items {
        collect_named(item.to_token_stream(), depth, &mut names);
    }
    names
}

fn collect_names(module: &ItemMod, folder: &Path, depth: usize, names: &mut BTreeSet<String>) {
    let name = module.ident.to_string();
    let items = module.content.as_ref().map_or_else(
        || items_of(&file_of(module, folder)),
        |(_, items)| items.clone(),
    );

    for item in items.iter().filter(|item| !is_test_only(item)) {
        match item {
            Item::Mod(child) => collect_names(child, &folder.join(&name), depth + 1, names),
            item => collect_named(item.to_token_stream(), depth, names),
        }
    }
}

/// Reads tokens, because a syntax visitor does not enter a macro's body.
fn collect_named(stream: TokenStream, depth: usize, names: &mut BTreeSet<String>) {
    let tokens: Vec<TokenTree> = stream.into_iter().collect();
    for (at, token) in tokens.iter().enumerate() {
        if let TokenTree::Group(group) = token {
            collect_named(group.stream(), depth, names);
        }
        if let Some(rest) = after_the_root(&tokens[at..], depth) {
            collect_first_segments(rest, names);
        }
    }
}

/// What follows a path's way up to the crate's root, when `tokens` begins with one.
fn after_the_root(tokens: &[TokenTree], depth: usize) -> Option<&[TokenTree]> {
    if is_ident(tokens.first()?, "crate") {
        return after_colons(&tokens[1..]);
    }

    let mut rest = tokens;
    for _ in 0..depth {
        if !is_ident(rest.first()?, "super") {
            return None;
        }
        rest = after_colons(&rest[1..])?;
    }
    Some(rest)
}

fn after_colons(tokens: &[TokenTree]) -> Option<&[TokenTree]> {
    match tokens {
        [TokenTree::Punct(first), TokenTree::Punct(second), rest @ ..]
            if first.as_char() == ':' && second.as_char() == ':' =>
        {
            Some(rest)
        }
        _ => None,
    }
}

/// The first segment of the path `tokens` begins with, or of each path in its braces.
fn collect_first_segments(tokens: &[TokenTree], names: &mut BTreeSet<String>) {
    match tokens.first() {
        Some(TokenTree::Ident(name)) => {
            names.insert(name.to_string());
        }
        Some(TokenTree::Group(braces)) => {
            let inside: Vec<TokenTree> = braces.stream().into_iter().collect();
            for path in inside.split(is_comma) {
                collect_first_segments(path, names);
            }
        }
        _ => {}
    }
}

fn is_ident(token: &TokenTree, name: &str) -> bool {
    matches!(token, TokenTree::Ident(ident) if ident == name)
}

fn is_comma(token: &TokenTree) -> bool {
    matches!(token, TokenTree::Punct(punct) if punct.as_char() == ',')
}

fn items_of(file: &Path) -> Vec<Item> {
    let source = std::fs::read_to_string(file).unwrap_or_else(|error| {
        panic!("{} cannot be read: {error}", file.display());
    });

    syn::parse_file(&source).unwrap().items
}

fn file_of(module: &ItemMod, folder: &Path) -> PathBuf {
    folder.join(format!("{}.rs", module.ident))
}

fn shipped_modules(items: &[Item]) -> impl Iterator<Item = &ItemMod> {
    items.iter().filter_map(|item| match item {
        Item::Mod(module) if !is_test_only(item) => Some(module),
        _ => None,
    })
}

/// Whether only a test build compiles `item`.
fn is_test_only(item: &Item) -> bool {
    attributes_of(item).iter().any(|attribute| {
        let written = attribute
            .meta
            .to_token_stream()
            .to_string()
            .replace(' ', "");

        written == "cfg(test)" || written.starts_with("cfg(all(test,")
    })
}

fn attributes_of(item: &Item) -> &[syn::Attribute] {
    match item {
        Item::Const(item) => &item.attrs,
        Item::Fn(item) => &item.attrs,
        Item::Impl(item) => &item.attrs,
        Item::Macro(item) => &item.attrs,
        Item::Mod(item) => &item.attrs,
        Item::Struct(item) => &item.attrs,
        Item::Use(item) => &item.attrs,
        _ => &[],
    }
}
