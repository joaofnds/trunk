use proc_macro2::{Delimiter, TokenStream, TokenTree};
use serde_json::{Value, json};
use trunk_git::environment::Environment;
use trunk_lib::activity::ActivityState;
use trunk_lib::commands::registry;
use trunk_lib::headless;
use trunk_lib::headless::{Answer, Headless};

use crate::commands::tokens_of;

pub(super) fn given_to(function: &str, source: &str) -> Vec<String> {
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

pub(super) fn repository_application_answer(command: &str, arguments: Value) -> Answer {
    let builder = headless::builder()
        .manage(ActivityState::default())
        .invoke_handler(registry::repository::handle);
    let host = Headless::boot(builder).expect("boot the application on the mock runtime");

    crate::common::calls::answer(host.caller(), command, arguments)
}

pub(super) fn served_application_answer(command: &str, arguments: Value) -> Answer {
    let data = tempfile::tempdir().unwrap();
    let builder = headless::builder()
        .manage(ActivityState::default())
        .manage(Environment::from_iter([("TRUNK_DATA_DIR", data.path())]))
        .invoke_handler(registry::served);
    let host = Headless::boot(builder).expect("boot the application on the mock runtime");

    crate::common::calls::answer(host.caller(), command, arguments)
}

pub(super) fn not_found(command: &str) -> Value {
    json!(format!("Command {command} not found"))
}
