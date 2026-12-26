use trunk_review::content_pin::ContentPin;
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb;
use trunk_review::reviewdb::ids::{ReviewId, ThreadId};
use trunk_review::target::{Scope, Target};
use trunk_review::test_review::Comment;

use crate::cli::fixtures::comments::add_comment;
use crate::common::context::TestContext;

pub(crate) fn seed_current_file_thread(ctx: &TestContext, review: &ReviewId) -> ThreadId {
    let comment = Comment::saying("this constant needs a name")
        .on(Target::CurrentFile {
            pin: ContentPin {
                file_path: "a.txt".to_string(),
                block: "one".to_string(),
                ordinal: 0,
                start_line: 1,
                end_line: 1,
            },
            scope: Scope::Lines,
        })
        .quoting("one");
    add_comment(ctx, review, comment, 500)
}

pub(crate) fn seed_whole_file_thread(ctx: &TestContext, review: &ReviewId) -> ThreadId {
    let comment = Comment::saying("split this file up")
        .on(Target::CurrentFile {
            pin: ContentPin {
                file_path: "a.txt".to_string(),
                block: "one\ntwo\nthree".to_string(),
                ordinal: 0,
                start_line: 1,
                end_line: 3,
            },
            scope: Scope::WholeFile,
        })
        .quoting("one\ntwo\nthree");
    add_comment(ctx, review, comment, 500)
}

pub(crate) fn mark_stale(ctx: &TestContext, thread: &ThreadId) {
    reviewdb::open(ctx.data_dir())
        .unwrap()
        .write(|tx| {
            tx.execute("UPDATE threads SET stale = 1 WHERE id = ?1", [thread])
                .unwrap();
            Ok(())
        })
        .unwrap();
}

pub(crate) fn seed_anchored_thread(ctx: &TestContext, published: &ReviewId) -> ThreadId {
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let thread_id = add_comment(
        ctx,
        published,
        Comment::saying("please rename this\nand mind the second line")
            .on_lines("a.txt", 3..=5)
            .quoting("EXCERPT_TOKEN line"),
        500,
    );
    let canonical = ctx.repo_path().canonicalize().unwrap();
    store
        .write(|tx| {
            trunk_review::reviewdb::replies::add(
                tx,
                &canonical,
                &thread_id,
                "REPLY_TOKEN body",
                trunk_review::channel::Channel::Agent,
                Delivery::Send,
                700,
            )
        })
        .unwrap();

    thread_id
}
