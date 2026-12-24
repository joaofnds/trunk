use trunk_review::channel::Channel;
use trunk_review::reviewdb::ids::{ReviewId, ThreadId};
use trunk_review::reviewdb::{self, reviews, threads};

use crate::cli::fixtures::comments::{add_comment, comment};
use crate::common::context::TestContext;

pub(crate) fn repo_with_one_file() -> TestContext {
    TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build()
}

/// A store seeded the way the app would seed it: one unsent review (title
/// "draft in progress") and one published review (title "ready for reading")
/// with a single thread, both keyed by the repo's canonical path. Returns the
/// two review ids `(unsent, published)`.
pub(crate) fn seed_reviews(ctx: &TestContext) -> (ReviewId, ReviewId) {
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    let unsent = store
        .write(|tx| reviews::create(tx, &canonical, Some("draft in progress"), 100))
        .unwrap();
    let published = store
        .write(|tx| reviews::create(tx, &canonical, Some("ready for reading"), 200))
        .unwrap();
    add_comment(ctx, &published, comment("a note"), 300);

    (unsent, published)
}

pub(crate) fn archive(ctx: &TestContext, review: &ReviewId) {
    let canonical = ctx.repo_path().canonicalize().unwrap();
    reviewdb::open(ctx.data_dir())
        .unwrap()
        .write(|tx| reviews::archive(tx, &canonical, review, 500))
        .unwrap();
}

/// The thread living in the published review seeded by `seed_reviews`.
pub(crate) fn published_thread_id(ctx: &TestContext, published: &ReviewId) -> ThreadId {
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    store
        .read(|c| threads::list_for_review(c, published, Channel::Human))
        .unwrap()
        .first()
        .expect("the published review has a thread")
        .id
        .clone()
}
