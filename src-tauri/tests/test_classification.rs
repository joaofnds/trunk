//! Every backend event belongs to the repository or to the app, stated where it is
//! named, so that a server beside a repository can be held to the repository's events
//! (`docs/decisions/2026-12-02-a-repository-on-another-machine-is-served-by-trunk-beside-it.md`).

#[path = "common/sources.rs"]
mod sources;

use std::collections::BTreeMap;
use std::path::Path;

use proc_macro2::{Delimiter, TokenStream, TokenTree};
use syn::punctuated::Punctuated;
use syn::visit::Visit;
use trunk_lib::events;

/// Where each method of Tauri's `Emitter` takes the event name, and how many arguments
/// the method takes. A method of the same name with another count is not the emitter's.
const EMITTERS: [(&str, usize, usize); 6] = [
    ("emit", 0, 2),
    ("emit_str", 0, 2),
    ("emit_filter", 0, 3),
    ("emit_str_filter", 0, 3),
    ("emit_to", 1, 3),
    ("emit_str_to", 1, 3),
];

/// The event name one emit call passes, as far as the source states it. A computed
/// name carries the call's arguments as written.
#[derive(Debug, PartialEq, Eq)]
enum Emitted {
    Literal(String),
    Constant(String),
    Computed(String),
}

fn emitted_events(source: &str) -> Vec<Emitted> {
    let tokens: TokenStream = source
        .parse()
        .expect("the event guard must lex every source");
    let mut found = Vec::new();
    collect_emits(tokens, &mut found);
    found
}

fn collect_emits(stream: TokenStream, found: &mut Vec<Emitted>) {
    let tokens: Vec<TokenTree> = stream.into_iter().collect();
    for (index, token) in tokens.iter().enumerate() {
        let TokenTree::Group(group) = token else {
            continue;
        };
        collect_emits(group.stream(), found);

        let called = index
            .checked_sub(1)
            .and_then(|before| match &tokens[before] {
                TokenTree::Ident(name) => Some((before, name.to_string())),
                _ => None,
            });
        let Some((name_index, name)) = called else {
            continue;
        };
        let emitter = EMITTERS.iter().find(|(method, ..)| *method == name);
        let (Some(&(_, position, arity)), Delimiter::Parenthesis) = (emitter, group.delimiter())
        else {
            continue;
        };
        let before_name = name_index
            .checked_sub(1)
            .map(|before| tokens[before].to_string());
        let receiver_arguments = match before_name.as_deref() {
            Some("fn") => continue,
            Some(".") => 0,
            _ => 1,
        };

        let written = group.stream().to_string();
        let Ok(arguments) = syn::parse::Parser::parse2(
            Punctuated::<syn::Expr, syn::Token![,]>::parse_terminated,
            group.stream(),
        ) else {
            found.push(Emitted::Computed(written));
            continue;
        };
        if arguments.len() == arity + receiver_arguments {
            let name = &arguments[position + receiver_arguments];
            found.push(stated_name(name).unwrap_or(Emitted::Computed(written)));
        }
    }
}

fn stated_name(expression: &syn::Expr) -> Option<Emitted> {
    match expression {
        syn::Expr::Lit(syn::ExprLit {
            lit: syn::Lit::Str(name),
            ..
        }) => Some(Emitted::Literal(name.value())),
        syn::Expr::Path(constant) => {
            let name = constant.path.segments.last()?;
            Some(Emitted::Constant(name.ident.to_string()))
        }
        syn::Expr::Reference(borrowed) => stated_name(&borrowed.expr),
        syn::Expr::Paren(wrapped) => stated_name(&wrapped.expr),
        _ => None,
    }
}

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
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let sources: Vec<(String, String)> = sources::rust_sources(&root)
        .into_iter()
        .map(|path| {
            let file = path.strip_prefix(&root).unwrap().display().to_string();
            (file, std::fs::read_to_string(&path).unwrap())
        })
        .collect();
    let mut constants = StringConstants::default();
    for (_, source) in &sources {
        constants
            .visit_file(&syn::parse_file(source).expect("the event guard must parse every source"));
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

fn sets_naming(event: &str) -> Vec<&'static str> {
    let mut sets = Vec::new();
    if events::REPOSITORY.contains(&event) {
        sets.push("repository");
    }
    if events::APP.contains(&event) {
        sets.push("app");
    }
    sets
}

#[test]
fn every_emitted_event_is_classified() {
    let sites = emit_sites();

    let unclassified: Vec<String> = sites
        .iter()
        .filter_map(|site| match &site.name {
            Err(unreadable) => Some(format!("{} emits {unreadable}", site.file)),
            Ok(name) => match sets_naming(name).as_slice() {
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

#[test]
fn the_event_scan_reads_names_from_method_calls_function_calls_and_macro_bodies() {
    let source = r#"
        fn production(app: &tauri::AppHandle) {
            let _ = app.emit("literal", ());
            let _ = app.emit_to("main", NAMED, ());
            let _ = tauri::Emitter::emit(app, "function", ());
            tokio::select! {
                _ = done => { let _ = app.emit_filter("in-a-macro", (), |_| true); },
            }
        }
    "#;

    let found = emitted_events(source);

    assert_eq!(
        found,
        [
            Emitted::Literal("literal".into()),
            Emitted::Constant("NAMED".into()),
            Emitted::Literal("function".into()),
            Emitted::Literal("in-a-macro".into()),
        ]
    );
}

#[test]
fn the_event_scan_reports_a_name_it_cannot_read() {
    let source = r#"fn production() { let _ = app.emit(&format!("{prefix}-changed"), ()); }"#;

    let found = emitted_events(source);

    assert!(
        matches!(found.as_slice(), [Emitted::Computed(_)]),
        "{found:?}"
    );
}

#[test]
fn the_event_scan_skips_a_method_that_only_shares_the_name() {
    let source = r"
        impl Coordinator {
            fn emit<R: Runtime>(&self, app: &AppHandle<R>) -> UpdateStatus { self.status() }
        }
        fn production() { coordinator.emit(app); }
    ";

    let found = emitted_events(source);

    assert_eq!(found, []);
}
