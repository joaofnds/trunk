use trunk_review::channel::Channel;
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb::{self, reviews, threads};
use trunk_review::target::Target;

use crate::common::context::TestContext;

/// A store seeded the way the app would seed it: one unsent review (title
/// "draft in progress") and one published review (title "ready for reading")
/// with a single thread, both keyed by the repo's canonical path. Returns the
/// two review ids `(unsent, published)`.
pub fn seed_reviews(ctx: &TestContext) -> (String, String) {
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    let unsent = store
        .write(|tx| reviews::create(tx, &canonical, Some("draft in progress"), 100))
        .unwrap();
    let published = store
        .write(|tx| reviews::create(tx, &canonical, Some("ready for reading"), 200))
        .unwrap();
    store
        .write(|tx| {
            threads::insert(
                tx,
                &published,
                threads::NewThread {
                    text: "a note".to_string(),
                    target: Target::None,
                    cached_excerpt: None,
                    delivery: Delivery::Send,
                },
                300,
            )
        })
        .unwrap();

    (unsent, published)
}

pub fn archive(ctx: &TestContext, review: &str) {
    let canonical = ctx.repo_path().canonicalize().unwrap();
    reviewdb::open(ctx.data_dir())
        .unwrap()
        .write(|tx| reviews::archive(tx, &canonical, review, 500))
        .unwrap();
}

/// The thread living in the published review seeded by `seed_reviews`.
pub fn published_thread_id(ctx: &TestContext, published: &str) -> String {
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    store
        .read(|c| threads::list_for_review(c, published, Channel::Human))
        .unwrap()
        .first()
        .expect("the published review has a thread")
        .id
        .clone()
}
