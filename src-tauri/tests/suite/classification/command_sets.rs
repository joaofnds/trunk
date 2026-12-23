use crate::commands::{Declared, as_the_window_writes, command_sites, sources};
use trunk_lib::commands::registry;
use trunk_lib::machines;

use crate::classification::fixtures::invokes::functions_given_the_invoke;
use crate::classification::fixtures::named_sets::sets_naming;
use crate::classification::fixtures::parameters::named_strings;

const COMMAND_SETS: [(&str, &[&str]); 3] = [
    ("repository", registry::repository::NAMES),
    ("machine", registry::machine::NAMES),
    ("app", registry::app::NAMES),
];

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

/// What keeps the routing from sending `command` to another machine whole: no
/// parameter it is routed by, or a parameter that names a place the routing would
/// leave as the window wrote it.
fn left_unrouted(command: &Declared) -> Vec<String> {
    let names = || {
        command
            .parameters
            .iter()
            .map(|parameter| parameter.name.as_str())
    };
    let routed = names().any(|parameter| parameter == ROUTED_BY);
    let unread = names().filter(|parameter| {
        let names_a_place = PLACE_WORDS.iter().any(|word| parameter.contains(word));
        let read = machines::REPOSITORY_ARGUMENTS
            .contains(&as_the_window_writes(parameter).as_str())
            || INSIDE_THE_REPOSITORY.contains(parameter)
            || AS_THE_WINDOW_NAMES_IT.contains(parameter);
        names_a_place && !read
    });

    (!routed)
        .then(|| format!("{} takes no `{ROUTED_BY}`", command.name))
        .into_iter()
        .chain(unread.map(|parameter| format!("{} takes `{parameter}`", command.name)))
        .collect()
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
        parameters: named_strings(&["file_path", "state"]),
        reply: "()".into(),
    };

    assert_eq!(left_unrouted(&command), ["render takes no `path`"]);
}

#[test]
fn a_repository_command_that_names_a_place_the_routing_does_not_read_is_left_unrouted() {
    let command = Declared {
        name: "render".into(),
        is_async: true,
        parameters: named_strings(&[
            "path",
            "expected_repo_path",
            "old_path",
            "asset_repo",
            "other_repo",
        ]),
        reply: "()".into(),
    };

    assert_eq!(left_unrouted(&command), ["render takes `other_repo`"]);
}
