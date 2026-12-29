use std::path::Path;

use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{Block, Expr, ExprClosure, ImplItemFn, ItemFn, Stmt, TraitItemFn};

use crate::shipped_code::workspace_sources;

const LONGEST_PARAGRAPH: usize = 4;

pub(super) fn unbroken_in_the_workspace() -> Vec<String> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));

    workspace_sources()
        .into_iter()
        .flat_map(|file| {
            let source = std::fs::read_to_string(&file).unwrap();
            let shown = file.strip_prefix(manifest).unwrap().display().to_string();

            unbroken_in(&source)
                .into_iter()
                .map(move |line| format!("{shown}:{line}"))
        })
        .collect()
}

/// The first line of each long body that names a value and acts on one with no empty line
/// anywhere in it.
pub(super) fn unbroken_in(source: &str) -> Vec<usize> {
    let mut reader = Reader {
        lines: source.lines().collect(),
        unbroken: Vec::new(),
    };
    reader.visit_file(&syn::parse_file(source).unwrap());

    reader.unbroken
}

struct Reader<'a> {
    lines: Vec<&'a str>,
    unbroken: Vec<usize>,
}

impl Reader<'_> {
    fn read(&mut self, body: &Block) {
        let [first, .., last] = body.stmts.as_slice() else {
            return;
        };

        let names = body
            .stmts
            .iter()
            .filter(|statement| matches!(statement, Stmt::Local(_)))
            .count();
        let (start, end) = (first.span().start().line, last.span().start().line);
        let is_broken = self.lines[start..end]
            .iter()
            .any(|line| line.trim().is_empty());
        if body.stmts.len() > LONGEST_PARAGRAPH
            && names > 0
            && names < body.stmts.len()
            && !is_broken
        {
            self.unbroken.push(start);
        }
    }
}

impl<'ast> Visit<'ast> for Reader<'_> {
    fn visit_item_fn(&mut self, function: &'ast ItemFn) {
        self.read(&function.block);
        visit::visit_item_fn(self, function);
    }

    fn visit_impl_item_fn(&mut self, method: &'ast ImplItemFn) {
        self.read(&method.block);
        visit::visit_impl_item_fn(self, method);
    }

    fn visit_trait_item_fn(&mut self, method: &'ast TraitItemFn) {
        if let Some(body) = &method.default {
            self.read(body);
        }

        visit::visit_trait_item_fn(self, method);
    }

    fn visit_expr_closure(&mut self, closure: &'ast ExprClosure) {
        if let Expr::Block(body) = closure.body.as_ref() {
            self.read(&body.block);
        }

        visit::visit_expr_closure(self, closure);
    }
}
