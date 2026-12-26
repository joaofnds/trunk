use std::path::Path;

use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{Block, Expr, Stmt};

use crate::commands::sources::rust_sources;
use crate::shipped_code::workspace_crate_roots;

pub(super) fn crowded_in_the_workspace() -> Vec<String> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));

    workspace_crate_roots()
        .iter()
        .flat_map(|root| ["src", "tests", "benches", "examples"].map(|folder| root.join(folder)))
        .filter(|folder| folder.is_dir())
        .flat_map(|folder| rust_sources(&folder))
        .flat_map(|file| {
            let source = std::fs::read_to_string(&file).unwrap();
            let shown = file.strip_prefix(manifest).unwrap().display().to_string();

            crowded_in(&source)
                .into_iter()
                .map(move |line| format!("{shown}:{line}"))
        })
        .collect()
}

/// The last line of each early return that has more code and no empty line under it.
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

impl<'ast> Visit<'ast> for Reader<'_> {
    fn visit_block(&mut self, block: &'ast Block) {
        let followed = block.stmts.split_last().map_or(&[][..], |(_, rest)| rest);
        for statement in followed.iter().filter(|statement| leaves_early(statement)) {
            let last_line = statement.span().end().line;
            if !self.lines[last_line].trim().is_empty() {
                self.crowded.push(last_line);
            }
        }

        visit::visit_block(self, block);
    }
}

fn leaves_early(statement: &Stmt) -> bool {
    match statement {
        Stmt::Local(local) => local
            .init
            .as_ref()
            .is_some_and(|init| init.diverge.is_some()),
        Stmt::Expr(Expr::If(branch), _) if branch.else_branch.is_none() => matches!(
            branch.then_branch.stmts.last(),
            Some(Stmt::Expr(
                Expr::Return(_) | Expr::Break(_) | Expr::Continue(_),
                _
            ))
        ),
        _ => false,
    }
}
