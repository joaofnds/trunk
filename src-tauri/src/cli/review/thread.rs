use super::json::{self, ThreadLine};
use super::output::{Format, print};
use serde::Serialize;
use std::io::Write;
use std::path::Path;
use trunk_git::error::TrunkError;
use trunk_review::channel::Channel;
use trunk_review::doc;
use trunk_review::reviewdb::ids::{ReplyId, ReviewId};
use trunk_review::reviewdb::replies::{self, Reply};
use trunk_review::reviewdb::threads::{self, Thread};
use trunk_review::reviewdb::{Store, visible};
use trunk_review::thread_state::ThreadState;

pub(super) fn thread(
    store: &Store,
    canonical: &Path,
    id: &str,
    format: Format,
    out: &mut dyn Write,
) -> Result<(), TrunkError> {
    let text = store.read(|conn| {
        let thread = visible::thread(conn, canonical, id)?;
        let replies =
            replies::list_for_threads(conn, std::slice::from_ref(&thread.id), Channel::Agent)?
                .remove(&thread.id)
                .unwrap_or_default();

        match format {
            Format::Text => {
                let review = thread.review_id.clone();
                let state = thread.state;
                let section = doc::render_thread_doc(conn, canonical, thread, replies)?;
                Ok(with_trailer(&section, &review, state))
            }
            Format::Json => {
                let last_action = threads::last_action(conn, &thread.id)?;
                json::line(&ThreadChain::of(&thread, &replies, last_action))
            }
        }
    })?;

    print(out, &text)
}

fn with_trailer(section: &str, review: &ReviewId, state: ThreadState) -> String {
    let rule = trailer_rule_for(section);

    format!(
        "{section}{rule}\nReview: {review}\nState: {state}\nYou can: {actions}\n",
        state = state.as_str(),
        actions = agent_actions(state),
    )
}

/// The text of the line dividing a thread's document section from the CLI's
/// own trailer, without its leading `#` run. Comment and reply text is
/// reproduced above it and may say anything, including "Review:", so a reader
/// that splits on the trailer's prose splits wherever a replier chose.
const TRAILER_RULE_TEXT: &str = " --- end of comment ---";

/// The rule closing `section`, with a `#` run one longer than the longest one
/// opening a line inside it. Comment and reply text has its leading `#` runs
/// escaped, but the stored excerpt does not: it is fenced, and a fence
/// reproduces the reviewed code verbatim, a line that is itself a copy of this rule
/// included. Whoever wrote the commit under review chooses that
/// content, so a fixed run length lets a source file forge the rule, and an
/// agent splitting at the first one reads the forged `State:` under it as the
/// CLI's answer and skips real work. Outrunning every run in the section
/// leaves the real rule the only line that can open with its own length.
fn trailer_rule_for(section: &str) -> String {
    let longest = section
        .lines()
        .map(|line| line.chars().take_while(|c| *c == '#').count())
        .max()
        .unwrap_or(0);

    format!("{}{TRAILER_RULE_TEXT}", "#".repeat(longest.max(4) + 1))
}

fn agent_actions(state: ThreadState) -> String {
    let verbs: Vec<&str> = std::iter::once("reply")
        .chain(
            state
                .allowed_transitions(Channel::Agent)
                .into_iter()
                .map(claiming_verb),
        )
        .collect();

    verbs.join(", ")
}

/// The CLI verb that moves a thread into `next`. `address` is the agent
/// channel's only claim, so it is the only arm the matrix reaches
/// today; the human's resolutions have no CLI verb at all, which is what
/// stops an agent settling a review. A state with no verb names itself rather
/// than panicking, because this line is printed by a verb an agent runs, and a
/// wrong word there costs less than a crash.
const fn claiming_verb(next: ThreadState) -> &'static str {
    match next {
        ThreadState::Addressed => "address",
        ThreadState::Open | ThreadState::Done | ThreadState::Dismissed => next.as_str(),
    }
}

#[derive(Serialize)]
struct ThreadChain<'a> {
    #[serde(flatten)]
    thread: ThreadLine<'a>,
    channel: Channel,
    #[serde(skip_serializing_if = "Option::is_none")]
    excerpt: Option<&'a str>,
    replies: Vec<ChainReply<'a>>,
    allowed_transitions: Vec<ThreadState>,
    last_action: Channel,
}

#[derive(Serialize)]
struct ChainReply<'a> {
    reply: &'a ReplyId,
    channel: Channel,
    text: &'a str,
}

impl<'a> ThreadChain<'a> {
    fn of(thread: &'a Thread, replies: &'a [Reply], last_action: Channel) -> Self {
        Self {
            thread: ThreadLine::of(&thread.review_id, thread),
            channel: thread.channel,
            excerpt: thread.cached_excerpt.as_deref(),
            replies: replies
                .iter()
                .map(|reply| ChainReply {
                    reply: &reply.id,
                    channel: reply.channel,
                    text: &reply.text,
                })
                .collect(),
            allowed_transitions: thread.state.allowed_transitions(Channel::Agent),
            last_action,
        }
    }
}

#[cfg(test)]
mod tests;
