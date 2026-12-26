use crate::operation::commit::{AmendMessage, NewMessage};

pub(super) fn titled(subject: &str) -> NewMessage {
    NewMessage {
        subject: subject.to_owned(),
        body: None,
    }
}

pub(super) fn retitled(subject: &str) -> AmendMessage {
    AmendMessage::Replace(titled(subject))
}
