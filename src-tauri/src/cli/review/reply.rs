//! `trunk review reply`: answer a thread as the agent.

use super::output::print;
use std::io::{Read, Write};
use std::path::Path;
use trunk_git::error::{Code, TrunkError};
use trunk_review::channel::Channel;
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb::{Store, now_secs, replies, visible};

/// Where the reply body comes from: an argv word, or stdin for multi-line
/// text an agent pipes in.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum ReplyText {
    Inline(String),
    Stdin,
}

impl ReplyText {
    /// Build from clap's `Reply` fields: `text` and `stdin` are declared
    /// `required_unless_present`/`conflicts_with` each other, so
    /// `Cli::try_parse_from` can only ever produce `(Some(_), false)` or
    /// `(None, true)`. Naming both remaining cases as an error, rather than
    /// picking `text` and discarding `stdin`, keeps a second, non-clap
    /// construction site (a test, a future caller) from silently reaching
    /// `run` with the combination clap's grammar was built to forbid.
    ///
    /// # Errors
    ///
    /// Returns a usage error when `text` and `stdin` don't disagree.
    pub(super) fn from_parts(text: Option<String>, stdin: bool) -> Result<Self, TrunkError> {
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

/// Append an agent reply to a thread visible to the agent.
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
    let (thread, reply_id) = store.write(|tx| {
        let thread = visible::thread(tx, canonical, id)?;
        let reply_id = replies::add(
            tx,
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
    let mut buf = String::new();
    std::io::stdin()
        .read_to_string(&mut buf)
        .map_err(|e| TrunkError::new(Code::Io, e.to_string()))?;

    Ok(buf)
}

#[cfg(test)]
mod tests;
