mod names;

use super::{app, machine, repository};
use crate::{activity, machines};
use names::missing_from;

#[test]
fn every_command_an_update_in_preparation_lets_through_is_registered() {
    let registered = [app::NAMES, machine::NAMES, repository::NAMES].concat();

    assert_eq!(
        missing_from(&registered, &activity::FLUSHES),
        Vec::<&str>::new()
    );
}

#[test]
fn every_command_named_to_another_machine_is_one_a_machine_answers() {
    let answered = [machine::NAMES, repository::NAMES].concat();

    assert_eq!(
        missing_from(&answered, &machines::NAMED_COMMANDS),
        Vec::<&str>::new()
    );
}
