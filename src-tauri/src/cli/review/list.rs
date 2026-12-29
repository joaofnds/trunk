use std::fmt::Write as _;
use std::io::Write;
use std::path::Path;

use trunk_git::error::TrunkError;
use trunk_review::reviewdb::Store;
use trunk_review::reviewdb::reviews::{self, Review, ReviewState};

use super::output::print;

pub(super) fn list(store: &Store, canonical: &Path, out: &mut dyn Write) -> Result<(), TrunkError> {
    let listed = store.read(|connection| reviews::list(connection, canonical))?;

    print(out, &render(&listed))
}

/// Unsent and archived reviews are absent by contract: the CLI does not serve them, and
/// their existence must not leak.
fn render(listed: &[Review]) -> String {
    listed
        .iter()
        .filter(|r| r.visible_to_agent)
        .fold(String::new(), |mut out, review| {
            let _ = writeln!(
                out,
                "- {} {} \"{}\" ({} {})",
                review.id,
                state_word(review.state),
                review.title,
                review.sent_thread_count,
                if review.sent_thread_count == 1 {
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
