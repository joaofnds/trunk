use trunk_review::reviewdb;
use trunk_review::reviewdb::ids::{ReviewId, ThreadId};
use trunk_review::reviewdb::threads;
use trunk_review::test_review::Comment;

use crate::common::context::TestContext;

pub(crate) fn add_comment(
    ctx: &TestContext,
    review: &ReviewId,
    comment: Comment,
    at: i64,
) -> ThreadId {
    reviewdb::open(ctx.data_dir())
        .unwrap()
        .write(|tx| threads::insert(tx, review, comment.into(), at))
        .unwrap()
}
