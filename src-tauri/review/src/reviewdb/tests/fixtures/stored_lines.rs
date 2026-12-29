use std::ops::RangeInclusive;

use crate::reviewdb::statements::Statements;
use crate::test_review::ReviewRepo;

/// The lines need not be a run Trunk takes a comment on.
pub(crate) fn a_comment_stored_on(lines: RangeInclusive<u32>) -> ReviewRepo {
    let repo = ReviewRepo::new();
    repo.comment_on(repo.context.id_of("HEAD"), 1_000);
    repo.store_comments_on(lines);

    repo
}

impl ReviewRepo {
    pub(crate) fn store_comments_on(&self, lines: RangeInclusive<u32>) {
        self.store
            .write(|transaction| {
                transaction.run(
                    "UPDATE threads SET start_line = ?1, end_line = ?2",
                    [lines.start(), lines.end()],
                )
            })
            .unwrap();
    }
}
