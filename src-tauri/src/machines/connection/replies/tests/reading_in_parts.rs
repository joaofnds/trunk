use std::collections::VecDeque;
use std::io::{BufReader, Read};

use super::waiting::waiting_for_an_asset_then_a_command;
use crate::machines::Heard;
use crate::machines::connection::replies::deliver;

pub(super) struct InParts {
    parts: VecDeque<Vec<u8>>,
    pub(super) heard: Heard,
    heard_before_each: Vec<bool>,
}

impl Read for InParts {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        self.heard_before_each.push(self.heard.since_asked());
        let part = self.parts.pop_front().unwrap_or_default();
        into[..part.len()].copy_from_slice(&part);

        Ok(part.len())
    }
}

pub(super) fn heard_while_reading(parts: impl IntoIterator<Item = Vec<u8>>) -> Vec<bool> {
    let (link, _bytes, _answers) = waiting_for_an_asset_then_a_command();
    let heard = Heard::default();
    let mut output = InParts {
        parts: parts.into_iter().collect(),
        heard: heard.clone(),
        heard_before_each: Vec::new(),
    };

    deliver(BufReader::new(&mut output), &link, |_| {}, &heard);

    output.heard_before_each
}
