use std::ops::RangeInclusive;

use crate::reviewdb::statements::Statements;
use crate::test_review::ReviewRepo;

/// A comment on `a.txt` whose lines the store holds as `lines`, whether or not they are a
/// run Trunk takes a comment on.
pub(crate) fn a_comment_stored_on(lines: RangeInclusive<u32>) -> ReviewRepo {
    let repo = ReviewRepo::new();
    repo.comment_on(repo.ctx.id_of("HEAD"), 1_000);
    repo.store_comments_on(lines);

    repo
}

impl ReviewRepo {
    pub(crate) fn store_comments_on(&self, lines: RangeInclusive<u32>) {
        self.store
            .write(|tx| {
                tx.run(
                    "UPDATE threads SET start_line = ?1, end_line = ?2",
                    [lines.start(), lines.end()],
                )
            })
            .unwrap();
    }
}
