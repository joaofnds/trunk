mod answers;

use serde_json::json;
use trunk_lib::commands::registry;

use crate::commands::{mentions, sources, tokens_of};
use answers::{given_to, not_found, repository_application_answer, served_application_answer};

/// The handlers `commands/registry.rs` offers, as a call inside the crate writes them.
const REGISTRY_HANDLERS: [&str; 3] = [
    "commands::registry::handle",
    "commands::registry::repository::handle",
    "commands::registry::served",
];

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
