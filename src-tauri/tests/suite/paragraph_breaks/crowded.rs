use std::path::Path;

use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{
    Block, Expr, ExprClosure, ExprMatch, ImplItemFn, ItemFn, ReturnType, Signature, Stmt,
    TraitItemFn,
};

use crate::shipped_code::workspace_sources;

pub(super) fn crowded_in_the_workspace() -> Vec<String> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));

    workspace_sources()
        .into_iter()
        .flat_map(|file| {
            let source = std::fs::read_to_string(&file).unwrap();
            let shown = file.strip_prefix(manifest).unwrap().display().to_string();

            crowded_in(&source)
                .into_iter()
                .map(move |line| format!("{shown}:{line}"))
        })
        .collect()
}

/// The last line of each statement that leaves early or stands over a result, and has no
/// empty line under it.
pub(super) fn crowded_in(source: &str) -> Vec<usize> {
    let mut reader = Reader {
        lines: source.lines().collect(),
        crowded: Vec::new(),
    };
    reader.visit_file(&syn::parse_file(source).unwrap());

    reader.crowded
}

struct Reader<'a> {
    lines: Vec<&'a str>,
    crowded: Vec<usize>,
}

impl Reader<'_> {
    fn read_function(&mut self, signature: &Signature, body: &Block) {
        if matches!(signature.output, ReturnType::Type(..)) {
            self.read_over_result(body);
        }
    }

    fn read_over_result(&mut self, body: &Block) {
        if let [
            _,
            ..,
            above,
            Stmt::Expr(_, None) | Stmt::Expr(Expr::Return(_), _),
        ] = body.stmts.as_slice()
        {
            self.read(above);
        }
    }

    fn read(&mut self, statement: &Stmt) {
        let last_line = statement.span().end().line;
        if !self.lines[last_line].trim().is_empty() && !self.crowded.contains(&last_line) {
            self.crowded.push(last_line);
        }
    }
}

impl<'ast> Visit<'ast> for Reader<'_> {
    fn visit_item_fn(&mut self, function: &'ast ItemFn) {
        self.read_function(&function.sig, &function.block);
        visit::visit_item_fn(self, function);
    }

    fn visit_impl_item_fn(&mut self, method: &'ast ImplItemFn) {
        self.read_function(&method.sig, &method.block);
        visit::visit_impl_item_fn(self, method);
    }

    fn visit_trait_item_fn(&mut self, method: &'ast TraitItemFn) {
        if let Some(body) = &method.default {
            self.read_function(&method.sig, body);
        }

        visit::visit_trait_item_fn(self, method);
    }

    fn visit_expr_closure(&mut self, closure: &'ast ExprClosure) {
        if let Expr::Block(body) = closure.body.as_ref()
            && !ends_in_a_branch(&body.block)
        {
            self.read_over_result(&body.block);
        }

        visit::visit_expr_closure(self, closure);
    }

    fn visit_block(&mut self, block: &'ast Block) {
        let followed = block.stmts.split_last().map_or(&[][..], |(_, rest)| rest);
        for statement in followed.iter().filter(|statement| leaves_early(statement)) {
            self.read(statement);
        }

        visit::visit_block(self, block);
    }
}

/// A closure declares no type, so nothing says whether the branch it ends in answers or acts.
fn ends_in_a_branch(body: &Block) -> bool {
    matches!(
        body.stmts.last(),
        Some(Stmt::Expr(
            Expr::If(_) | Expr::Match(_) | Expr::Block(_) | Expr::ForLoop(_) | Expr::While(_),
            _
        ))
    )
}

fn leaves_early(statement: &Stmt) -> bool {
    match statement {
        Stmt::Local(local) => local.init.as_ref().is_some_and(|init| {
            init.diverge.is_some()
                || matches!(&*init.expr, Expr::Match(choice) if may_leave(choice))
        }),
        Stmt::Expr(Expr::If(branch), _) => {
            branch.else_branch.is_none() && ends_by_leaving(&branch.then_branch)
        }
        Stmt::Expr(Expr::Match(choice), _) => may_leave(choice),
        _ => false,
    }
}

fn may_leave(choice: &ExprMatch) -> bool {
    choice.arms.iter().any(|arm| match arm.body.as_ref() {
        Expr::Block(body) => ends_by_leaving(&body.block),
        body => leaves(body),
    })
}

fn ends_by_leaving(body: &Block) -> bool {
    matches!(body.stmts.last(), Some(Stmt::Expr(last, _)) if leaves(last))
}

const fn leaves(code: &Expr) -> bool {
    matches!(code, Expr::Return(_) | Expr::Break(_) | Expr::Continue(_))
}
