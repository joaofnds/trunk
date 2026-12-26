use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use proc_macro2::{TokenStream, TokenTree};
use quote::ToTokens;
use syn::{Item, ItemMod};

use crate::shipped_code::{file_of, is_test_only, items_of};

/// The names from the crate's root down to a module, and past it to what a path names.
type ModulePath = Vec<String>;

/// Each group of sibling modules a crate ships, the crate's root among them, with the
/// siblings each one imports.
#[derive(Default)]
pub(super) struct CrateModules(BTreeMap<ModulePath, Siblings>);

type Siblings = BTreeMap<String, BTreeSet<String>>;

impl CrateModules {
    pub(super) fn of(root: &str) -> Self {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join(root);
        let mut read = Source::default();
        read.collect(&items_of(&root), root.parent().unwrap(), &[]);

        Self::importing(&read)
    }

    pub(super) fn importing(source: &Source) -> Self {
        let mut groups = Self::default();
        for module in &source.modules {
            let (name, group) = module.split_last().unwrap();
            groups
                .0
                .entry(group.to_vec())
                .or_default()
                .insert(name.clone(), BTreeSet::new());
        }

        for (from, to) in &source.imports {
            groups.connect(from, to);
        }

        groups
    }

    /// Both paths leave the deepest group that holds them through one of its modules.
    fn connect(&mut self, from: &[String], to: &[String]) {
        let shared = from.iter().zip(to).take_while(|(a, b)| a == b).count();
        let (Some(module), Some(other)) = (from.get(shared), to.get(shared)) else {
            return;
        };

        let Some(siblings) = self.0.get_mut(&from[..shared]) else {
            return;
        };

        if siblings.contains_key(other) {
            siblings
                .get_mut(module)
                .expect("the code belongs to a module of the group")
                .insert(other.clone());
        }
    }

    pub(super) fn rings(&self) -> Vec<String> {
        self.0
            .iter()
            .flat_map(|(group, siblings)| {
                rings_among(siblings).map(move |(module, other)| {
                    let within = group.iter().map(|name| format!("{name}::"));
                    let group: String = within.collect();

                    format!("{group}{module} -> {group}{other}")
                })
            })
            .collect()
    }
}

fn rings_among(siblings: &Siblings) -> impl Iterator<Item = (&String, &String)> {
    siblings
        .iter()
        .flat_map(|(module, others)| others.iter().map(move |other| (module, other)))
        .filter(|(module, other)| leads(siblings, other, module))
}

fn leads(siblings: &Siblings, start: &str, end: &str) -> bool {
    let mut seen = BTreeSet::new();
    let mut ahead = vec![start];
    while let Some(module) = ahead.pop() {
        if module == end {
            return true;
        }

        if seen.insert(module) {
            ahead.extend(siblings[module].iter().map(String::as_str));
        }
    }

    false
}

/// The modules a crate ships and what the code of each names.
#[derive(Default)]
pub(super) struct Source {
    pub(super) modules: Vec<ModulePath>,
    pub(super) imports: Vec<(ModulePath, ModulePath)>,
}

impl Source {
    fn collect(&mut self, items: &[Item], folder: &Path, at: &[String]) {
        for item in items.iter().filter(|item| !is_test_only(item)) {
            if let Item::Mod(child) = item {
                self.enter(child, folder, at);
                continue;
            }

            let named = names_in(item.to_token_stream(), at);
            self.imports
                .extend(named.into_iter().map(|name| (at.to_vec(), name)));
        }
    }

    fn enter(&mut self, module: &ItemMod, folder: &Path, at: &[String]) {
        let name = module.ident.to_string();
        let inside = [at, std::slice::from_ref(&name)].concat();
        let items = module.content.as_ref().map_or_else(
            || items_of(&file_of(module, folder)),
            |(_, items)| items.clone(),
        );

        self.modules.push(inside.clone());
        self.collect(&items, &folder.join(&name), &inside);
    }
}

/// Every path in `code`, a module at `at`, that starts from the crate's root or climbs from
/// where it stands. Reads tokens, because a syntax visitor does not enter a macro's body.
pub(super) fn names_in(code: TokenStream, at: &[String]) -> Vec<ModulePath> {
    let tokens: Vec<TokenTree> = code.into_iter().collect();
    let mut names = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        if let TokenTree::Group(group) = token {
            names.extend(names_in(group.stream(), at));
        }

        if !ends_in_colons(&tokens[..index])
            && let Some((start, rest)) = from_a_known_module(&tokens[index..], at)
        {
            collect_paths(rest, start, &mut names);
        }
    }

    names
}

fn from_a_known_module<'a>(
    tokens: &'a [TokenTree],
    at: &[String],
) -> Option<(ModulePath, &'a [TokenTree])> {
    if is_ident(tokens.first()?, "crate") {
        return Some((Vec::new(), after_colons(&tokens[1..])?));
    }

    let mut start = at.to_vec();
    let mut rest = tokens;
    while is_ident(rest.first()?, "super") {
        start.pop()?;
        rest = after_colons(&rest[1..])?;
    }

    (rest.len() < tokens.len()).then_some((start, rest))
}

fn collect_paths(tokens: &[TokenTree], mut path: ModulePath, paths: &mut Vec<ModulePath>) {
    match tokens.first() {
        Some(TokenTree::Ident(name)) => {
            path.push(name.to_string());
            match after_colons(&tokens[1..]) {
                Some(rest) => collect_paths(rest, path, paths),
                None => paths.push(path),
            }
        }
        Some(TokenTree::Group(braces)) => {
            let inside: Vec<TokenTree> = braces.stream().into_iter().collect();
            for each in inside.split(is_comma) {
                collect_paths(each, path.clone(), paths);
            }
        }
        _ => paths.push(path),
    }
}

fn after_colons(tokens: &[TokenTree]) -> Option<&[TokenTree]> {
    match tokens {
        [first, second, rest @ ..] if is_colon(first) && is_colon(second) => Some(rest),
        _ => None,
    }
}

fn ends_in_colons(tokens: &[TokenTree]) -> bool {
    matches!(tokens, [.., first, second] if is_colon(first) && is_colon(second))
}

fn is_ident(token: &TokenTree, name: &str) -> bool {
    matches!(token, TokenTree::Ident(ident) if ident == name)
}

fn is_colon(token: &TokenTree) -> bool {
    matches!(token, TokenTree::Punct(punct) if punct.as_char() == ':')
}

fn is_comma(token: &TokenTree) -> bool {
    matches!(token, TokenTree::Punct(punct) if punct.as_char() == ',')
}
