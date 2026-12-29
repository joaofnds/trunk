use std::collections::{HashMap, HashSet};
use std::path::Path;

use syn::punctuated::Punctuated;
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{Expr, ExprCall, ExprMethodCall, File, FnArg, Lit, Macro, Signature, Token, Type};

use crate::shipped_code::workspace_sources;

/// How a function that takes one value and keeps it is called. Its name says what the
/// value is.
const KEEPERS: [&str; 2] = ["set_", "with_"];

pub(super) fn bare_flags_in(source: &str) -> Vec<String> {
    let file = syn::parse_file(source).unwrap();
    let mut flags = Flags::default();
    flags.visit_file(&file);

    flags
        .handed_in(&file)
        .into_iter()
        .map(|call| call.written)
        .collect()
}

pub(super) fn bare_flags_in_the_workspace() -> Vec<String> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let files: Vec<_> = workspace_sources()
        .into_iter()
        .map(|path| {
            let source = std::fs::read_to_string(&path).unwrap();
            let shown = path.strip_prefix(manifest).unwrap().display().to_string();

            (shown, syn::parse_file(&source).unwrap())
        })
        .collect();
    let mut flags = Flags::default();
    for (_, file) in &files {
        flags.visit_file(file);
    }

    files
        .iter()
        .flat_map(|(shown, file)| {
            flags
                .handed_in(file)
                .into_iter()
                .map(move |call| format!("{shown}:{}: {}", call.line, call.written))
        })
        .collect()
}

/// Where each function takes a `bool`, past any receiver, by the function's name.
#[derive(Default)]
struct Flags {
    places: HashMap<String, HashSet<usize>>,
}

impl Flags {
    fn handed_in(&self, file: &File) -> Vec<Call> {
        let mut reader = Calls {
            flags: self,
            found: Vec::new(),
        };
        reader.visit_file(file);

        reader.found
    }

    fn is_handed_one(&self, name: &str, values: &Punctuated<Expr, Token![,]>) -> bool {
        if values.len() == 1 && KEEPERS.iter().any(|keeper| name.starts_with(keeper)) {
            return false;
        }

        self.places.get(name).is_some_and(|places| {
            values
                .iter()
                .enumerate()
                .any(|(place, value)| places.contains(&place) && is_bare_flag(value))
        })
    }
}

impl<'ast> Visit<'ast> for Flags {
    fn visit_signature(&mut self, signature: &'ast Signature) {
        let taken = signature.inputs.iter().filter_map(|input| match input {
            FnArg::Typed(taken) => Some(&*taken.ty),
            FnArg::Receiver(_) => None,
        });
        let places: Vec<_> = taken
            .enumerate()
            .filter(|(_, kind)| matches!(kind, Type::Path(kind) if kind.path.is_ident("bool")))
            .map(|(place, _)| place)
            .collect();

        if !places.is_empty() {
            let known = self.places.entry(signature.ident.to_string()).or_default();
            known.extend(places);
        }
    }
}

struct Call {
    line: usize,
    written: String,
}

struct Calls<'a> {
    flags: &'a Flags,
    found: Vec<Call>,
}

impl Calls<'_> {
    fn add(&mut self, call: &impl Spanned) {
        let span = call.span();

        self.found.push(Call {
            line: span.start().line,
            written: span.source_text().unwrap(),
        });
    }
}

impl<'ast> Visit<'ast> for Calls<'_> {
    fn visit_expr_call(&mut self, call: &'ast ExprCall) {
        if let Expr::Path(called) = &*call.func
            && let Some(name) = called.path.segments.last()
            && self
                .flags
                .is_handed_one(&name.ident.to_string(), &call.args)
        {
            self.add(call);
        }

        visit::visit_expr_call(self, call);
    }

    fn visit_expr_method_call(&mut self, call: &'ast ExprMethodCall) {
        if self
            .flags
            .is_handed_one(&call.method.to_string(), &call.args)
        {
            self.add(call);
        }

        visit::visit_expr_method_call(self, call);
    }

    fn visit_macro(&mut self, called: &'ast Macro) {
        let values = called.parse_body_with(Punctuated::<Expr, Token![,]>::parse_terminated);
        for value in values.iter().flatten() {
            self.visit_expr(value);
        }
    }
}

const fn is_bare_flag(value: &Expr) -> bool {
    matches!(value, Expr::Lit(literal) if matches!(literal.lit, Lit::Bool(_)))
}
