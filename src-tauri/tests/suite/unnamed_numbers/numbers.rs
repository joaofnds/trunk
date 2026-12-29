use syn::visit::{self, Visit};
use syn::{
    Arm, Expr, ExprArray, ExprCall, ExprLit, ExprRepeat, ExprTuple, FieldValue, ImplItemConst,
    ImplItemFn, Item, Lit, LitInt, Pat, Type,
};

use crate::shipped_code::{is_test_only, marks_test_only, shipped_in_the_workspace, shown};

const KNOWN_TO_EVERY_READER: [f64; 5] = [0.0, 1.0, 2.0, 100.0, 1_000.0];

/// Each writes out a published formula or table, whose numbers have no other name.
const PUBLISHED: [&str; 3] = [
    "git/src/calendar.rs",
    "src/updates/network/public_address.rs",
    "tui/src/gui_colors.rs",
];

/// The made-up repositories, whose numbers count the days and commits of a story.
const SCENES: &str = "fixtures/";

pub(super) fn unnamed_in_the_workspace() -> Vec<String> {
    shipped_in_the_workspace()
        .into_iter()
        .map(|file| (shown(&file), file))
        .filter(|(shown, _)| !shown.starts_with(SCENES) && !PUBLISHED.contains(&shown.as_str()))
        .flat_map(|(shown, file)| {
            let source = std::fs::read_to_string(file).unwrap();

            unnamed_in(&source)
                .into_iter()
                .map(move |number| format!("{shown}:{number}"))
        })
        .collect()
}

/// The line and the digits of each number that nothing around it names.
pub(super) fn unnamed_in(source: &str) -> Vec<String> {
    let mut reader = Reader::default();
    reader.visit_file(&syn::parse_file(source).unwrap());

    reader.unnamed
}

#[derive(Default)]
struct Reader {
    unnamed: Vec<String>,
}

impl Reader {
    /// `Duration::from_secs(5)` is as much the value of a field as 5 is.
    fn visit_held_by_a_name(&mut self, value: &Expr) {
        match value {
            Expr::Call(ExprCall { args, .. }) => self.visit_what_is_no_number(args),
            value => self.visit_what_is_no_number([value]),
        }
    }

    fn visit_what_is_no_number<'ast>(&mut self, listed: impl IntoIterator<Item = &'ast Expr>) {
        for value in listed {
            if !is_a_number(value) {
                self.visit_expr(value);
            }
        }
    }
}

impl<'ast> Visit<'ast> for Reader {
    fn visit_item(&mut self, item: &'ast Item) {
        if !is_test_only(item) && !matches!(item, Item::Const(_) | Item::Static(_)) {
            visit::visit_item(self, item);
        }
    }

    fn visit_impl_item_fn(&mut self, method: &'ast ImplItemFn) {
        if !marks_test_only(&method.attrs) {
            visit::visit_impl_item_fn(self, method);
        }
    }

    fn visit_impl_item_const(&mut self, _: &'ast ImplItemConst) {}

    fn visit_type(&mut self, _: &'ast Type) {}

    fn visit_pat(&mut self, _: &'ast Pat) {}

    fn visit_field_value(&mut self, field: &'ast FieldValue) {
        self.visit_held_by_a_name(&field.expr);
    }

    fn visit_arm(&mut self, row: &'ast Arm) {
        if let Some((_, guard)) = &row.guard {
            self.visit_expr(guard);
        }

        self.visit_held_by_a_name(&row.body);
    }

    fn visit_expr_array(&mut self, list: &'ast ExprArray) {
        self.visit_what_is_no_number(&list.elems);
    }

    fn visit_expr_tuple(&mut self, list: &'ast ExprTuple) {
        self.visit_what_is_no_number(&list.elems);
    }

    fn visit_expr_repeat(&mut self, buffer: &'ast ExprRepeat) {
        self.visit_what_is_no_number([&*buffer.expr]);
    }

    fn visit_expr_lit(&mut self, literal: &'ast ExprLit) {
        if let Some(value) = value_of(&literal.lit)
            && !KNOWN_TO_EVERY_READER.contains(&value)
        {
            let line = literal.lit.span().start().line;
            self.unnamed.push(format!("{line}: {value}"));
        }
    }
}

fn is_a_number(value: &Expr) -> bool {
    match value {
        Expr::Lit(literal) => value_of(&literal.lit).is_some(),
        Expr::Unary(signed) => is_a_number(&signed.expr),
        _ => false,
    }
}

fn value_of(literal: &Lit) -> Option<f64> {
    match literal {
        Lit::Int(number) if is_a_file_mode(number) => None,
        Lit::Int(number) => number.base10_parse::<u32>().ok().map(f64::from),
        Lit::Float(number) => number.base10_parse().ok(),
        _ => None,
    }
}

fn is_a_file_mode(number: &LitInt) -> bool {
    number.to_string().starts_with("0o")
}
