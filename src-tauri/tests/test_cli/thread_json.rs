use trunk_review::channel::Channel;
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb::{self, threads};
use trunk_review::target::Target;
use trunk_review::thread_state::ThreadState;

use crate::common::context::TestContext;
use crate::fixtures::binary::trunk_review_in;
use crate::fixtures::store::{published_thread_id, seed_reviews};
use crate::fixtures::threads::seed_anchored_thread;

#[test]
fn cli_thread_json_speaks_the_watch_field_vocabulary() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let (_, published) = seed_reviews(&ctx);
    let anchored = seed_anchored_thread(&ctx, &published);

    let threads = trunk_review_in(
        ctx.repo_path(),
        &["threads", &published, "--json"],
        ctx.data_dir(),
    );
    let one = trunk_review_in(
        ctx.repo_path(),
        &["thread", &anchored, "--json"],
        ctx.data_dir(),
    );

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
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let (_, published) = seed_reviews(&ctx);
    let anchored = seed_anchored_thread(&ctx, &published);
    let last_action = || {
        let out = trunk_review_in(
            ctx.repo_path(),
            &["thread", &anchored, "--json"],
            ctx.data_dir(),
        );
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
#[test]
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn json_omits_absent_anchor_and_commit_keys_like_watch_does() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let (_, published) = seed_reviews(&ctx);
    let anchored = seed_anchored_thread(&ctx, &published);
    let untargeted = published_thread_id(&ctx, &published);
    let commit_level = {
        let store = reviewdb::open(ctx.data_dir()).unwrap();
        store
            .write(|tx| {
                threads::insert(
                    tx,
                    &published,
                    threads::NewThread {
                        text: "commit note".to_string(),
                        target: Target::Commit("deadbeefcafebabe1234".to_string()),
                        cached_excerpt: None,
                        delivery: Delivery::Send,
                    },
                    970,
                )
            })
            .unwrap()
    };

    let index = trunk_review_in(
        ctx.repo_path(),
        &["threads", &published, "--json"],
        ctx.data_dir(),
    );

    let stdout = String::from_utf8_lossy(&index.stdout);
    let object_for = |id: &str| -> serde_json::Map<String, serde_json::Value> {
        stdout
            .lines()
            .map(|l| serde_json::from_str::<serde_json::Value>(l).expect("one object per line"))
            .find(|v| v["thread"] == id)
            .expect("the thread is indexed")
            .as_object()
            .expect("each line is an object")
            .clone()
    };
    let anchored_json = object_for(&anchored);
    assert!(
        anchored_json.contains_key("anchor") && !anchored_json.contains_key("commit_oid"),
        "an anchored thread carries anchor alone, got {anchored_json:?}",
    );
    let commit_json = object_for(&commit_level);
    assert!(
        commit_json.contains_key("commit_oid") && !commit_json.contains_key("anchor"),
        "a commit-level thread carries commit_oid alone, got {commit_json:?}",
    );
    let untargeted_json = object_for(&untargeted);
    assert!(
        !untargeted_json.contains_key("anchor") && !untargeted_json.contains_key("commit_oid"),
        "a thread with no target carries neither, got {untargeted_json:?}",
    );

    let one = trunk_review_in(
        ctx.repo_path(),
        &["thread", &untargeted, "--json"],
        ctx.data_dir(),
    );
    let chain: serde_json::Value =
        serde_json::from_str(String::from_utf8_lossy(&one.stdout).trim()).unwrap();
    let chain = chain.as_object().unwrap();
    assert!(
        !chain.contains_key("anchor") && !chain.contains_key("commit_oid"),
        "the thread verb must omit them too, got {chain:?}",
    );
}

#[test]
fn thread_json_reads_the_same_once_the_app_has_shown_its_reply() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let (_, published) = seed_reviews(&ctx);
    let thread_id = published_thread_id(&ctx, &published);
    trunk_review_in(
        ctx.repo_path(),
        &["reply", &thread_id, "an answer"],
        ctx.data_dir(),
    );
    let read = || {
        trunk_review_in(
            ctx.repo_path(),
            &["thread", &thread_id, "--json"],
            ctx.data_dir(),
        )
    };
    let before = read();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let reply_ids: Vec<String> = store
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
