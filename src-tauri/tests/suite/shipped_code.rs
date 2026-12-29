use std::path::{Path, PathBuf};

use quote::ToTokens;
use syn::{Item, ItemMod};

use crate::commands::sources::rust_sources;

pub(crate) fn workspace_crate_roots() -> Vec<PathBuf> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut roots = vec![manifest.to_path_buf()];
    for entry in std::fs::read_dir(manifest).expect("read the workspace directory") {
        let path = entry.expect("a directory entry").path();
        if path.join("Cargo.toml").is_file() {
            roots.push(path);
        }
    }

    roots
}

pub(crate) fn workspace_sources() -> Vec<PathBuf> {
    workspace_crate_roots()
        .iter()
        .flat_map(|root| ["src", "tests", "benches", "examples"].map(|folder| root.join(folder)))
        .filter(|folder| folder.is_dir())
        .flat_map(|folder| rust_sources(&folder))
        .collect()
}

/// What each crate's library and program compile outside a test build.
pub(crate) fn shipped_in_the_workspace() -> Vec<PathBuf> {
    workspace_crate_roots()
        .iter()
        .flat_map(|root| ["src/lib.rs", "src/main.rs"].map(|file| root.join(file)))
        .filter(|file| file.is_file())
        .flat_map(|root| shipped_files(&root))
        .collect()
}

pub(crate) fn shown(file: &Path) -> String {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));

    file.strip_prefix(manifest)
        .expect("a file of the workspace")
        .display()
        .to_string()
}

pub(crate) fn shipped_files(root: &Path) -> Vec<PathBuf> {
    let mut files = vec![root.to_path_buf()];
    collect_declared(&items_of(root), root.parent().unwrap(), &mut files);

    files
}

fn collect_declared(items: &[Item], folder: &Path, files: &mut Vec<PathBuf>) {
    for item in items.iter().filter(|item| !is_test_only(item)) {
        let Item::Mod(module) = item else {
            continue;
        };

        let inside = folder.join(module.ident.to_string());
        if let Some((_, items)) = &module.content {
            collect_declared(items, &inside, files);
        } else {
            let file = file_of(module, folder);
            collect_declared(&items_of(&file), &inside, files);
            files.push(file);
        }
    }
}

pub(crate) fn items_of(file: &Path) -> Vec<Item> {
    let source = std::fs::read_to_string(file).unwrap_or_else(|error| {
        panic!("{} cannot be read: {error}", file.display());
    });

    syn::parse_file(&source).unwrap().items
}

pub(crate) fn file_of(module: &ItemMod, folder: &Path) -> PathBuf {
    folder.join(format!("{}.rs", module.ident))
}

const TEST_ONLY: [&str; 3] = [
    "cfg(test)",
    r#"cfg(feature="test-util")"#,
    r#"cfg(any(test,feature="test-util"))"#,
];

pub(crate) fn is_test_only(item: &Item) -> bool {
    marks_test_only(attributes_of(item))
}

pub(crate) fn marks_test_only(attributes: &[syn::Attribute]) -> bool {
    attributes.iter().any(|attribute| {
        let written = attribute
            .meta
            .to_token_stream()
            .to_string()
            .replace(' ', "");

        TEST_ONLY.contains(&written.as_str()) || written.starts_with("cfg(all(test,")
    })
}

fn attributes_of(item: &Item) -> &[syn::Attribute] {
    match item {
        Item::Const(item) => &item.attrs,
        Item::Enum(item) => &item.attrs,
        Item::ExternCrate(item) => &item.attrs,
        Item::Fn(item) => &item.attrs,
        Item::ForeignMod(item) => &item.attrs,
        Item::Impl(item) => &item.attrs,
        Item::Macro(item) => &item.attrs,
        Item::Mod(item) => &item.attrs,
        Item::Static(item) => &item.attrs,
        Item::Struct(item) => &item.attrs,
        Item::Trait(item) => &item.attrs,
        Item::TraitAlias(item) => &item.attrs,
        Item::Type(item) => &item.attrs,
        Item::Union(item) => &item.attrs,
        Item::Use(item) => &item.attrs,
        _ => panic!("the guards must read the attributes of every kind of item"),
    }
}
