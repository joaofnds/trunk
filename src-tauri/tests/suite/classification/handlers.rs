use crate::commands::{mentions, sources, tokens_of};
use proc_macro2::{Delimiter, TokenStream, TokenTree};
use serde_json::{Value, json};
use trunk_git::environment::Environment;
use trunk_lib::activity::ActivityState;
use trunk_lib::commands::registry;
use trunk_lib::headless;
use trunk_lib::headless::{Answer, Headless};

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

    crate::common::calls::answer(host.caller(), command, arguments)
}

/// The answer an application built as a server builds it gives `command`.
fn served_application_answer(command: &str, arguments: Value) -> Answer {
    let data = tempfile::tempdir().unwrap();
    let builder = headless::builder()
        .manage(ActivityState::default())
        .manage(Environment::from_iter([("TRUNK_DATA_DIR", data.path())]))
        .invoke_handler(registry::served);
    let host = Headless::boot(builder).expect("boot the application on the mock runtime");

    crate::common::calls::answer(host.caller(), command, arguments)
}

fn not_found(command: &str) -> Value {
    json!(format!("Command {command} not found"))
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
