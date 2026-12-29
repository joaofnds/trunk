use trunk_git::error::Code;

use crate::common::context::TestContext;
use crate::reviews::fixtures::stored::Stored;

mod every_review {
    use super::*;

    #[test]
    fn a_repository_with_none_has_no_active_one() {
        let repo = Stored::new();
        let driver = repo.context.review();

        let read = driver.read_reviews().unwrap();

        assert!(read.reviews.is_empty());
        assert!(read.active.is_none());
    }

    #[test]
    fn the_active_one_comes_with_its_comments_and_their_commits() {
        let repo = Stored::new();
        repo.comment(repo.context.id_of("HEAD"));
        let driver = repo.context.review();

        let read = driver.read_reviews().unwrap();

        let active = read.active.unwrap();
        assert_eq!(active.review_id, read.reviews[0].id);
        assert_eq!(active.comments(), ["about the commit"]);
        assert_eq!(active.commit_subjects(), ["the commit under review"]);
    }

    #[test]
    fn all_are_listed_while_only_the_active_one_is_read() {
        let repo = Stored::new();
        let (_, active) = repo.review_left_for_another();
        let driver = repo.context.review();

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
        let repo = Stored::new();
        let (left, _) = repo.review_left_for_another();
        let driver = repo.context.review();

        let read = driver.read_review(&left).unwrap();

        assert_eq!(read.review_id, left);
        assert_eq!(read.comments(), ["about the commit"]);
        assert_eq!(read.commit_subjects(), ["the commit under review"]);
    }

    #[test]
    fn one_of_another_repository_is_not_found() {
        let repo = Stored::new();
        let theirs = repo.review_of_another_repository();
        let driver = repo.context.review();

        let refused = driver.read_review(&theirs).unwrap_err();

        assert_eq!(refused.code, Code::NotFound);
    }
}

#[test]
fn an_agents_reply_reads_as_seen_once_it_is_marked() {
    let context = TestContext::new_empty();
    let review = context.review();
    let reply = review.comment_an_agent_answers();
    let seen_before = review.only_reply_is_seen();

    review.mark_replies_seen(&[reply]).unwrap();

    assert!(!seen_before);
    assert!(review.only_reply_is_seen());
}
