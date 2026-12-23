//! The agent guide: the watch-and-reply procedure `trunk review guide` prints
//! for a coding agent the user starts in a repository.

use crate::doc::{
    COMMIT_OVERRIDE, FRESHNESS_RULE, GIT_READ_RULE, GIT_WRITE_BAN, PROVENANCE_RULE,
    UNCOMMITTED_DIFF, WATCH_STALE_DELAY, shell_word,
};
use std::path::Path;

const TEMPLATE: &str = include_str!("guide.md");

/// The guide, with every command spelled through `cli_binary`, the binary that
/// printed it or the `AppImage` file holding it, so the agent reaches that
/// binary's store and never a different `trunk` on its `PATH`.
///
/// The rules it shares with the review document come from there, so the two never
/// tell an agent different things.
#[must_use]
pub fn render(cli_binary: &Path) -> String {
    [
        ("{FRESHNESS_RULE}", FRESHNESS_RULE),
        ("{WATCH_STALE_DELAY}", WATCH_STALE_DELAY),
        ("{PROVENANCE_RULE}", PROVENANCE_RULE),
        ("{UNCOMMITTED_DIFF}", UNCOMMITTED_DIFF),
        ("{GIT_WRITE_BAN}", GIT_WRITE_BAN),
        ("{COMMIT_OVERRIDE}", COMMIT_OVERRIDE),
        ("{GIT_READ_RULE}", GIT_READ_RULE),
        ("{exe}", &shell_word(cli_binary)),
    ]
    .into_iter()
    .fold(TEMPLATE.to_owned(), |guide, (name, text)| {
        guide.replace(name, text)
    })
}

#[cfg(test)]
mod tests;
