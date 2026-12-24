use trunk_review::content_pin::ContentPin;
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb;
use trunk_review::reviewdb::ids::{ReviewId, ThreadId};
use trunk_review::reviewdb::threads::NewThread;
use trunk_review::target::{Scope, Target};

use crate::cli::fixtures::comments::{add_comment, comment_on, lines_of, on_lines};
use crate::common::context::TestContext;

/// A comment on line 1 of the repo's `a.txt`, the shape a comment on a file no
/// pending change touches takes.
pub(crate) fn seed_current_file_thread(ctx: &TestContext, review: &ReviewId) -> ThreadId {
    let comment = NewThread {
        cached_excerpt: Some("one".to_string()),
        ..comment_on(
            "this constant needs a name",
            Target::CurrentFile {
                pin: ContentPin {
                    file_path: "a.txt".to_string(),
                    block: "one".to_string(),
                    ordinal: 0,
                    start_line: 1,
                    end_line: 1,
                },
                scope: Scope::Lines,
            },
        )
    };
    add_comment(ctx, review, comment, 500)
}

/// A sent comment on the whole of `a.txt` ("one\ntwo\nthree"), as the
/// composer's whole-file action saves it: pinned to every line, no excerpt.
pub(crate) fn seed_whole_file_thread(ctx: &TestContext, review: &ReviewId) -> ThreadId {
    let comment = NewThread {
        cached_excerpt: Some("one\ntwo\nthree".to_string()),
        ..comment_on(
            "split this file up",
            Target::CurrentFile {
                pin: ContentPin {
                    file_path: "a.txt".to_string(),
                    block: "one\ntwo\nthree".to_string(),
                    ordinal: 0,
                    start_line: 1,
                    end_line: 3,
                },
                scope: Scope::WholeFile,
            },
        )
    };
    add_comment(ctx, review, comment, 500)
}

/// Mark a thread the way a recompute does once the code it names is gone.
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

/// Seed the published review with one anchored thread carrying an excerpt and
/// one agent reply, so the `thread` verb has every part of a chain to print.
/// Returns the anchored thread's id.
pub(crate) fn seed_anchored_thread(ctx: &TestContext, published: &ReviewId) -> ThreadId {
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let thread_id = add_comment(
        ctx,
        published,
        NewThread {
            cached_excerpt: Some("EXCERPT_TOKEN line".to_string()),
            ..comment_on(
                "please rename this\nand mind the second line",
                on_lines(lines_of("a.txt", 3..=5)),
            )
        },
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
