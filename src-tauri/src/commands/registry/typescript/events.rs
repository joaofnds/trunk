use std::collections::BTreeMap;
use std::fmt::Write as _;

use ts_rs::{TS, TypeVisitor as _};

use super::read_only::read_only;
use super::replies::replies;
use super::{GeneratedFile, Types};
use crate::event::Event;
use crate::file_labels::{FILE_LABEL_STYLE_CHANGED, FILE_LABEL_STYLE_SAVE_FAILED};
use crate::machines::MACHINE_CONNECTION_CHANGED;
use crate::menu::{FILE_HISTORY_FIND, REVIEW_TOGGLE, SEARCH_TOGGLE, SETTINGS_OPEN, UPDATES_OPEN};
use crate::repo_changed::REPO_CHANGED;
use crate::serve::PUSHED_EVENTS;
use crate::state::REVIEWS_CHANGED;
use crate::updates::UPDATES_CHANGED;
use crate::watcher::WATCH_UNAVAILABLE;

const HEADER: &str = "\
// Written by `just command-types` from the Rust types the backend's events carry. Change
// the Rust type and run it again.
";

struct Payloads {
    types: Types,
    carried: BTreeMap<&'static str, String>,
}

impl Payloads {
    fn new() -> Self {
        Self {
            types: Types::naming(&[]).importing_from(replies()),
            carried: BTreeMap::new(),
        }
    }

    fn of<Payload: TS + 'static>(mut self, event: &Event<Payload>) -> Self {
        self.types.visit::<Payload>();
        self.carried
            .insert(event.name, read_only(&Payload::name(&self.types.config)));
        self
    }
}

fn about_a_repository(payloads: Payloads) -> Payloads {
    payloads
        .of(&REPO_CHANGED)
        .of(&REVIEWS_CHANGED)
        .of(&WATCH_UNAVAILABLE)
}

fn about_the_app(payloads: Payloads) -> Payloads {
    payloads
        .of(&UPDATES_CHANGED)
        .of(&UPDATES_OPEN)
        .of(&SETTINGS_OPEN)
        .of(&SEARCH_TOGGLE)
        .of(&REVIEW_TOGGLE)
        .of(&FILE_HISTORY_FIND)
        .of(&FILE_LABEL_STYLE_CHANGED)
        .of(&FILE_LABEL_STYLE_SAVE_FAILED)
        .of(&MACHINE_CONNECTION_CHANGED)
}

fn written_from_the_events() -> String {
    let Payloads { types, carried } = about_the_app(about_a_repository(Payloads::new()));
    let imported: Vec<&str> = types.imported.iter().map(String::as_str).collect();
    let mut written = HEADER.to_owned();
    write!(
        written,
        "\nimport type {{ {} }} from \"./command-replies.js\";\n",
        imported.join(", ")
    )
    .unwrap();
    for declaration in types.declarations.values() {
        write!(written, "\nexport {declaration}\n").unwrap();
    }

    written.push_str("\nexport interface EventPayloads {\n");
    for (event, payload) in carried {
        writeln!(written, "\treadonly \"{event}\": {payload};").unwrap();
    }
    written.push_str("}\n");

    written
}

#[test]
fn the_frontend_hears_every_event_with_what_it_carries() {
    let file = GeneratedFile {
        name: "event-payloads.ts",
        contents: written_from_the_events(),
    };

    file.assert_is_current();
}

#[test]
fn a_server_pushes_every_event_about_a_repository() {
    let about: Vec<&str> = about_a_repository(Payloads::new())
        .carried
        .into_keys()
        .collect();

    assert_eq!(about, PUSHED_EVENTS);
}
