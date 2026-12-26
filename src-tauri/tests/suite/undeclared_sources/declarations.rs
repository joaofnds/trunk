use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};

use syn::{Expr, ExprLit, Item, ItemMod, Lit, Meta};

/// The files no `mod` names, among sources given as their path in the workspace and their
/// text.
pub(super) fn undeclared(sources: &[(PathBuf, String)]) -> Vec<&Path> {
    let declared: BTreeSet<PathBuf> = sources
        .iter()
        .flat_map(|(file, source)| declared_in(file, source))
        .collect();

    sources
        .iter()
        .map(|(file, _)| file.as_path())
        .filter(|file| !starts_a_program(file) && !declared.contains(*file))
        .collect()
}

fn declared_in(file: &Path, source: &str) -> Vec<PathBuf> {
    let beside = file.parent().unwrap();
    let beneath = if starts_a_program(file) || file.ends_with("mod.rs") {
        beside.to_path_buf()
    } else {
        file.with_extension("")
    };

    let mut declared = Vec::new();
    for item in syn::parse_file(source).unwrap().items {
        let Item::Mod(module) = item else {
            continue;
        };

        if let Some(written) = written_path(&module) {
            declared.push(resolved(beside, &written));
        } else {
            let folder = beneath.join(module.ident.to_string());
            declared.push(folder.with_extension("rs"));
            declared.push(folder.join("mod.rs"));
        }
    }

    declared
}

/// A file at the top of `tests`, `benches` or `examples` is a program, and a folder of unit
/// tests inside `src` that shares one of those names holds modules.
fn starts_a_program(file: &Path) -> bool {
    let inside_src = file.components().any(|part| part.as_os_str() == "src");
    let folder = file.parent().unwrap();

    file.ends_with("main.rs")
        || file.ends_with("lib.rs")
        || !inside_src
            && ["benches", "examples", "tests"]
                .iter()
                .any(|programs| folder.ends_with(programs))
}

fn written_path(module: &ItemMod) -> Option<String> {
    module.attrs.iter().find_map(|attribute| {
        let Meta::NameValue(pair) = &attribute.meta else {
            return None;
        };

        let Expr::Lit(ExprLit {
            lit: Lit::Str(path),
            ..
        }) = &pair.value
        else {
            return None;
        };

        pair.path.is_ident("path").then(|| path.value())
    })
}

fn resolved(folder: &Path, written: &str) -> PathBuf {
    let mut path = folder.to_path_buf();
    for part in Path::new(written).components() {
        if part == Component::ParentDir {
            path.pop();
        } else {
            path.push(part);
        }
    }

    path
}
