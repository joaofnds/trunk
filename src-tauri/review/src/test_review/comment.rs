use std::ops::RangeInclusive;

use trunk_git::commit_id::CommitId;
use trunk_git::line_span::LineSpan;

use crate::anchor::{Anchor, FileLines, Side, Source};
use crate::comment_lines::CommentLines;
use crate::delivery::Delivery;
use crate::reviewdb::threads::NewThread;
use crate::target::{Scope, Target};

/// A comment for a test to leave, sent, and about no code until the test says which.
pub struct Comment(NewThread);

impl Comment {
    #[must_use]
    pub fn saying(text: &str) -> Self {
        Self(NewThread {
            text: text.to_owned(),
            target: Target::None,
            cached_excerpt: None,
            delivery: Delivery::Send,
        })
    }

    #[must_use]
    pub fn on(self, target: Target) -> Self {
        Self(NewThread { target, ..self.0 })
    }

    /// On code no repository holds, where nothing about it matters.
    #[must_use]
    pub fn on_some_code(self) -> Self {
        self.on_lines("src/lib/foo.rs", 12..=34)
            .quoting("let x = 1;")
    }

    /// On lines of a commit no repository holds, where which commit does not matter.
    #[must_use]
    pub fn on_lines(self, file: &str, lines: RangeInclusive<u32>) -> Self {
        self.on_lines_in(CommitId::repeating('a'), file, lines)
    }

    #[must_use]
    pub fn on_lines_in(self, commit: CommitId, file: &str, lines: RangeInclusive<u32>) -> Self {
        self.on(diff_lines(commit, lines_of(file, lines)))
    }

    #[must_use]
    pub fn quoting(self, excerpt: &str) -> Self {
        Self(NewThread {
            cached_excerpt: Some(excerpt.to_owned()),
            ..self.0
        })
    }

    #[must_use]
    pub fn held(self) -> Self {
        self.sent_as(Delivery::Hold)
    }

    #[must_use]
    pub fn sent_as(self, delivery: Delivery) -> Self {
        Self(NewThread { delivery, ..self.0 })
    }
}

impl From<Comment> for NewThread {
    fn from(comment: Comment) -> Self {
        comment.0
    }
}

#[must_use]
pub const fn diff_lines(commit_oid: CommitId, lines: FileLines) -> Target {
    Target::Diff {
        anchor: Anchor { commit_oid, lines },
        scope: Scope::Lines,
    }
}

#[must_use]
pub fn lines_of(file: &str, lines: RangeInclusive<u32>) -> FileLines {
    FileLines {
        file_path: file.to_owned(),
        source: Source::Diff,
        side: Side::New,
        span: CommentLines::stored(lines),
    }
}

/// # Panics
///
/// When no comment is taken on those lines.
#[must_use]
pub fn run_of(lines: RangeInclusive<u32>) -> LineSpan {
    LineSpan::try_from(lines).expect("the test names lines a comment is taken on")
}
