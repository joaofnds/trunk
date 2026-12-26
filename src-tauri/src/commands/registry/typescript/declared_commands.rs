use std::collections::HashMap;

use super::commands::{Declared, command_sites};
use crate::commands::registry::{app, repository};

pub(super) fn names_a_window_sends() -> Vec<&'static str> {
    [repository::NAMES, app::NAMES].concat()
}

pub(super) fn declared() -> HashMap<String, Declared> {
    command_sites()
        .into_iter()
        .filter_map(|site| site.declared.ok())
        .map(|command| (command.name.clone(), command))
        .collect()
}
