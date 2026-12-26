mod payloads;

use super::generated_file::GeneratedFile;
use crate::serve::PUSHED_EVENTS;
use payloads::{Payloads, about_a_repository, written_from_the_events};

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
