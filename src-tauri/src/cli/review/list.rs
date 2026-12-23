//! `trunk review list`: the reviews an agent can read.

use super::output::print;
use std::fmt::Write as _;
use std::io::Write;
use std::path::Path;
use trunk_git::error::TrunkError;
use trunk_review::reviewdb::Store;
use trunk_review::reviewdb::reviews::{self, Review, ReviewState};

pub(super) fn list(store: &Store, canonical: &Path, out: &mut dyn Write) -> Result<(), TrunkError> {
    let listed = store.read(|conn| reviews::list(conn, canonical))?;

    print(out, &render(&listed))
}

/// One markdown bullet per review visible to the agent, in the store's list order.
/// Unsent and archived reviews are absent by contract: the CLI does not
/// serve them, and their existence must not leak.
fn render(listed: &[Review]) -> String {
    listed
        .iter()
        .filter(|r| r.visible_to_agent)
        .fold(String::new(), |mut out, r| {
            let _ = writeln!(
                out,
                "- {} {} \"{}\" ({} {})",
                r.id,
                state_word(r.state),
                r.title,
                r.sent_thread_count,
                if r.sent_thread_count == 1 {
                    "thread"
                } else {
                    "threads"
                },
            );
            out
        })
}

const fn state_word(state: ReviewState) -> &'static str {
    match state {
        ReviewState::Open => "open",
        ReviewState::Stale => "stale",
        ReviewState::Settled => "settled",
    }
}
