use std::path::{Path, PathBuf};

use quote::ToTokens;
use syn::{Item, ItemMod};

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

pub(crate) fn rust_files_under(folder: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(folder)
        .expect("read a source directory")
        .map(|entry| entry.expect("a directory entry").path())
        .flat_map(|path| {
            if path.is_dir() {
                rust_files_under(&path)
            } else {
                vec![path]
            }
        })
        .filter(|path| path.extension().is_some_and(|extension| extension == "rs"))
        .collect()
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
    attributes_of(item).iter().any(|attribute| {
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
        Item::Fn(item) => &item.attrs,
        Item::Impl(item) => &item.attrs,
        Item::Macro(item) => &item.attrs,
        Item::Mod(item) => &item.attrs,
        Item::Struct(item) => &item.attrs,
        Item::Use(item) => &item.attrs,
        _ => &[],
    }
}
