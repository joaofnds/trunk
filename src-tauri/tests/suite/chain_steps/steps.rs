use std::collections::HashSet;
use std::path::Path;

use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{
    BinOp, Expr, ExprAssign, ExprBinary, ExprCall, ExprClosure, ExprIf, ExprMatch, ExprMethodCall,
    ExprReturn, Item, Local, Pat, PatIdent,
};

use crate::shipped_code::{is_test_only, items_of, shipped_files, workspace_crate_roots};

const LOOPS: [&str; 2] = ["for_each", "try_for_each"];

const STEPS: [&str; 28] = [
    "all",
    "and_then",
    "any",
    "filter",
    "filter_map",
    "find",
    "find_map",
    "flat_map",
    "fold",
    "inspect",
    "is_none_or",
    "is_some_and",
    "map",
    "map_or",
    "map_or_else",
    "map_while",
    "max_by_key",
    "min_by_key",
    "or_else",
    "partition",
    "position",
    "rposition",
    "scan",
    "skip_while",
    "take_while",
    "then",
    "try_fold",
    "unwrap_or_else",
];

const CHANGING: [&str; 19] = [
    "append",
    "as_mut",
    "clear",
    "drain",
    "entry",
    "extend",
    "get_or_insert_with",
    "insert",
    "next",
    "pop",
    "pop_back",
    "pop_front",
    "push",
    "push_back",
    "push_front",
    "push_str",
    "remove",
    "take",
    "truncate",
];

/// What hands out a place inside its receiver, so writing there changes the receiver.
const REACHING: [&str; 7] = [
    "as_mut",
    "borrow_mut",
    "expect",
    "get_mut",
    "last_mut",
    "lock",
    "unwrap",
];

pub(super) fn misused_steps_in(source: &str) -> Vec<String> {
    let mut chains = Chains::default();
    chains.visit_file(&syn::parse_file(source).unwrap());

    chains.found.into_iter().map(|misuse| misuse.said).collect()
}

pub(super) fn misused_steps_in_the_workspace() -> Vec<String> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));

    workspace_crate_roots()
        .iter()
        .flat_map(|root| ["src/lib.rs", "src/main.rs"].map(|file| root.join(file)))
        .filter(|file| file.is_file())
        .flat_map(|root| shipped_files(&root))
        .flat_map(|file| {
            let shown = file.strip_prefix(manifest).unwrap().display().to_string();

            misused_steps_of(&file)
                .into_iter()
                .map(move |misuse| format!("{shown}:{}: {}", misuse.line, misuse.said))
        })
        .collect()
}

fn misused_steps_of(file: &Path) -> Vec<Misuse> {
    let mut chains = Chains::default();
    for item in &items_of(file) {
        chains.visit_item(item);
    }

    chains.found
}

struct Misuse {
    line: usize,
    said: String,
}

#[derive(Default)]
struct Chains {
    found: Vec<Misuse>,
}

impl Chains {
    fn check(&mut self, step: &str, closure: &ExprClosure) {
        let line = closure.span().start().line;
        let body = Body::of(closure);

        if step == "filter" && matches!(closure.inputs.first(), Some(Pat::Wild(_))) {
            self.found.push(Misuse {
                line,
                said: format!("{step} ignores its value"),
            });
        }

        if body.chooses {
            self.found.push(Misuse {
                line,
                said: format!("{step} chooses"),
            });
        }

        if let Some(changed) = body.changed {
            self.found.push(Misuse {
                line,
                said: format!("{step} changes {changed}"),
            });
        }
    }
}

impl<'ast> Visit<'ast> for Chains {
    fn visit_item(&mut self, item: &'ast Item) {
        if !is_test_only(item) {
            visit::visit_item(self, item);
        }
    }

    fn visit_expr_method_call(&mut self, call: &'ast ExprMethodCall) {
        let step = call.method.to_string();
        if LOOPS.contains(&step.as_str()) {
            self.found.push(Misuse {
                line: call.method.span().start().line,
                said: format!("{step} is a loop"),
            });
        }
        if STEPS.contains(&step.as_str()) {
            for given in &call.args {
                if let Expr::Closure(closure) = given {
                    self.check(&step, closure);
                }
            }
        }

        visit::visit_expr_method_call(self, call);
    }
}

