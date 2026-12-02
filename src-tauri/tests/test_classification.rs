//! Every command and every backend event belongs to the repository or to the app,
//! stated where it is registered or named, so that a server beside a repository can be
//! held to the repository's commands and events
//! (`docs/decisions/2026-12-02-a-repository-on-another-machine-is-served-by-trunk-beside-it.md`).
//!
//! The scans read tokens, because a syntax visitor does not enter a macro's body.

#[path = "common/sources.rs"]
mod sources;

use std::collections::BTreeMap;
use std::path::Path;

use proc_macro2::{Delimiter, TokenStream, TokenTree};
use serde_json::{Value, json};
use syn::punctuated::Punctuated;
use syn::visit::Visit;
use tauri::ipc::{CallbackFn, InvokeBody, InvokeResponseBody};
use tauri::test::{INVOKE_KEY, get_ipc_response, mock_builder};
use tauri::webview::InvokeRequest;
use trunk_lib::commands::registry;
use trunk_lib::events;

const COMMAND_SETS: [(&str, &[&str]); 2] = [
    ("repository", registry::repository::NAMES),
    ("app", registry::app::NAMES),
];

const EVENT_SETS: [(&str, &[&str]); 2] = [("repository", events::REPOSITORY), ("app", events::APP)];

/// The sets that name `name`, once for each time a set names it.
fn sets_naming(name: &str, sets: &[(&'static str, &[&str])]) -> Vec<&'static str> {
    sets.iter()
        .flat_map(|(set, names)| names.iter().filter(|named| **named == name).map(|_| *set))
        .collect()
}

/// The application's own sources, each as its path under `src` and its text.
fn sources() -> Vec<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    sources::rust_sources(&root)
        .into_iter()
        .map(|path| {
            let file: Vec<_> = path
                .strip_prefix(&root)
                .unwrap()
                .iter()
                .map(|part| part.to_string_lossy())
                .collect();
            (file.join("/"), std::fs::read_to_string(&path).unwrap())
        })
        .collect()
}

fn tokens_of(source: &str) -> TokenStream {
    source.parse().expect("the guard must lex every source")
}

/// A function carrying `#[tauri::command]`.
#[derive(Debug, PartialEq, Eq)]
struct Declared {
    name: String,
    is_async: bool,
}

/// Every `#[tauri::command]` in a source. One the scan cannot read as a function
/// carries what follows the attribute, as written.
fn declared_commands(source: &str) -> Vec<Result<Declared, String>> {
    let mut found = Vec::new();
    collect_commands(tokens_of(source), &mut found);
    found
}

fn collect_commands(stream: TokenStream, found: &mut Vec<Result<Declared, String>>) {
    let tokens: Vec<TokenTree> = stream.into_iter().collect();
    for (index, token) in tokens.iter().enumerate() {
        let TokenTree::Group(group) = token else {
            continue;
        };
        collect_commands(group.stream(), found);

        let is_attribute = group.delimiter() == Delimiter::Bracket
            && index
                .checked_sub(1)
                .is_some_and(|before| tokens[before].to_string() == "#");
        if !is_attribute {
            continue;
        }

        let path: String = group
            .stream()
            .into_iter()
            .take_while(|token| !matches!(token, TokenTree::Group(_)))
            .map(|token| token.to_string())
            .collect();
        let after = &tokens[index + 1..];
        match (path.as_str(), function_after(after)) {
            ("tauri::command" | "command", Some(declared)) => found.push(Ok(declared)),
            ("tauri::command", None) => {
                let written: Vec<String> = after.iter().take(6).map(ToString::to_string).collect();
                found.push(Err(written.join(" ")));
            }
            // clap's `#[command(..)]` sits on a type or a field, never on a function.
            _ => {}
        }
    }
}

/// The function an attribute sits on, past the other attributes and the visibility.
fn function_after(tokens: &[TokenTree]) -> Option<Declared> {
    let mut words = tokens
        .iter()
        .filter_map(|token| match token {
            TokenTree::Ident(word) => Some(word.to_string()),
            _ => None,
        })
        .skip_while(|word| word == "pub")
        .peekable();
    let is_async = words.next_if(|word| word == "async").is_some();
    if words.next()? != "fn" {
        return None;
    }

    Some(Declared {
        name: words.next()?,
        is_async,
    })
}

/// One `#[tauri::command]` in the application's sources.
struct CommandSite {
    file: String,
    declared: Result<Declared, String>,
}

fn command_sites() -> Vec<CommandSite> {
    sources()
        .into_iter()
        .flat_map(|(file, source)| {
            declared_commands(&source)
                .into_iter()
                .map(move |declared| CommandSite {
                    file: file.clone(),
                    declared,
                })
        })
        .collect()
}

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
    let mut found = Vec::new();
    collect_emits(tokens_of(source), &mut found);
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

/// How many times a source names `word`, at any depth.
fn mentions(stream: TokenStream, word: &str) -> usize {
    stream
        .into_iter()
        .map(|token| match token {
            TokenTree::Ident(named) => usize::from(named == word),
            TokenTree::Group(group) => mentions(group.stream(), word),
            _ => 0,
        })
        .sum()
}

/// What every call of `function` in a source is given, as written without spaces.
fn given_to(function: &str, source: &str) -> Vec<String> {
    let mut found = Vec::new();
    collect_given(function, tokens_of(source), &mut found);
    found
}

fn collect_given(function: &str, stream: TokenStream, found: &mut Vec<String>) {
    let tokens: Vec<TokenTree> = stream.into_iter().collect();
    for (index, token) in tokens.iter().enumerate() {
        let TokenTree::Group(group) = token else {
            continue;
        };
        collect_given(function, group.stream(), found);

        let called = index
            .checked_sub(1)
            .is_some_and(|before| tokens[before].to_string() == function);
        if called && group.delimiter() == Delimiter::Parenthesis {
            found.push(group.stream().to_string().split_whitespace().collect());
        }
    }
}

/// The handlers `commands/registry.rs` offers, as a call inside the crate writes them.
const REGISTRY_HANDLERS: [&str; 3] = [
    "commands::registry::handle",
    "commands::registry::repository::handle",
    "commands::registry::app::handle",
];

/// Invariant 2 of `tests/test_integ_host.rs`: the real capability set refuses any
/// other origin.
const WEBVIEW_URL: &str = "tauri://localhost";

/// The answer an application built from the repository set alone gives `command`.
fn repository_application_answer(command: &str) -> Result<InvokeResponseBody, Value> {
    let app = mock_builder()
        .invoke_handler(registry::repository::handle)
        .build(trunk_lib::context())
        .expect("build the application on the mock runtime");
    let webview = tauri::WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default())
        .build()
        .expect("create the main webview");

    get_ipc_response(
        &webview,
        InvokeRequest {
            cmd: command.into(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: WEBVIEW_URL.parse().unwrap(),
            body: InvokeBody::Json(json!({})),
            headers: tauri::http::HeaderMap::default(),
            invoke_key: INVOKE_KEY.to_string(),
        },
    )
}

fn not_found(command: &str) -> Value {
    json!(format!("Command {command} not found"))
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
fn every_command_is_in_exactly_one_set() {
    let misplaced: Vec<String> = command_sites()
        .iter()
        .filter_map(|site| match &site.declared {
            Err(unreadable) => Some(format!(
                "{} puts #[tauri::command] on `{unreadable}`",
                site.file
            )),
            Ok(command) => match sets_naming(&command.name, &COMMAND_SETS).as_slice() {
                [_] => None,
                sets => Some(format!(
                    "{} declares {}, which is in {sets:?}",
                    site.file, command.name
                )),
            },
        })
        .collect();

    assert!(
        misplaced.is_empty(),
        "each command must be named in exactly one of registry::repository and registry::app: {misplaced:#?}"
    );
}

#[test]
fn every_repository_command_is_async() {
    let declared: Vec<Declared> = command_sites()
        .into_iter()
        .filter_map(|site| site.declared.ok())
        .collect();

    let not_async: Vec<&str> = registry::repository::NAMES
        .iter()
        .copied()
        .filter(|name| {
            !declared
                .iter()
                .any(|command| command.name == *name && command.is_async)
        })
        .collect();

    assert_eq!(
        not_async,
        Vec::<&str>::new(),
        "each repository command must be an `async fn` carrying #[tauri::command]"
    );
}

#[test]
fn only_the_registry_expands_generate_handler() {
    let expansions: Vec<(String, usize)> = sources()
        .into_iter()
        .map(|(file, source)| (file, mentions(tokens_of(&source), "generate_handler")))
        .filter(|(_, count)| *count > 0)
        .collect();

    assert_eq!(expansions, [("commands/registry.rs".to_string(), 1)]);
}

#[test]
fn every_invoke_handler_is_given_a_registry_handler() {
    let handlers: Vec<(String, String)> = sources()
        .into_iter()
        .flat_map(|(file, source)| {
            given_to("invoke_handler", &source)
                .into_iter()
                .map(move |given| (file.clone(), given))
        })
        .collect();

    let outside_the_registry: Vec<&(String, String)> = handlers
        .iter()
        .filter(|(_, given)| !REGISTRY_HANDLERS.contains(&given.trim_start_matches("crate::")))
        .collect();

    assert!(
        !handlers.is_empty(),
        "the guard must find the application's handler"
    );
    assert_eq!(outside_the_registry, Vec::<&(String, String)>::new());
}

#[test]
fn an_application_built_from_the_repository_set_refuses_every_app_command() {
    let answered: Vec<&str> = registry::app::NAMES
        .iter()
        .copied()
        .filter(|name| repository_application_answer(name).err() != Some(not_found(name)))
        .collect();

    assert_eq!(answered, Vec::<&str>::new());
}

#[test]
fn the_command_scan_reads_a_command_past_its_other_attributes_and_its_visibility() {
    let source = r#"
        #[tauri::command]
        pub async fn in_the_open(path: String) {}

        #[tauri::command(rename_all = "snake_case")]
        #[allow(clippy::unused_async)]
        pub(crate) fn behind_an_attribute() {}

        macro_rules! declare {
            () => {
                #[tauri::command]
                async fn in_a_macro() {}
            };
        }
    "#;

    let found = declared_commands(source);

    let declared = |name: &str, is_async| {
        Ok(Declared {
            name: name.into(),
            is_async,
        })
    };
    assert_eq!(
        found,
        [
            declared("in_the_open", true),
            declared("behind_an_attribute", false),
            declared("in_a_macro", true),
        ]
    );
}

#[test]
fn the_command_scan_reports_a_command_attribute_it_cannot_read() {
    let source = "#[tauri::command] static NOT_A_FUNCTION: u8 = 0;";

    let found = declared_commands(source);

    assert!(matches!(found.as_slice(), [Err(_)]), "{found:?}");
}

#[test]
fn the_command_scan_skips_the_command_attribute_of_an_argument_parser() {
    let source = r#"
        #[derive(clap::Parser)]
        #[command(name = "trunk")]
        struct Arguments {
            #[command(subcommand)]
            verb: Verb,
        }
    "#;

    let found = declared_commands(source);

    assert_eq!(found, []);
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
