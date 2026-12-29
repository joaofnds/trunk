use syn::visit;
use syn::visit::Visit;

use crate::shipped_code::{is_test_only, marks_test_only};

pub(super) fn unowned_executors(source: &str) -> Vec<String> {
    let file = syn::parse_file(source).expect("the executor guard must parse every source file");
    let mut guard = ExecutorGuard::default();
    guard.visit_file(&file);

    guard.violations
}

#[derive(Default)]
struct ExecutorGuard {
    violations: Vec<String>,
}

impl<'ast> Visit<'ast> for ExecutorGuard {
    fn visit_item(&mut self, item: &'ast syn::Item) {
        if !is_test_only(item) {
            visit::visit_item(self, item);
        }
    }

    fn visit_impl_item(&mut self, item: &'ast syn::ImplItem) {
        let attributes = match item {
            syn::ImplItem::Const(item) => &item.attrs,
            syn::ImplItem::Fn(item) => &item.attrs,
            syn::ImplItem::Type(item) => &item.attrs,
            syn::ImplItem::Macro(item) => &item.attrs,
            _ => panic!("the executor guard must handle every impl item kind"),
        };
        if !marks_test_only(attributes) {
            visit::visit_impl_item(self, item);
        }
    }

    fn visit_trait_item(&mut self, item: &'ast syn::TraitItem) {
        let attributes = match item {
            syn::TraitItem::Const(item) => &item.attrs,
            syn::TraitItem::Fn(item) => &item.attrs,
            syn::TraitItem::Type(item) => &item.attrs,
            syn::TraitItem::Macro(item) => &item.attrs,
            _ => panic!("the executor guard must handle every trait item kind"),
        };
        if !marks_test_only(attributes) {
            visit::visit_trait_item(self, item);
        }
    }

    fn visit_expr_path(&mut self, expression: &'ast syn::ExprPath) {
        let segments = &expression.path.segments;
        let blocking = segments
            .last()
            .is_some_and(|part| part.ident == "spawn_blocking");
        let thread = segments.last().is_some_and(|part| part.ident == "spawn")
            && segments
                .iter()
                .rev()
                .nth(1)
                .is_some_and(|part| part.ident == "thread");

        if blocking || thread {
            self.violations.push(
                segments
                    .iter()
                    .map(|part| part.ident.to_string())
                    .collect::<Vec<_>>()
                    .join("::"),
            );
        }

        visit::visit_expr_path(self, expression);
    }

    fn visit_use_tree(&mut self, tree: &'ast syn::UseTree) {
        let imported = match tree {
            syn::UseTree::Name(name) => Some(&name.ident),
            syn::UseTree::Rename(rename) => Some(&rename.ident),
            _ => None,
        };
        if imported.is_some_and(|name| name == "spawn_blocking") {
            self.violations.push("spawn_blocking import".into());
        }
        visit::visit_use_tree(self, tree);
    }

    fn visit_token_stream(&mut self, stream: &'ast proc_macro2::TokenStream) {
        self.inspect_macro_tokens(stream);
    }
}

impl ExecutorGuard {
    fn inspect_macro_tokens(&mut self, stream: &proc_macro2::TokenStream) {
        use proc_macro2::TokenTree;

        let tokens: Vec<_> = stream.clone().into_iter().collect();
        for (index, token) in tokens.iter().enumerate() {
            match token {
                TokenTree::Group(group) => self.inspect_macro_tokens(&group.stream()),
                TokenTree::Ident(name) => {
                    let previous: Vec<_> = tokens[..index]
                        .iter()
                        .rev()
                        .take(3)
                        .map(ToString::to_string)
                        .collect();
                    if name == "spawn_blocking" && previous.first().is_none_or(|value| value != ".")
                        || name == "spawn" && previous == [":", ":", "thread"]
                    {
                        self.violations.push(format!("{name} in macro"));
                    }
                }
                TokenTree::Punct(_) | TokenTree::Literal(_) => {}
            }
        }
    }
}
