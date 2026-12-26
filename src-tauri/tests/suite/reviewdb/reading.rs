use std::path::{Path, PathBuf};

use trunk_git::commit_id::CommitId;
use trunk_git::error::Code;
use trunk_review::reviewdb::ids::ReviewId;
use trunk_review::reviewdb::{self, Store};
use trunk_review::submission::submit;

use crate::common::context::TestContext;
use crate::common::review_comments::comment_on;
use crate::review_driver::ReviewContents;

fn a_commit() -> (TestContext, Store, PathBuf) {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("the commit under review")
        .build();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let canonical = ctx.repo_path().canonicalize().unwrap();

    (ctx, store, canonical)
}

fn head(ctx: &TestContext) -> CommitId {
    ctx.repo().head().unwrap().target().unwrap().into()
}

fn the_active_review(store: &Store, repo: &Path) -> ReviewId {
    store
        .read(|conn| reviewdb::reviews::active(conn, repo))
        .unwrap()
        .unwrap()
}

fn a_review_left_for_another(ctx: &TestContext, store: &Store) -> (ReviewId, ReviewId) {
    let canonical = ctx.repo_path().canonicalize().unwrap();
    submit(store, &canonical, comment_on(head(ctx)), 1_000).unwrap();
    let left = the_active_review(store, &canonical);
    let active = store
        .write(|tx| reviewdb::reviews::create_active(tx, &canonical, 0))
        .unwrap();

    (left, active)
}

fn comments(contents: &ReviewContents) -> Vec<&str> {
    contents.threads.iter().map(|t| t.text.as_str()).collect()
}

fn commits(contents: &ReviewContents) -> Vec<&str> {
    contents
        .commits
        .iter()
        .map(|c| c.summary.as_str())
        .collect()
}

mod every_review {
    use super::*;

    #[test]
    fn a_repository_with_none_has_no_active_one() {
        let (ctx, _store, _) = a_commit();
        let driver = ctx.review();

        let read = driver.read_reviews().unwrap();

        assert!(read.reviews.is_empty());
        assert!(read.active.is_none());
    }

    #[test]
    fn the_active_one_comes_with_its_comments_and_their_commits() {
        let (ctx, store, canonical) = a_commit();
        submit(&store, &canonical, comment_on(head(&ctx)), 1_000).unwrap();
        let driver = ctx.review();

        let read = driver.read_reviews().unwrap();

        let active = read.active.unwrap();
        assert_eq!(active.review_id, read.reviews[0].id);
        assert_eq!(comments(&active), ["about the commit"]);
        assert_eq!(commits(&active), ["the commit under review"]);
    }

    #[test]
    fn all_are_listed_while_only_the_active_one_is_read() {
        let (ctx, store, _) = a_commit();
        let (_, active) = a_review_left_for_another(&ctx, &store);
        let driver = ctx.review();

        let read = driver.read_reviews().unwrap();

        assert_eq!(read.reviews.len(), 2);
        let shown = read.active.unwrap();
        assert_eq!(shown.review_id, active);
        assert!(shown.threads.is_empty());
    }
}

mod one_review {
    use super::*;

    #[test]
    fn it_is_read_without_being_the_active_one() {
        let (ctx, store, _) = a_commit();
        let (left, _) = a_review_left_for_another(&ctx, &store);
        let driver = ctx.review();

        let read = driver.read_review(&left).unwrap();

        assert_eq!(read.review_id, left);
        assert_eq!(comments(&read), ["about the commit"]);
        assert_eq!(commits(&read), ["the commit under review"]);
    }

    #[test]
    fn one_of_another_repository_is_not_found() {
        let (ctx, store, canonical) = a_commit();
        let elsewhere = canonical.join("elsewhere");
        submit(
            &store,
            &elsewhere,
            comment_on(CommitId::repeating('a')),
            1_000,
        )
        .unwrap();
        let theirs = the_active_review(&store, &elsewhere);
        let driver = ctx.review();

        let refused = driver.read_review(&theirs).unwrap_err();

        assert_eq!(refused.code, Code::NotFound);
    }
}
