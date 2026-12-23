use trunk_review::delivery::Delivery;
use trunk_review::reviewdb::{self, threads};
use trunk_review::target::{Scope, Target};

use crate::common::context::TestContext;

/// Add a thread to `review` pinned to line 1 of the repo's `a.txt`, the shape
/// a comment on a file no pending change touches takes. `stale` marks it the
/// way a recompute would once the pinned block has left the file.
pub fn seed_current_file_thread(ctx: &TestContext, review: &str, stale: bool) {
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    store
        .write(|tx| {
            let id = threads::insert(
                tx,
                review,
                threads::NewThread {
                    text: "this constant needs a name".to_string(),
                    target: Target::CurrentFile {
                        pin: trunk_review::content_pin::ContentPin {
                            file_path: "a.txt".to_string(),
                            block: "one".to_string(),
                            ordinal: 0,
                            start_line: 1,
                            end_line: 1,
                        },
                        scope: Scope::Lines,
                    },
                    cached_excerpt: Some("one".to_string()),
                    delivery: Delivery::Send,
                },
                500,
            )?;
            if stale {
                tx.execute("UPDATE threads SET stale = 1 WHERE id = ?1", [&id])
                    .unwrap();
            }
            Ok(())
        })
        .unwrap();
}

/// A sent comment on the whole of `a.txt` ("one\ntwo\nthree"), as the
/// composer's whole-file action saves it: pinned to every line, no excerpt.
pub fn seed_whole_file_thread(ctx: &TestContext, review: &str) -> String {
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    store
        .write(|tx| {
            threads::insert(
                tx,
                review,
                threads::NewThread {
                    text: "split this file up".to_string(),
                    target: Target::CurrentFile {
                        pin: trunk_review::content_pin::ContentPin {
                            file_path: "a.txt".to_string(),
                            block: "one\ntwo\nthree".to_string(),
                            ordinal: 0,
                            start_line: 1,
                            end_line: 3,
                        },
                        scope: Scope::WholeFile,
                    },
                    cached_excerpt: Some("one\ntwo\nthree".to_string()),
                    delivery: Delivery::Send,
                },
                500,
            )
        })
        .unwrap()
}

/// Seed the published review with one anchored thread carrying an excerpt and
/// one agent reply, so the `thread` verb has every part of a chain to print.
/// Returns the anchored thread's id.
pub fn seed_anchored_thread(ctx: &TestContext, published: &str) -> String {
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let thread_id = store
        .write(|tx| {
            threads::insert(
                tx,
                published,
                threads::NewThread {
                    text: "please rename this\nand mind the second line".to_string(),
                    target: Target::Diff {
                        anchor: trunk_review::anchor::Anchor {
                            commit_oid: "abc123def4567".to_string(),
                            file_path: "a.txt".to_string(),
                            source: trunk_review::anchor::Source::Diff,
                            side: trunk_review::anchor::Side::New,
                            start_line: 3,
                            end_line: 5,
                        },
                        scope: Scope::Lines,
                    },
                    cached_excerpt: Some("EXCERPT_TOKEN line".to_string()),
                    delivery: Delivery::Send,
                },
                500,
            )
        })
        .unwrap();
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
