use std::ops::RangeInclusive;
use trunk_review::anchor::{Anchor, FileLines, Side, Source};
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb;
use trunk_review::reviewdb::ids::{ReviewId, ThreadId};
use trunk_review::reviewdb::threads::{self, NewThread};
use trunk_review::target::{Scope, Target};

use crate::common::context::TestContext;

/// Save `comment` in `review` at the Unix time `at` and return its thread's id.
pub(crate) fn add_comment(
    ctx: &TestContext,
    review: &ReviewId,
    comment: NewThread,
    at: i64,
) -> ThreadId {
    reviewdb::open(ctx.data_dir())
        .unwrap()
        .write(|tx| threads::insert(tx, review, comment, at))
        .unwrap()
}

/// A sent comment about the review as a whole.
pub(crate) fn comment(text: &str) -> NewThread {
    comment_on(text, Target::None)
}

/// A sent comment that saved no excerpt.
pub(crate) fn comment_on(text: &str, target: Target) -> NewThread {
    NewThread {
        text: text.to_string(),
        target,
        cached_excerpt: None,
        delivery: Delivery::Send,
    }
}

/// `lines` as they read after a commit no test looks up.
pub(crate) fn on_lines(lines: FileLines) -> Target {
    on_lines_in("abc123def4567", lines)
}

pub(crate) fn on_lines_in(commit_oid: &str, lines: FileLines) -> Target {
    Target::Diff {
        anchor: Anchor {
            commit_oid: commit_oid.to_string(),
            lines,
        },
        scope: Scope::Lines,
    }
}

pub(crate) fn lines_of(file: &str, lines: RangeInclusive<u32>) -> FileLines {
    FileLines {
        file_path: file.to_string(),
        source: Source::Diff,
        side: Side::New,
        start_line: *lines.start(),
        end_line: *lines.end(),
    }
}
