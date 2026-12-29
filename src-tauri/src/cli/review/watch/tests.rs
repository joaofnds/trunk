mod watch_changes;

use std::path::Path;

use watch_changes::{changes_that_ask_for_an_answer, event_name};

#[test]
fn the_agent_guide_names_every_event_it_tells_the_agent_to_answer_by_its_wire_name() {
    let guide = trunk_review::guide::render(Path::new("/bin/trunk"));

    let unnamed: Vec<String> = changes_that_ask_for_an_answer()
        .iter()
        .map(event_name)
        .filter(|event| !guide.contains(&format!("`{event}`")))
        .collect();
    assert_eq!(
        unnamed,
        Vec::<String>::new(),
        "an agent following the guide never answers these events"
    );
}
