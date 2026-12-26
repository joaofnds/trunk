use crate::anchor::Anchor;
use crate::channel::Channel;
use crate::doc::DocThread;
use crate::doc::input::DocReply;
use crate::doc::tests::fixtures::on_code;
use crate::target::{Scope, Target};

pub(super) fn reply(channel: Channel, text: &str) -> DocReply {
    DocReply {
        text: text.to_string(),
        channel,
    }
}

pub(super) fn on_code_at(anchor: Anchor) -> DocThread {
    DocThread {
        target: Target::Diff {
            anchor,
            scope: Scope::Lines,
        },
        ..on_code("a")
    }
}
