use trunk_git::error::Code;

use crate::common::context::TestContext;

fn four_commits() -> TestContext {
    TestContext::builder()
        .with_file("a.txt", "1")
        .with_commit("first")
        .with_file("a.txt", "2")
        .with_commit("second")
        .with_file("a.txt", "3")
        .with_commit("third")
        .with_file("a.txt", "4")
        .with_commit("fourth")
        .build()
}

#[test]
fn adding_a_commit_starts_a_review_that_lists_it() {
    let ctx = four_commits();
    let second = ctx.resolve_ref("HEAD~2").unwrap();
    let review = ctx.review();

    review.add_commit(&second).unwrap();

    assert_eq!(review.commit_summaries(), ["second"]);
}

#[test]
fn removing_a_commit_leaves_the_review_its_other_commits() {
    let ctx = four_commits();
    let second = ctx.resolve_ref("HEAD~2").unwrap();
    let third = ctx.resolve_ref("HEAD~1").unwrap();
    let review = ctx.review();
    review.add_commit(&second).unwrap();
    review.add_commit(&third).unwrap();

    review.remove_commit(&second).unwrap();

    assert_eq!(review.commit_summaries(), ["third"]);
}

#[test]
fn adding_a_range_lists_every_commit_from_its_base_to_its_tip() {
    let ctx = four_commits();
    let second = ctx.resolve_ref("HEAD~2").unwrap();
    let third = ctx.resolve_ref("HEAD~1").unwrap();
    let review = ctx.review();

    review.seed_range(&second, &third).unwrap();

    assert_eq!(review.commit_summaries(), ["third", "second"]);
}

#[test]
fn a_range_whose_base_is_newer_than_its_tip_is_refused() {
    let ctx = four_commits();
    let second = ctx.resolve_ref("HEAD~2").unwrap();
    let third = ctx.resolve_ref("HEAD~1").unwrap();
    let review = ctx.review();

    let refused = review.seed_range(&third, &second).unwrap_err();

    assert_eq!(refused.code, Code::BadRange);
    assert_eq!(review.commit_summaries(), Vec::<String>::new());
}
