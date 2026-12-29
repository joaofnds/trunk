use crate::classification::fixtures::invokes::functions_given_the_invoke;
use crate::commands::{Declared, sources};

const ROUTED_BY: &str = "path";
const INSIDE_THE_REPOSITORY: [&str; 3] = ["file_path", "file_paths", "old_path"];

/// Parameters that name the repository a command acts on as the window names it. The
/// routing leaves each as the window wrote it, on purpose: the command writes the name
/// into what it answers, and the window says it back to its own Trunk, which reads the
/// machine out of it.
const AS_THE_WINDOW_NAMES_IT: [&str; 1] = ["asset_repo"];

const PLACE_WORDS: [&str; 2] = ["path", "repo"];

const DISPATCHERS: [(&str, &str); 2] = [
    ("commands/registry.rs", "handle"),
    ("commands/registry.rs", "served"),
];

pub(super) fn left_unrouted(command: &Declared) -> Vec<String> {
    let names = || {
        command
            .parameters
            .iter()
            .map(|parameter| parameter.name.as_str())
    };
    let routed = names().any(|parameter| parameter == ROUTED_BY);
    let unread = names().filter(|parameter| {
        let names_a_place = PLACE_WORDS.iter().any(|word| parameter.contains(word));
        let read = *parameter == ROUTED_BY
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

pub(super) fn commands_dispatched_by_hand() -> Vec<(String, String)> {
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
