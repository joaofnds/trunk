use crate::commands::sources;
use std::collections::BTreeMap;
use syn::visit::Visit;
use trunk_lib::events;

use crate::classification::fixtures::emits::{Emitted, emitted_events};
use crate::classification::fixtures::named_sets::sets_naming;

const EVENT_SETS: [(&str, &[&str]); 2] = [("repository", events::REPOSITORY), ("app", events::APP)];

/// Every `const NAME: &str = "value"` in a source, by name.
#[derive(Default)]
struct StringConstants(BTreeMap<String, Vec<String>>);

impl StringConstants {
    fn record(&mut self, name: &syn::Ident, value: &syn::Expr) {
        if let syn::Expr::Lit(syn::ExprLit {
            lit: syn::Lit::Str(value),
            ..
        }) = value
        {
            self.0
                .entry(name.to_string())
                .or_default()
                .push(value.value());
        }
    }

    /// The value of the constant `name`, when exactly one value carries that name.
    fn value_of(&self, name: &str) -> Option<&str> {
        match self.0.get(name).map(Vec::as_slice) {
            Some([value]) => Some(value),
            _ => None,
        }
    }
}

impl<'ast> Visit<'ast> for StringConstants {
    fn visit_item_const(&mut self, constant: &'ast syn::ItemConst) {
        self.record(&constant.ident, &constant.expr);
    }

    fn visit_impl_item_const(&mut self, constant: &'ast syn::ImplItemConst) {
        self.record(&constant.ident, &constant.expr);
    }
}

/// One emit call in the application's sources, with the name it resolves to.
struct EmitSite {
    file: String,
    name: Result<String, String>,
}

fn emit_sites() -> Vec<EmitSite> {
    let sources = sources();
    let mut constants = StringConstants::default();
    for (_, source) in &sources {
        let parsed = syn::parse_file(source).expect("the event guard must parse every source");
        constants.visit_file(&parsed);
    }

    sources
        .iter()
        .flat_map(|(file, source)| {
            emitted_events(source).into_iter().map(|emitted| EmitSite {
                file: file.clone(),
                name: resolved(emitted, &constants),
            })
        })
        .collect()
}

fn resolved(emitted: Emitted, constants: &StringConstants) -> Result<String, String> {
    match emitted {
        Emitted::Literal(name) => Ok(name),
        Emitted::Constant(constant) => constants
            .value_of(&constant)
            .map(str::to_string)
            .ok_or_else(|| format!("`{constant}`, which is not one string constant")),
        Emitted::Computed(arguments) => Err(format!("a computed name in `({arguments})`")),
    }
}

#[test]
fn every_emitted_event_is_classified() {
    let sites = emit_sites();

    let unclassified: Vec<String> = sites
        .iter()
        .filter_map(|site| match &site.name {
            Err(unreadable) => Some(format!("{} emits {unreadable}", site.file)),
            Ok(name) => match sets_naming(name, &EVENT_SETS).as_slice() {
                [_] => None,
                sets => Some(format!(
                    "{} emits {name:?}, which is in {sets:?}",
                    site.file
                )),
            },
        })
        .collect();

    assert!(
        unclassified.is_empty(),
        "each emitted event must be named in exactly one of events::REPOSITORY and events::APP: {unclassified:#?}"
    );
}

#[test]
fn every_classified_event_is_emitted() {
    let emitted: Vec<String> = emit_sites()
        .into_iter()
        .filter_map(|site| site.name.ok())
        .collect();

    let never_emitted: Vec<&str> = events::REPOSITORY
        .iter()
        .chain(events::APP)
        .copied()
        .filter(|name| !emitted.iter().any(|event| event == name))
        .collect();

    assert_eq!(never_emitted, Vec::<&str>::new());
}
