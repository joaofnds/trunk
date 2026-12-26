use super::{app, machine, repository};
use crate::{activity, machines};

#[test]
fn every_command_an_update_in_preparation_lets_through_is_registered() {
    let registered = [app::NAMES, machine::NAMES, repository::NAMES].concat();

    assert_eq!(
        missing_from(&registered, &activity::FLUSHES),
        [] as [&str; 0]
    );
}

#[test]
fn every_command_named_to_another_machine_is_one_a_machine_answers() {
    let answered = [machine::NAMES, repository::NAMES].concat();

    assert_eq!(missing_from(&answered, &machines::NAMED), [] as [&str; 0]);
}

fn missing_from<'a>(registered: &[&str], named: &[&'a str]) -> Vec<&'a str> {
    named
        .iter()
        .copied()
        .filter(|name| !registered.contains(name))
        .collect()
}
