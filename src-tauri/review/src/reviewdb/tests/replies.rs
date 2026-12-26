use trunk_git::error::Code;

use crate::channel::Channel;
use crate::delivery::Delivery;
use crate::reviewdb::ids::ReplyId;
use crate::reviewdb::replies;
use crate::reviewdb::tests::fixtures::sent_thread::a_sent_thread;
use crate::test_review::ReviewRepo;
use crate::thread_state::ThreadState;

#[test]
fn a_reply_survives_a_restart() {
    let (repo, thread) = a_sent_thread(ThreadState::Open);
    repo.reply(&thread);

    let reopened = repo.reopened();

    let kept = &reopened.replies(&thread)[0];
    assert_eq!((&*kept.text, kept.channel), ("a reply", Channel::Human));
}

#[test]
fn a_thread_sent_in_a_batch_takes_a_reply() {
    let repo = ReviewRepo::empty();
    let thread = repo.hold("x");
    repo.send(&repo.only_review().id, 1_000);

    let reply = repo.reply(&thread);

    assert_eq!(repo.replies_shown_to(Channel::Agent, &thread), [reply]);
}

#[test]
fn a_deleted_thread_takes_its_replies_with_it() {
    let (repo, thread) = a_sent_thread(ThreadState::Open);
    repo.reply(&thread);

    repo.delete_thread(&thread);

    assert!(repo.replies(&thread).is_empty());
}

#[test]
fn each_thread_lists_only_its_own_replies() {
    let repo = ReviewRepo::empty();
    let (a, b) = (repo.comment("thread a"), repo.comment("thread b"));
    let (on_a, on_b) = (repo.reply(&a), repo.reply(&b));

    let listed: Vec<Vec<ReplyId>> = repo
        .threads()
        .into_iter()
        .map(|stored| stored.replies.into_iter().map(|reply| reply.id).collect())
        .collect();

    assert_eq!(listed, [[on_a], [on_b]]);
}

#[test]
fn replies_written_in_one_second_keep_their_order() {
    let (repo, thread) = a_sent_thread(ThreadState::Open);

    let written = [(); 3].map(|()| repo.reply(&thread));

    assert_eq!(repo.replies_shown_to(Channel::Human, &thread), written);
}

#[test]
fn a_reply_to_another_repositorys_thread_is_refused() {
    let repo = ReviewRepo::empty();
    let elsewhere = ReviewRepo::empty().storing_under(repo.ctx.data_dir());
    let theirs = elsewhere.comment("root");

    let refused = repo
        .store
        .write(|tx| {
            let (from, delivery) = (Channel::Human, Delivery::Send);
            replies::add(
                tx,
                &repo.canonical,
                &theirs,
                "planted",
                from,
                delivery,
                1_001,
            )
        })
        .unwrap_err();

    assert_eq!(refused.code, Code::NotFound);
}

mod shown_to_the_user {
    use super::*;
    use crate::reviewdb::statements::Statements;

    #[test]
    fn an_agent_reply_arrives_unseen() {
        let (repo, thread) = a_sent_thread(ThreadState::Open);

        repo.agent_reply(&thread);

        assert!(!repo.replies(&thread)[0].seen);
    }

    #[test]
    fn a_human_reply_arrives_seen() {
        let (repo, thread) = a_sent_thread(ThreadState::Open);

        repo.reply(&thread);

        assert!(repo.replies(&thread)[0].seen);
    }

    #[test]
    fn an_agent_reply_reads_seen_once_marked() {
        let (repo, thread) = a_sent_thread(ThreadState::Open);
        let reply = repo.agent_reply(&thread);

        let changed = repo.mark_seen(&[reply]);

        assert_eq!(changed, 1);
        assert!(repo.replies(&thread)[0].seen);
    }

    #[test]
    fn marking_a_seen_reply_again_changes_nothing() {
        let (repo, thread) = a_sent_thread(ThreadState::Open);
        let reply = [repo.agent_reply(&thread)];
        repo.mark_seen(&reply);

        let changed = repo.mark_seen(&reply);

        assert_eq!(changed, 0);
    }

    #[test]
    fn another_repositorys_reply_stays_unseen() {
        let repo = ReviewRepo::empty();
        let elsewhere = ReviewRepo::empty().storing_under(repo.ctx.data_dir());
        let theirs = elsewhere.comment("root");
        let reply = elsewhere.agent_reply(&theirs);

        let changed = repo.mark_seen(&[reply]);

        assert_eq!(changed, 0);
        assert!(!elsewhere.replies(&theirs)[0].seen);
    }

    #[test]
    fn a_human_reply_the_store_holds_unseen_stays_unseen() {
        let (repo, thread) = a_sent_thread(ThreadState::Open);
        let reply = repo.reply(&thread);
        repo.store
            .write(|tx| tx.run("UPDATE replies SET seen = 0", []))
            .unwrap();

        let changed = repo.mark_seen(&[reply]);

        assert_eq!(changed, 0);
        assert!(!repo.replies(&thread)[0].seen);
    }

    #[test]
    fn marking_no_replies_changes_nothing() {
        let repo = ReviewRepo::empty();

        assert_eq!(repo.mark_seen(&[]), 0);
    }
}
