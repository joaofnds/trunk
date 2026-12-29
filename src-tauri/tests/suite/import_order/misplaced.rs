use std::collections::HashSet;

use syn::spanned::Spanned;
use syn::{Item, UseTree, Visibility};

use crate::shipped_code::{is_test_only, shown, workspace_sources};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Group {
    Modules,
    StandardLibrary,
    OtherCrates,
    Own,
}

pub(super) fn misplaced_in_the_workspace() -> Vec<String> {
    workspace_sources()
        .into_iter()
        .flat_map(|file| {
            let source = std::fs::read_to_string(&file).unwrap();

            misplaced_in(&source)
                .into_iter()
                .map(move |line| format!("{}:{line}", shown(&file)))
        })
        .collect()
}

pub(super) fn misplaced_in(source: &str) -> Vec<usize> {
    let lines: Vec<&str> = source.lines().collect();
    let items = syn::parse_file(source).unwrap().items;
    let modules: HashSet<String> = items.iter().filter_map(module_of).collect();

    let mut misplaced = Vec::new();
    let mut last = Group::Modules;
    let mut above: Option<(Group, usize)> = None;
    for item in &items {
        let Some(group) = group_of(item, &modules) else {
            above = None;
            continue;
        };

        let line = item.span().start().line;
        let well_parted = above.is_none_or(|(over, end)| {
            let parted = lines[end..line - 1].iter().any(|line| line.is_empty());
            group == Group::Modules || parted == (over != group)
        });
        if group < last || !well_parted {
            misplaced.push(line);
        }

        last = last.max(group);
        above = Some((group, item.span().end().line));
    }

    misplaced
}

fn module_of(item: &Item) -> Option<String> {
    match item {
        Item::Mod(module) => Some(module.ident.to_string()),
        _ => None,
    }
}

/// What a file passes on with `pub use` stands wherever it reads best.
fn group_of(item: &Item, modules: &HashSet<String>) -> Option<Group> {
    match item {
        Item::Mod(module) if module.content.is_none() && !is_test_only(item) => {
            Some(Group::Modules)
        }
        Item::Use(import) if matches!(import.vis, Visibility::Inherited) => {
            Some(origin_of(&import.tree, modules))
        }
        _ => None,
    }
}

fn origin_of(tree: &UseTree, modules: &HashSet<String>) -> Group {
    let root = match tree {
        UseTree::Path(path) => path.ident.to_string(),
        UseTree::Name(name) => name.ident.to_string(),
        UseTree::Rename(renamed) => renamed.ident.to_string(),
        UseTree::Glob(_) | UseTree::Group(_) => return Group::Own,
    };

    match root.as_str() {
        "std" | "core" | "alloc" => Group::StandardLibrary,
        "crate" | "self" | "super" => Group::Own,
        name if modules.contains(name) || name.starts_with(char::is_uppercase) => Group::Own,
        _ => Group::OtherCrates,
    }
}
