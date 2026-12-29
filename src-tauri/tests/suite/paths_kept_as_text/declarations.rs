use std::path::Path;

use proc_macro2::{TokenStream, TokenTree};
use quote::ToTokens;
use syn::visit::{self, Visit};
use syn::{FieldsNamed, Item, Pat, PatType, Type};

use crate::shipped_code::{is_test_only, items_of, shipped_in_the_workspace, shown};

const FILE_PATHS: [&str; 6] = [
    "earlier_path",
    "file_path",
    "file_paths",
    "new_path",
    "old_path",
    "source_path",
];

pub(super) fn text_paths_in(source: &str) -> Vec<String> {
    let mut reader = Reader::default();
    reader.visit_file(&syn::parse_file(source).unwrap());

    reader.found
}

pub(super) fn text_paths_in_the_workspace() -> Vec<String> {
    shipped_in_the_workspace()
        .into_iter()
        .filter(|file| !is_about_reviews(file))
        .flat_map(|file| {
            let shown = shown(&file);

            text_paths_of(&file)
                .into_iter()
                .map(move |found| format!("{shown}: {found}"))
        })
        .collect()
}

/// A comment is refused on a file whose name is not UTF-8, so a review's paths are text.
fn is_about_reviews(file: &Path) -> bool {
    Path::new(&shown(file))
        .components()
        .any(|part| part.as_os_str() == "review")
}

fn text_paths_of(file: &Path) -> Vec<String> {
    let mut reader = Reader::default();
    for item in &items_of(file) {
        reader.visit_item(item);
    }

    reader.found
}

#[derive(Default)]
struct Reader {
    found: Vec<String>,
}

impl Reader {
    fn check(&mut self, name: &str, declared: &Type) {
        if FILE_PATHS.contains(&name) && is_text(declared.to_token_stream()) {
            let declared = declared.to_token_stream();
            self.found.push(format!("{name}: {declared}"));
        }
    }
}

impl<'ast> Visit<'ast> for Reader {
    fn visit_item(&mut self, item: &'ast Item) {
        if !is_test_only(item) {
            visit::visit_item(self, item);
        }
    }

    fn visit_pat_type(&mut self, argument: &'ast PatType) {
        if let Pat::Ident(name) = argument.pat.as_ref() {
            self.check(&name.ident.to_string(), &argument.ty);
        }
        visit::visit_pat_type(self, argument);
    }

    fn visit_fields_named(&mut self, fields: &'ast FieldsNamed) {
        let names: Vec<_> = fields
            .named
            .iter()
            .filter_map(|field| field.ident.as_ref().map(ToString::to_string))
            .collect();
        for (name, field) in names.iter().zip(&fields.named) {
            if !names.contains(&format!("{name}_bytes")) {
                self.check(name, &field.ty);
            }
        }
        visit::visit_fields_named(self, fields);
    }
}

fn is_text(declared: TokenStream) -> bool {
    declared.into_iter().any(|token| match token {
        TokenTree::Ident(name) => name == "str" || name == "String",
        TokenTree::Group(group) => is_text(group.stream()),
        _ => false,
    })
}
