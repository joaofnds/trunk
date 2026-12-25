use trunk_git::commit_id::CommitId;
use trunk_review::channel::Channel;
use trunk_review::reviewdb::ids::{ReplyId, ReviewId, ThreadId};
use trunk_review::reviewdb::{self, threads};
use trunk_review::target::Target;
use trunk_review::thread_state::ThreadState;

use crate::cli::fixtures::binary::review_cli;
use crate::cli::fixtures::comments::{add_comment, comment_on};
use crate::cli::fixtures::store::{published_thread_id, repo_with_one_file, seed_reviews};
use crate::cli::fixtures::threads::seed_anchored_thread;
use crate::common::context::TestContext;

#[test]
fn cli_thread_json_speaks_the_watch_field_vocabulary() {
    let ctx = repo_with_one_file();
    let (_, published) = seed_reviews(&ctx);
    let anchored = seed_anchored_thread(&ctx, &published);

    let threads = review_cli(&ctx, &["threads", published.as_str(), "--json"]);
    let one = review_cli(&ctx, &["thread", anchored.as_str(), "--json"]);

    let indexed: serde_json::Value = String::from_utf8_lossy(&threads.stdout)
        .lines()
        .map(|l| serde_json::from_str::<serde_json::Value>(l).expect("each line is one object"))
        .find(|v| v["thread"] == anchored.as_str())
        .expect("the anchored thread is in the index");
    assert_eq!(indexed["review"], published.as_str());
    assert_eq!(indexed["state"], "open");
    assert_eq!(indexed["anchor"]["file_path"], "a.txt");
    assert_eq!(indexed["anchor"]["start_line"], 3);

    let chain: serde_json::Value =
        serde_json::from_str(String::from_utf8_lossy(&one.stdout).trim()).unwrap();
    assert_eq!(chain["review"], published.as_str());
    assert_eq!(chain["thread"], anchored.as_str());
    assert_eq!(
        chain["text"],
        "please rename this\nand mind the second line"
    );
    assert_eq!(chain["anchor"]["side"], "New");
    assert_eq!(chain["replies"][0]["channel"], "agent");
    assert_eq!(chain["replies"][0]["text"], "REPLY_TOKEN body");
    assert_eq!(chain["allowed_transitions"][0], "addressed");
}

#[test]
fn cli_thread_json_names_whose_action_came_last() {
    let ctx = repo_with_one_file();
    let (_, published) = seed_reviews(&ctx);
    let anchored = seed_anchored_thread(&ctx, &published);
    let last_action = || {
        let out = review_cli(&ctx, &["thread", anchored.as_str(), "--json"]);
        let chain: serde_json::Value =
            serde_json::from_str(String::from_utf8_lossy(&out.stdout).trim()).unwrap();
        chain["last_action"].clone()
    };
    let answered = last_action();

    let canonical = ctx.repo_path().canonicalize().unwrap();
    reviewdb::open(ctx.data_dir())
        .unwrap()
        .write(|tx| {
            threads::set_state(
                tx,
                &canonical,
                &anchored,
                ThreadState::Dismissed,
                Channel::Human,
                900,
            )
        })
        .unwrap();
    let after_the_reviewer_dismisses = last_action();

    assert_eq!(answered, "agent");
    assert_eq!(after_the_reviewer_dismisses, "human");
}

/// `watch` omits an absent `anchor` or `commit_oid` rather than sending null,
/// so a reader tells a thread's shape by which key is present. The docs
/// promise one reader parses both streams, which only holds if these verbs
/// omit them too.
mod json_names_only_the_location_a_thread_has {
    use super::*;

    fn location_keys(thread: &serde_json::Value) -> Vec<&str> {
        ["anchor", "commit_oid"]
            .into_iter()
            .filter(|key| thread.get(key).is_some())
            .collect()
    }

    fn indexed(ctx: &TestContext, review: &ReviewId, thread: &ThreadId) -> serde_json::Value {
        let index = review_cli(ctx, &["threads", review.as_str(), "--json"]);
        String::from_utf8_lossy(&index.stdout)
            .lines()
            .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
            .find(|indexed| indexed["thread"] == thread.as_str())
            .expect("the thread is indexed")
    }

    #[test]
    fn on_an_anchored_thread_in_the_index() {
        let ctx = repo_with_one_file();
        let (_, published) = seed_reviews(&ctx);
        let anchored = seed_anchored_thread(&ctx, &published);

        let thread = indexed(&ctx, &published, &anchored);

        assert_eq!(location_keys(&thread), ["anchor"]);
    }

    #[test]
    fn on_a_commit_level_thread_in_the_index() {
        let ctx = repo_with_one_file();
        let (_, published) = seed_reviews(&ctx);
        let commit = Target::Commit(CommitId::repeating('d'));
        let commit_level = add_comment(&ctx, &published, comment_on("commit note", commit), 970);

        let thread = indexed(&ctx, &published, &commit_level);

        assert_eq!(location_keys(&thread), ["commit_oid"]);
    }

    #[test]
    fn on_a_thread_with_no_target_in_the_index() {
        let ctx = repo_with_one_file();
        let (_, published) = seed_reviews(&ctx);
        let untargeted = published_thread_id(&ctx, &published);

        let thread = indexed(&ctx, &published, &untargeted);

        assert_eq!(location_keys(&thread), [] as [&str; 0]);
    }

    #[test]
    fn on_a_thread_with_no_target_printed_alone() {
        let ctx = repo_with_one_file();
        let (_, published) = seed_reviews(&ctx);
        let untargeted = published_thread_id(&ctx, &published);

        let one = review_cli(&ctx, &["thread", untargeted.as_str(), "--json"]);

        let thread: serde_json::Value = serde_json::from_slice(&one.stdout).unwrap();
        assert_eq!(thread["thread"], untargeted.as_str());
        assert_eq!(location_keys(&thread), [] as [&str; 0]);
    }
}

#[test]
fn thread_json_reads_the_same_once_the_app_has_shown_its_reply() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let (_, published) = seed_reviews(&ctx);
    let thread_id = published_thread_id(&ctx, &published);
    review_cli(&ctx, &["reply", thread_id.as_str(), "an answer"]);
    let read = || review_cli(&ctx, &["thread", thread_id.as_str(), "--json"]);
    let before = read();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let reply_ids: Vec<ReplyId> = store
        .read(|c| {
            reviewdb::replies::list_for_threads(c, std::slice::from_ref(&thread_id), Channel::Human)
        })
        .unwrap()[&thread_id]
        .iter()
        .map(|r| r.id.clone())
        .collect();

    let marked = store
        .write(|tx| reviewdb::replies::mark_seen(tx, &canonical, &reply_ids))
        .unwrap();
    let after = read();

    assert!(before.status.success());
    assert_eq!(
        marked, 1,
        "the mark must write for the sameness to mean anything"
    );
    assert_eq!(
        String::from_utf8_lossy(&after.stdout),
        String::from_utf8_lossy(&before.stdout)
    );
}
