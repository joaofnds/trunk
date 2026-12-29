use syn::punctuated::Punctuated;
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{
    Arm, Block, Expr, ExprClosure, ExprForLoop, ExprIf, ExprWhile, Field, Ident, ImplItem,
    ImplItemConst, ImplItemFn, ItemConst, ItemFn, ItemImpl, ItemMod, ItemStatic, Macro, PatIdent,
    Token, TraitItemFn,
};

pub(super) struct DeclaredName {
    pub(super) name: String,
    pub(super) line: usize,
    pub(super) life: Life,
}

pub(super) enum Life {
    /// Other functions can use the name.
    Unbounded,
    Lines(usize),
}

pub(super) fn declared_in(source: &str) -> Vec<DeclaredName> {
    let mut reader = Reader::default();
    reader.visit_file(&syn::parse_file(source).unwrap());

    reader.names
}

#[derive(Default)]
struct Reader {
    names: Vec<DeclaredName>,
    /// The last line of each scope around the code being read, the innermost at the end.
    scope_ends: Vec<usize>,
}

impl Reader {
    fn add(&mut self, name: &Ident, life: Life) {
        self.names.push(DeclaredName {
            name: name.to_string(),
            line: name.span().start().line,
            life,
        });
    }

    fn within(&mut self, scope: &impl Spanned, read: impl FnOnce(&mut Self)) {
        self.scope_ends.push(scope.span().end().line);
        read(self);
        self.scope_ends.pop();
    }
}

impl<'ast> Visit<'ast> for Reader {
    fn visit_pat_ident(&mut self, variable: &'ast PatIdent) {
        let is_constant = variable.ident.to_string().starts_with(char::is_uppercase);
        if let Some(end) = self.scope_ends.last()
            && !is_constant
        {
            let lines = end + 1 - variable.span().start().line;
            self.add(&variable.ident, Life::Lines(lines));
        }

        visit::visit_pat_ident(self, variable);
    }

    fn visit_item_fn(&mut self, function: &'ast ItemFn) {
        self.add(&function.sig.ident, Life::Unbounded);
        self.within(function, |reader| visit::visit_item_fn(reader, function));
    }

    fn visit_impl_item_fn(&mut self, method: &'ast ImplItemFn) {
        self.add(&method.sig.ident, Life::Unbounded);
        self.within(method, |reader| visit::visit_impl_item_fn(reader, method));
    }

    fn visit_trait_item_fn(&mut self, method: &'ast TraitItemFn) {
        self.add(&method.sig.ident, Life::Unbounded);
        self.within(method, |reader| visit::visit_trait_item_fn(reader, method));
    }

    /// The trait names its methods and their parameters, which may be the standard library's.
    fn visit_item_impl(&mut self, implementation: &'ast ItemImpl) {
        if implementation.trait_.is_none() {
            visit::visit_item_impl(self, implementation);
            return;
        }

        for item in &implementation.items {
            if let ImplItem::Fn(method) = item {
                self.visit_block(&method.block);
            }
        }
    }

    fn visit_expr_closure(&mut self, closure: &'ast ExprClosure) {
        self.within(closure, |reader| visit::visit_expr_closure(reader, closure));
    }

    fn visit_block(&mut self, block: &'ast Block) {
        self.within(block, |reader| visit::visit_block(reader, block));
    }

    fn visit_expr_for_loop(&mut self, repeated: &'ast ExprForLoop) {
        self.within(repeated, |reader| {
            visit::visit_expr_for_loop(reader, repeated);
        });
    }

    fn visit_arm(&mut self, arm: &'ast Arm) {
        self.within(arm, |reader| visit::visit_arm(reader, arm));
    }

    fn visit_expr_if(&mut self, branch: &'ast ExprIf) {
        self.within(&branch.then_branch, |reader| {
            reader.visit_expr(&branch.cond);
        });
        self.visit_block(&branch.then_branch);
        if let Some((_, otherwise)) = &branch.else_branch {
            self.visit_expr(otherwise);
        }
    }

    fn visit_expr_while(&mut self, repeated: &'ast ExprWhile) {
        self.within(repeated, |reader| visit::visit_expr_while(reader, repeated));
    }

    fn visit_field(&mut self, field: &'ast Field) {
        if let Some(name) = &field.ident {
            self.add(name, Life::Unbounded);
        }
    }

    fn visit_item_const(&mut self, constant: &'ast ItemConst) {
        self.add(&constant.ident, Life::Unbounded);
        visit::visit_item_const(self, constant);
    }

    fn visit_impl_item_const(&mut self, constant: &'ast ImplItemConst) {
        self.add(&constant.ident, Life::Unbounded);
        visit::visit_impl_item_const(self, constant);
    }

    fn visit_item_static(&mut self, item: &'ast ItemStatic) {
        self.add(&item.ident, Life::Unbounded);
        visit::visit_item_static(self, item);
    }

    fn visit_item_mod(&mut self, module: &'ast ItemMod) {
        self.add(&module.ident, Life::Unbounded);
        visit::visit_item_mod(self, module);
    }

    fn visit_macro(&mut self, call: &'ast Macro) {
        if let Ok(arguments) = call.parse_body_with(Punctuated::<Expr, Token![,]>::parse_terminated)
        {
            for argument in &arguments {
                self.visit_expr(argument);
            }
        }
    }
}