/// What a closure does apart from the closures inside it, which are steps of their own.
struct Body {
    own: HashSet<String>,
    chooses: bool,
    changed: Option<String>,
}

impl Body {
    fn of(closure: &ExprClosure) -> Self {
        let mut names = Names::default();
        names.visit_expr_closure(closure);

        let mut body = Self {
            own: names.declared,
            chooses: false,
            changed: None,
        };
        body.visit_expr(&closure.body);

        body
    }

    fn change(&mut self, changed: &Expr) {
        if let Some(name) = owner_of(changed)
            && !self.own.contains(&name)
        {
            self.changed.get_or_insert(name);
        }
    }
}

impl<'ast> Visit<'ast> for Body {
    fn visit_expr_closure(&mut self, _: &'ast ExprClosure) {}

    fn visit_expr_if(&mut self, choice: &'ast ExprIf) {
        self.chooses = true;
        visit::visit_expr_if(self, choice);
    }

    fn visit_expr_match(&mut self, choice: &'ast ExprMatch) {
        self.chooses = true;
        visit::visit_expr_match(self, choice);
    }

    fn visit_expr_return(&mut self, exit: &'ast ExprReturn) {
        self.chooses = true;
        visit::visit_expr_return(self, exit);
    }

    fn visit_local(&mut self, local: &'ast Local) {
        self.chooses |= local
            .init
            .as_ref()
            .is_some_and(|value| value.diverge.is_some());
        visit::visit_local(self, local);
    }

    fn visit_expr_assign(&mut self, assignment: &'ast ExprAssign) {
        self.change(&assignment.left);
        visit::visit_expr_assign(self, assignment);
    }

    fn visit_expr_binary(&mut self, operation: &'ast ExprBinary) {
        if assigns(&operation.op) {
            self.change(&operation.left);
        }
        visit::visit_expr_binary(self, operation);
    }

    fn visit_expr_call(&mut self, call: &'ast ExprCall) {
        for given in &call.args {
            if let Expr::Reference(lent) = given
                && lent.mutability.is_some()
            {
                self.change(&lent.expr);
            }
        }
        visit::visit_expr_call(self, call);
    }

    fn visit_expr_method_call(&mut self, call: &'ast ExprMethodCall) {
        if CHANGING.contains(&call.method.to_string().as_str()) {
            self.change(&call.receiver);
        }
        visit::visit_expr_method_call(self, call);
    }
}

const fn assigns(operator: &BinOp) -> bool {
    matches!(
        operator,
        BinOp::AddAssign(_)
            | BinOp::SubAssign(_)
            | BinOp::MulAssign(_)
            | BinOp::DivAssign(_)
            | BinOp::RemAssign(_)
            | BinOp::BitXorAssign(_)
            | BinOp::BitAndAssign(_)
            | BinOp::BitOrAssign(_)
            | BinOp::ShlAssign(_)
            | BinOp::ShrAssign(_)
    )
}

/// The name of the value that holds the place written, as `a` does in `a.b[c]`.
fn owner_of(place: &Expr) -> Option<String> {
    match place {
        Expr::Path(name) => name.path.get_ident().map(ToString::to_string),
        Expr::Field(field) => owner_of(&field.base),
        Expr::Index(entry) => owner_of(&entry.expr),
        Expr::Unary(target) => owner_of(&target.expr),
        Expr::Paren(inner) => owner_of(&inner.expr),
        Expr::MethodCall(call) if REACHING.contains(&call.method.to_string().as_str()) => {
            owner_of(&call.receiver)
        }
        _ => None,
    }
}

#[derive(Default)]
struct Names {
    declared: HashSet<String>,
}

impl<'ast> Visit<'ast> for Names {
    fn visit_pat_ident(&mut self, name: &'ast PatIdent) {
        self.declared.insert(name.ident.to_string());
        visit::visit_pat_ident(self, name);
    }
}
