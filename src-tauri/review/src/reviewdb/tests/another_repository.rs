//! One store holds every repository's reviews, so an id left in another repository
//! names a row that is there.

use trunk_git::error::Code;

use crate::channel::Channel;
use crate::delivery::Delivery;
use crate::reviewdb::{replies, reviews, threads};
use crate::test_review::ReviewRepo;
use crate::thread_state::ThreadState;

mod a_comment {
    use super::*;

    #[test]
    fn takes_no_reply() {
        let ours = ReviewRepo::empty();
        let comment = ours.beside().comment("theirs");

        let refused = ours.refusal_of(|transaction, repo| {
            let (from, delivery) = (Channel::Human, Delivery::Send);
            replies::add(
                transaction,
                repo,
                &comment,
                "planted",
                from,
                delivery,
                1_001,
            )
        });

        assert_eq!(refused, Code::NotFound);
    }

    #[test]
    fn takes_no_edit() {
        let ours = ReviewRepo::empty();
        let comment = ours.beside().comment("theirs");

        let refused = ours.refusal_of(|transaction, repo| {
            threads::edit(transaction, repo, &comment, "ours", 1_001)
        });

        assert_eq!(refused, Code::NotFound);
    }

    #[test]
    fn takes_no_change_of_state() {
        let ours = ReviewRepo::empty();
        let comment = ours.beside().comment("theirs");

        let refused = ours.refusal_of(|transaction, repo| {
            let (state, from) = (ThreadState::Done, Channel::Human);
            threads::set_state(transaction, repo, &comment, state, from, 1_001)
        });

        assert_eq!(refused, Code::NotFound);
    }

    #[test]
    fn outlives_a_deletion() {
        let ours = ReviewRepo::empty();
        let theirs = ours.beside();
        let comment = theirs.comment("theirs");

        ours.delete_thread(&comment);

        assert_eq!(theirs.only_thread().id, comment);
    }
}

mod a_reply {
    use super::*;

    #[test]
    fn takes_no_edit() {
        let ours = ReviewRepo::empty();
        let theirs = ours.beside();
        let reply = theirs.reply(&theirs.comment("theirs"));

        let refused = ours.refusal_of(|transaction, repo| {
            replies::edit(transaction, repo, &reply, "ours", 1_002)
        });

        assert_eq!(refused, Code::NotFound);
    }

    #[test]
    fn outlives_a_deletion() {
        let ours = ReviewRepo::empty();
        let theirs = ours.beside();
        let comment = theirs.comment("theirs");
        let reply = theirs.reply(&comment);

        ours.delete_reply(&reply);

        assert_eq!(theirs.replies_shown_to(Channel::Human, &comment), [reply]);
    }

    #[test]
    fn stays_unseen() {
        let ours = ReviewRepo::empty();
        let theirs = ours.beside();
        let comment = theirs.comment("theirs");
        let reply = theirs.agent_reply(&comment);

        let changed = ours.mark_seen(&[reply]);

        assert_eq!(changed, 0);
        assert!(!theirs.replies(&comment)[0].seen);
    }
}

mod a_review {
    use super::*;

    #[test]
    fn is_not_listed() {
        let ours = ReviewRepo::empty();
        ours.beside().create_review();

        assert!(ours.reviews().is_empty());
    }

    #[test]
    fn is_not_made_active() {
        let ours = ReviewRepo::empty();
        let review = ours.beside().create_review();

        let refused = ours.refusal_of(|transaction, repo| {
            reviews::set_active_checked(transaction, repo, &review)
        });

        assert_eq!(refused, Code::NotFound);
    }

    #[test]
    fn keeps_its_title() {
        let ours = ReviewRepo::empty();
        let review = ours.beside().create_review();

        let refused = ours.refusal_of(|transaction, repo| {
            reviews::rename(transaction, repo, &review, "Ours", 2_000)
        });

        assert_eq!(refused, Code::NotFound);
    }

    #[test]
    fn keeps_what_it_holds_unsent() {
        let ours = ReviewRepo::empty();
        let theirs = ours.beside();
        theirs.hold("theirs");
        let review = theirs.only_review().id;

        let refused = ours
            .refusal_of(|transaction, repo| reviews::send_batch(transaction, repo, &review, 2_000));

        assert_eq!(refused, Code::NotFound);
        assert_eq!(theirs.review(&review).pending_count, 1);
    }

    #[test]
    fn is_not_archived() {
        let ours = ReviewRepo::empty();
        let theirs = ours.beside();
        let review = theirs.create_review();

        let refused = ours
            .refusal_of(|transaction, repo| reviews::archive(transaction, repo, &review, 2_000));

        assert_eq!(refused, Code::NotFound);
        assert!(!theirs.review(&review).archived);
    }

    #[test]
    fn stays_archived() {
        let ours = ReviewRepo::empty();
        let theirs = ours.beside();
        let review = theirs.create_review();
        theirs.archive(&review, 2_000);

        let refused = ours
            .refusal_of(|transaction, repo| reviews::unarchive(transaction, repo, &review, 3_000));

        assert_eq!(refused, Code::NotFound);
        assert!(theirs.review(&review).archived);
    }

    #[test]
    fn outlives_a_deletion() {
        let ours = ReviewRepo::empty();
        let theirs = ours.beside();
        let review = theirs.create_review();

        ours.delete_review(&review);

        assert_eq!(theirs.only_review().id, review);
    }
}
