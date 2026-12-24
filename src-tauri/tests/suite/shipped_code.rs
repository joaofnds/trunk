//! Reads the workspace's own sources, telling what ships from what only a test build holds.

use std::path::{Path, PathBuf};

use quote::ToTokens;
use syn::{Item, ItemMod};

/// The root package's folder and that of every crate beside it, found by their manifests,
/// so a crate added next to the others is read without editing this file.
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

pub(crate) fn items_of(file: &Path) -> Vec<Item> {
    let source = std::fs::read_to_string(file).unwrap_or_else(|error| {
        panic!("{} cannot be read: {error}", file.display());
    });

    syn::parse_file(&source).unwrap().items
}

/// The file of `module`, declared by the module whose children live in `folder`.
pub(crate) fn file_of(module: &ItemMod, folder: &Path) -> PathBuf {
    folder.join(format!("{}.rs", module.ident))
}

const TEST_ONLY: [&str; 3] = [
    "cfg(test)",
    r#"cfg(feature="test-util")"#,
    r#"cfg(any(test,feature="test-util"))"#,
];

/// Whether only a test build compiles `item`.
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
