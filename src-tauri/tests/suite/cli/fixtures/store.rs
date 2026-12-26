use trunk_git::commit_id::CommitId;
use trunk_review::anchor::Anchor;
use trunk_review::channel::Channel;
use trunk_review::reviewdb::ids::{ReviewId, ThreadId};
use trunk_review::reviewdb::{self, reviews, threads};
use trunk_review::test_review::{Comment, lines_of};

use crate::cli::fixtures::comments::add_comment;
use crate::common::context::TestContext;

pub(crate) fn repo_with_one_file() -> TestContext {
    TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build()
}

pub(crate) fn bare_repository() -> TestContext {
    let dir = tempfile::tempdir().unwrap();
    git2::Repository::init_bare(dir.path()).unwrap();

    TestContext::from(dir)
}

pub(crate) fn comment_in_the_window(ctx: &TestContext) {
    let anchor = Anchor {
        commit_oid: CommitId::repeating('a'),
        lines: lines_of("a.txt", 1..=1),
    };

    ctx.review().add_thread("a note", &anchor, "+one").unwrap();
}

pub(crate) fn seed_reviews(ctx: &TestContext) -> (ReviewId, ReviewId) {
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    let titled = |title, now| {
        store
            .write(|tx| {
                let id = reviews::create(tx, &canonical, now)?;
                reviews::rename(tx, &canonical, &id, title, now)?;
                Ok(id)
            })
            .unwrap()
    };
    let unsent = titled("draft in progress", 100);
    let published = titled("ready for reading", 200);
    add_comment(ctx, &published, Comment::saying("a note"), 300);

    (unsent, published)
}

pub(crate) fn archive(ctx: &TestContext, review: &ReviewId) {
    let canonical = ctx.repo_path().canonicalize().unwrap();
    reviewdb::open(ctx.data_dir())
        .unwrap()
        .write(|tx| reviews::archive(tx, &canonical, review, 500))
        .unwrap();
}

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
