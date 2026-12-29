use syn::visit::{self, Visit};
use syn::{Expr, ExprLit, ExprMethodCall, ImplItemFn, Item, Lit};

use crate::shipped_code::{is_test_only, marks_test_only, shipped_in_the_workspace, shown};

/// What fails only where another thread panicked while it held the lock.
const POISONED: [&str; 7] = [
    "lock",
    "read",
    "wait",
    "wait_timeout",
    "wait_timeout_while",
    "wait_while",
    "write",
];

pub(super) fn unexplained_in_the_workspace() -> Vec<String> {
    shipped_in_the_workspace()
        .into_iter()
        .flat_map(|file| {
            let source = std::fs::read_to_string(&file).unwrap();
            let shown = shown(&file);

            unexplained_in(&source)
                .into_iter()
                .map(move |line| format!("{shown}:{line}"))
        })
        .collect()
}

/// The line of each unwrap of what could fail by itself, and of each expect with no words.
pub(super) fn unexplained_in(source: &str) -> Vec<usize> {
    let mut reader = Reader::default();
    reader.visit_file(&syn::parse_file(source).unwrap());

    reader.unexplained
}

#[derive(Default)]
struct Reader {
    unexplained: Vec<usize>,
}

impl<'ast> Visit<'ast> for Reader {
    fn visit_item(&mut self, item: &'ast Item) {
        if !is_test_only(item) {
            visit::visit_item(self, item);
        }
    }

    fn visit_impl_item_fn(&mut self, method: &'ast ImplItemFn) {
        if !marks_test_only(&method.attrs) {
            visit::visit_impl_item_fn(self, method);
        }
    }

    fn visit_expr_method_call(&mut self, call: &'ast ExprMethodCall) {
        if is_unexplained(call) {
            self.unexplained.push(call.method.span().start().line);
        }

        visit::visit_expr_method_call(self, call);
    }
}

fn is_unexplained(call: &ExprMethodCall) -> bool {
    if call.method == "expect" {
        return call.args.first().is_some_and(is_empty_text);
    }

    call.method == "unwrap" && !takes_a_lock(&call.receiver)
}

fn is_empty_text(given: &Expr) -> bool {
    matches!(given, Expr::Lit(ExprLit { lit: Lit::Str(text), .. }) if text.value().is_empty())
}

fn takes_a_lock(receiver: &Expr) -> bool {
    matches!(receiver, Expr::MethodCall(call)
        if POISONED.contains(&call.method.to_string().as_str()))
}
