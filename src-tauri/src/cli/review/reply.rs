use std::io::{Read, Write};
use std::path::Path;

use trunk_git::error::{Code, TrunkError};
use trunk_review::channel::Channel;
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb::{Store, now_secs, replies, visible};

use super::output::print;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum ReplyText {
    Inline(String),
    Stdin,
}

/// How the caller gave the text of a reply.
pub(super) struct Given {
    pub(super) text: Option<String>,
    pub(super) stdin: bool,
}

impl TryFrom<Given> for ReplyText {
    type Error = TrunkError;

    /// clap only ever produces `(Some(_), false)` or `(None, true)`. The other two are an
    /// error rather than a preference for `text`, so another caller cannot have its
    /// `stdin` dropped in silence.
    fn try_from(Given { text, stdin }: Given) -> Result<Self, TrunkError> {
        match (text, stdin) {
            (Some(text), false) => Ok(Self::Inline(text)),
            (None, true) => Ok(Self::Stdin),
            (text, stdin) => Err(TrunkError::new(
                Code::BadRequest,
                format!(
                    "reply needs exactly one of text or --stdin, got text={text:?} stdin={stdin}"
                ),
            )),
        }
    }
}

pub(super) fn reply(
    store: &Store,
    canonical: &Path,
    id: &str,
    text: ReplyText,
    out: &mut dyn Write,
) -> Result<(), TrunkError> {
    let body = match text {
        ReplyText::Inline(s) => s,
        ReplyText::Stdin => read_stdin()?,
    };

    if body.trim().is_empty() {
        return Err(TrunkError::new(Code::BadRequest, "reply text is empty"));
    }

    let now = now_secs();
    let (thread, reply_id) = store.write(|transaction| {
        let thread = visible::thread(transaction, canonical, id)?;
        let reply_id = replies::add(
            transaction,
            canonical,
            &thread.id,
            &body,
            Channel::Agent,
            Delivery::Send,
            now,
        )?;

        Ok((thread, reply_id))
    })?;

    print(
        out,
        &format!("replied to {} as agent ({reply_id})\n", thread.id),
    )
}

fn read_stdin() -> Result<String, TrunkError> {
    let mut buffer = String::new();
    std::io::stdin().read_to_string(&mut buffer)?;

    Ok(buffer)
}

#[cfg(test)]
mod tests;
