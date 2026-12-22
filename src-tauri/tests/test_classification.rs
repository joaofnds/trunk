//! Every command and every backend event belongs to the repository or to the app,
//! stated where it is registered or named, so that a server beside a repository can be
//! held to the repository's commands and events
//! (`docs/decisions/2026-12-02-a-repository-on-another-machine-is-served-by-trunk-beside-it.md`).
//!
//! The scans read tokens, because a syntax visitor does not enter a macro's body.

#[path = "common/calls.rs"]
mod calls;
#[path = "common/sources.rs"]
mod sources;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use proc_macro2::{Delimiter, TokenStream, TokenTree};
use serde_json::{Value, json};
use syn::punctuated::Punctuated;
use syn::visit::Visit;
use trunk_git::environment::Environment;
use trunk_lib::activity::ActivityState;
use trunk_lib::commands::registry;
use trunk_lib::events;
use trunk_lib::headless::{self, Answer, Headless};
use trunk_lib::machines;

const COMMAND_SETS: [(&str, &[&str]); 3] = [
    ("repository", registry::repository::NAMES),
    ("machine", registry::machine::NAMES),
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
    /// What it names each parameter, the ones Tauri fills in included.
    parameters: Vec<String>,
}

/// Every `#[tauri::command]` in a source. One the sets cannot name carries what is
/// wrong with it: the attribute is not on a function, or it renames the command, and a
/// set names a command by its function.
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
        let renamed = mentions(group.stream(), "rename") > 0;
        let after = &tokens[index + 1..];
        match (path.as_str(), function_after(after)) {
            ("tauri::command" | "command", Some(declared)) if renamed => {
                found.push(Err(format!(
                    "answers `{}` under another name",
                    declared.name
                )));
            }
            ("tauri::command" | "command", Some(declared)) => found.push(Ok(declared)),
            ("tauri::command", None) => {
                let written: Vec<String> = after.iter().take(6).map(ToString::to_string).collect();
                found.push(Err(format!("is on `{}`", written.join(" "))));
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
        .enumerate()
        .filter_map(|(index, token)| match token {
            TokenTree::Ident(word) => Some((index, word.to_string())),
            _ => None,
        })
        .skip_while(|(_, word)| word == "pub")
        .peekable();
    let is_async = words.next_if(|(_, word)| word == "async").is_some();
    if words.next()?.1 != "fn" {
        return None;
    }
    let (at, name) = words.next()?;

    Some(Declared {
        name,
        is_async,
        parameters: parameters_after(&tokens[at..]),
    })
}

/// What the first parameter list in `tokens` names each parameter.
fn parameters_after(tokens: &[TokenTree]) -> Vec<String> {
    let listed = tokens.iter().find_map(|token| match token {
        TokenTree::Group(group) if group.delimiter() == Delimiter::Parenthesis => {
            Some(group.stream())
        }
        _ => None,
    });
    let parsed = listed.and_then(|listed| {
        syn::parse::Parser::parse2(
            Punctuated::<syn::FnArg, syn::Token![,]>::parse_terminated,
            listed,
        )
        .ok()
    });

    parsed
        .iter()
        .flatten()
        .filter_map(|parameter| match parameter {
            syn::FnArg::Typed(typed) => match typed.pat.as_ref() {
                syn::Pat::Ident(named) => Some(named.ident.to_string()),
                _ => None,
            },
            syn::FnArg::Receiver(_) => None,
        })
        .collect()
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

/// The parameter a repository command is sent to another machine by.
const ROUTED_BY: &str = "path";

/// Parameters that name a file inside the repository a command acts on.
const INSIDE_THE_REPOSITORY: [&str; 3] = ["file_path", "file_paths", "old_path"];

/// Parameters that name the repository a command acts on as the window names it. The
/// routing leaves each as the window wrote it, on purpose: the command writes the name
/// into what it answers, and the window says it back to its own Trunk, which reads the
/// machine out of it.
const AS_THE_WINDOW_NAMES_IT: [&str; 1] = ["asset_repo"];

/// The words a parameter that names a place on a machine is written with.
const PLACE_WORDS: [&str; 2] = ["path", "repo"];

/// The name the window gives the argument a command declares as `parameter`.
fn as_the_window_writes(parameter: &str) -> String {
    let mut words = parameter.split('_');
    let first = words.next().unwrap_or_default().to_string();

    words.fold(first, |written, word| {
        let (initial, rest) = word.split_at(word.len().min(1));
        written + &initial.to_uppercase() + rest
    })
}

/// What keeps the routing from sending `command` to another machine whole: no
/// parameter it is routed by, or a parameter that names a place the routing would
/// leave as the window wrote it.
fn left_unrouted(command: &Declared) -> Vec<String> {
    let routed = command
        .parameters
        .iter()
        .any(|parameter| parameter == ROUTED_BY);
    let unread = command.parameters.iter().filter(|parameter| {
        let names_a_place = PLACE_WORDS.iter().any(|word| parameter.contains(word));
        let read = machines::REPOSITORY_ARGUMENTS
            .contains(&as_the_window_writes(parameter).as_str())
            || INSIDE_THE_REPOSITORY.contains(&parameter.as_str())
            || AS_THE_WINDOW_NAMES_IT.contains(&parameter.as_str());
        names_a_place && !read
    });

    (!routed)
        .then(|| format!("{} takes no `{ROUTED_BY}`", command.name))
        .into_iter()
        .chain(unread.map(|parameter| format!("{} takes `{parameter}`", command.name)))
        .collect()
}

/// Every function in a source that takes the whole `Invoke`, which is how a command
/// is written without `#[tauri::command]`.
fn functions_given_the_invoke(source: &str) -> Vec<String> {
    let mut found = Vec::new();
    collect_given_the_invoke(tokens_of(source), &mut found);
    found
}

fn collect_given_the_invoke(stream: TokenStream, found: &mut Vec<String>) {
    let tokens: Vec<TokenTree> = stream.into_iter().collect();
    for (index, token) in tokens.iter().enumerate() {
        if let TokenTree::Group(group) = token {
            collect_given_the_invoke(group.stream(), found);
        }

        let (true, Some(TokenTree::Ident(name))) =
            (token.to_string() == "fn", tokens.get(index + 1))
        else {
            continue;
        };
        let parameters = tokens[index + 2..].iter().find_map(|token| match token {
            TokenTree::Group(group) if group.delimiter() == Delimiter::Parenthesis => {
                Some(group.stream())
            }
            _ => None,
        });
        let takes_the_invoke = parameters.is_some_and(|parameters| {
            parameters
                .into_iter()
                .any(|token| matches!(token, TokenTree::Ident(named) if named == "Invoke"))
        });
        if takes_the_invoke {
            found.push(name.to_string());
        }
    }
}

/// The registry's own dispatchers take the `Invoke` to hand it to a command.
const DISPATCHERS: [(&str, &str); 2] = [
    ("commands/registry.rs", "handle"),
    ("commands/registry.rs", "served"),
];

/// Each function outside the registry's dispatchers that takes the whole `Invoke`, with
/// the file that declares it.
fn commands_dispatched_by_hand() -> Vec<(String, String)> {
    sources()
        .into_iter()
        .flat_map(|(file, source)| {
            functions_given_the_invoke(&source)
                .into_iter()
                .map(move |name| (file.clone(), name))
        })
        .filter(|(file, name)| !DISPATCHERS.contains(&(file.as_str(), name.as_str())))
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

        let Some((name_index, name)) = called_before(&tokens, index) else {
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

/// The name written before the argument list at `arguments`, past a turbofish, with
/// where it is.
fn called_before(tokens: &[TokenTree], arguments: usize) -> Option<(usize, String)> {
    let before = arguments.checked_sub(1)?;
    let name = if is_punctuation(&tokens[before], '>') {
        before_turbofish(tokens, before)?
    } else {
        before
    };

    match &tokens[name] {
        TokenTree::Ident(called) => Some((name, called.to_string())),
        _ => None,
    }
}

/// Where the name is that the turbofish closing at `close` follows.
fn before_turbofish(tokens: &[TokenTree], close: usize) -> Option<usize> {
    let mut unclosed = 0_usize;
    let mut open = None;
    for index in (0..=close).rev() {
        if is_punctuation(&tokens[index], '>') {
            unclosed += 1;
        } else if is_punctuation(&tokens[index], '<') {
            unclosed -= 1;
        }
        if unclosed == 0 {
            open = Some(index);
            break;
        }
    }

    let name = open?.checked_sub(3)?;
    let is_turbofish =
        is_punctuation(&tokens[name + 1], ':') && is_punctuation(&tokens[name + 2], ':');
    is_turbofish.then_some(name)
}

fn is_punctuation(token: &TokenTree, mark: char) -> bool {
    matches!(token, TokenTree::Punct(punctuation) if punctuation.as_char() == mark)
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
    "commands::registry::served",
];

/// The answer an application built from the repository set alone gives `command`.
fn repository_application_answer(command: &str, arguments: Value) -> Answer {
    let builder = headless::builder()
        .manage(ActivityState::default())
        .invoke_handler(registry::repository::handle);
    let host = Headless::boot(builder).expect("boot the application on the mock runtime");

    calls::answer(host.caller(), command, arguments)
}

/// The answer an application built as a server builds it gives `command`.
fn served_application_answer(command: &str, arguments: Value) -> Answer {
    let data = tempfile::tempdir().unwrap();
    let builder = headless::builder()
        .manage(ActivityState::default())
        .manage(Environment::from_iter([("TRUNK_DATA_DIR", data.path())]))
        .invoke_handler(registry::served);
    let host = Headless::boot(builder).expect("boot the application on the mock runtime");

    calls::answer(host.caller(), command, arguments)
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
            Err(unnameable) => Some(format!(
                "{} has a #[tauri::command] that {unnameable}",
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
        "each command must be named in exactly one of registry::repository, registry::machine and registry::app: {misplaced:#?}"
    );
}

#[test]
fn every_command_dispatched_by_hand_is_in_exactly_one_set() {
    let misplaced: Vec<String> = commands_dispatched_by_hand()
        .iter()
        .filter_map(
            |(file, name)| match sets_naming(name, &COMMAND_SETS).as_slice() {
                [_] => None,
                sets => Some(format!("{file} declares {name}, which is in {sets:?}")),
            },
        )
        .collect();

    assert!(
        misplaced.is_empty(),
        "each function that takes the whole Invoke must be named in exactly one of registry::repository, registry::machine and registry::app: {misplaced:#?}"
    );
}

#[test]
fn no_two_commands_share_a_name() {
    let mut names: Vec<String> = command_sites()
        .into_iter()
        .filter_map(|site| site.declared.ok())
        .map(|command| command.name)
        .chain(
            commands_dispatched_by_hand()
                .into_iter()
                .map(|(_, name)| name),
        )
        .collect();
    names.sort();

    let shared: Vec<&String> = names
        .windows(2)
        .filter(|pair| pair[0] == pair[1])
        .map(|pair| &pair[0])
        .collect();

    assert_eq!(
        shared,
        Vec::<&String>::new(),
        "a set names a command by the last segment of its path, so one name must be one command"
    );
}

/// The names the frontend's `CommandName` lists.
fn commands_the_frontend_names() -> BTreeSet<String> {
    let declaration = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/lib/command-name.ts"),
    )
    .unwrap();

    declaration
        .lines()
        .filter_map(|line| {
            let name = line.trim().strip_prefix("| \"")?;
            Some(name.trim_end_matches(';').trim_end_matches('"').to_owned())
        })
        .collect()
}

#[test]
fn the_frontend_names_every_command_a_window_can_send_and_no_other() {
    let named = commands_the_frontend_names();
    let registered: BTreeSet<String> = [registry::repository::NAMES, registry::app::NAMES]
        .concat()
        .into_iter()
        .map(str::to_owned)
        .collect();

    let unnamed: Vec<&String> = registered.difference(&named).collect();
    let unregistered: Vec<&String> = named.difference(&registered).collect();

    assert_eq!(
        (unnamed, unregistered),
        (vec![], vec![]),
        "src/lib/command-name.ts leaves out the first and names the second, which no command answers"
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
fn every_repository_command_names_its_repository_where_the_routing_reads_it() {
    let unrouted: Vec<String> = command_sites()
        .into_iter()
        .filter_map(|site| site.declared.ok())
        .filter(|command| registry::repository::NAMES.contains(&command.name.as_str()))
        .flat_map(|command| left_unrouted(&command))
        .collect();

    assert!(
        unrouted.is_empty(),
        "a repository command is sent to another machine by its `path`. Any other parameter that names a repository belongs in machines::REPOSITORY_ARGUMENTS, one that names a file inside the repository in INSIDE_THE_REPOSITORY, and one the command writes back for the window in AS_THE_WINDOW_NAMES_IT: {unrouted:#?}"
    );
}

#[test]
fn a_repository_command_without_a_path_is_left_unrouted() {
    let command = Declared {
        name: "render".into(),
        is_async: true,
        parameters: vec!["file_path".into(), "state".into()],
    };

    assert_eq!(left_unrouted(&command), ["render takes no `path`"]);
}

#[test]
fn a_repository_command_that_names_a_place_the_routing_does_not_read_is_left_unrouted() {
    let command = Declared {
        name: "render".into(),
        is_async: true,
        parameters: vec![
            "path".into(),
            "expected_repo_path".into(),
            "old_path".into(),
            "asset_repo".into(),
            "other_repo".into(),
        ],
    };

    assert_eq!(left_unrouted(&command), ["render takes `other_repo`"]);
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
        .filter(|name| {
            repository_application_answer(name, json!({})).err() != Some(not_found(name))
        })
        .collect();

    assert_eq!(answered, Vec::<&str>::new());
}

#[test]
fn an_application_built_from_the_repository_set_answers_a_repository_command() {
    let folder = tempfile::tempdir().unwrap();

    let answer =
        repository_application_answer("enclosing_repository", json!({ "path": folder.path() }));

    assert_eq!(answer.err(), None);
}

#[test]
fn a_server_answers_the_repository_set_and_the_machine_set_and_nothing_else() {
    let answered: Vec<&str> = registry::app::NAMES
        .iter()
        .copied()
        .filter(|name| served_application_answer(name, json!({})).err() != Some(not_found(name)))
        .collect();
    let folder = tempfile::tempdir().unwrap();

    let repository =
        served_application_answer("enclosing_repository", json!({ "path": folder.path() }));
    let machine = served_application_answer("recent_repositories", json!({}));

    assert_eq!(answered, Vec::<&str>::new());
    assert_eq!((repository.err(), machine.err()), (None, None));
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

    let declared = |name: &str, is_async, parameters: &[&str]| {
        Ok(Declared {
            name: name.into(),
            is_async,
            parameters: parameters.iter().map(ToString::to_string).collect(),
        })
    };
    assert_eq!(
        found,
        [
            declared("in_the_open", true, &["path"]),
            declared("behind_an_attribute", false, &[]),
            declared("in_a_macro", true, &[]),
        ]
    );
}

#[test]
fn the_command_scan_reads_what_a_command_names_its_parameters() {
    let source = r"
        #[tauri::command]
        pub async fn generic<R: Runtime>(
            activity: crate::activity::Activity,
            path: String,
            file_paths: Vec<String>,
            state: State<'_, RepoState>,
            app: AppHandle<R>,
        ) -> Result<(), String> {}
    ";

    let found = declared_commands(source);

    let [Ok(command)] = found.as_slice() else {
        panic!("{found:?}");
    };
    assert_eq!(
        command.parameters,
        ["activity", "path", "file_paths", "state", "app"]
    );
}

#[test]
fn the_command_scan_reports_a_command_attribute_it_cannot_read() {
    let source = "#[tauri::command] static NOT_A_FUNCTION: u8 = 0;";

    let found = declared_commands(source);

    assert!(matches!(found.as_slice(), [Err(_)]), "{found:?}");
}

#[test]
fn the_command_scan_reports_a_command_answered_under_another_name() {
    let source = r#"#[tauri::command(rename = "another_name")] async fn renamed() {}"#;

    let found = declared_commands(source);

    assert!(matches!(found.as_slice(), [Err(_)]), "{found:?}");
}

#[test]
fn the_by_hand_scan_reads_each_function_that_takes_the_whole_invoke() {
    let source = r"
        pub(crate) fn by_hand<R: Runtime>(invoke: Invoke<R>) -> bool { true }
        fn takes_the_body(body: InvokeBody) {}
        fn holds_a_handler(handler: fn(Invoke<Wry>) -> bool) {}
        mod inner { fn nested(invoke: tauri::ipc::Invoke<Wry>) -> bool { true } }
    ";

    let found = functions_given_the_invoke(source);

    assert_eq!(found, ["by_hand", "nested"]);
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
fn the_event_scan_reads_a_name_past_a_turbofish() {
    let source = r#"
        fn production(app: &tauri::AppHandle) {
            let _ = app.emit::<()>("method", ());
            let _ = tauri::Emitter::emit::<Vec<u8>>(app, "function", Vec::new());
        }
    "#;

    let found = emitted_events(source);

    assert_eq!(
        found,
        [
            Emitted::Literal("method".into()),
            Emitted::Literal("function".into()),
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
