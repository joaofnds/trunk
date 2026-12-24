use std::process::Command;
use trunk_git::test_repo::RemoteCommit;
use trunk_review::anchor::Anchor;
use trunk_review::channel::Channel;
use trunk_review::reviewdb::ids::{ReviewId, ThreadId};
use trunk_review::reviewdb::threads::{self, NewThread};
use trunk_review::reviewdb::{self, stale};
use trunk_review::snapshot::SnapshotKind;
use trunk_review::snapshot_pins;
use trunk_review::thread_state::ThreadState;

use crate::cli::fixtures::comments::{add_comment, comment_on, lines_of, on_lines};
use crate::cli::fixtures::store::{published_thread_id, repo_with_one_file, seed_reviews};
use crate::cli::fixtures::watch_child::WatchChild;
use crate::common::context::TestContext;

/// A published review holding one thread anchored to a fresh workdir snapshot
/// of an edited `a.txt`. Returns the review id and the snapshot oid.
fn a_published_thread_on_uncommitted_work(ctx: &TestContext) -> (ReviewId, String) {
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let (_, published) = seed_reviews(ctx);
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let snapshot = snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 500).unwrap();

    add_comment(
        ctx,
        &published,
        NewThread {
            cached_excerpt: Some("edited".to_string()),
            ..comment_on(
                "this uncommitted line is wrong",
                on_lines(Anchor {
                    commit_oid: snapshot.clone(),
                    ..lines_of("a.txt", 1..=1)
                }),
            )
        },
        600,
    );

    (published, snapshot)
}

#[test]
fn watch_json_reports_a_thread_going_stale() {
    let ctx = repo_with_one_file();
    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let (published, snapshot) = a_published_thread_on_uncommitted_work(&ctx);
    let watch = WatchChild::spawn_json(&ctx);

    std::fs::write(ctx.repo_path().join("a.txt"), "edited again").unwrap();
    {
        let store = reviewdb::open(ctx.data_dir()).unwrap();
        snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 700).unwrap();
        let changed = stale::recompute(&store, &canonical).unwrap();
        assert_eq!(changed, 1, "the thread on {snapshot} must have gone stale");
    }

    let event = watch.next_event();
    assert_eq!(event["event"], "thread_stale_changed");
    assert_eq!(event["review"], published.as_str());
    assert_eq!(event["stale"], true);
}

#[test]
fn watch_json_reports_a_review_going_stale_with_its_last_open_thread() {
    let ctx = repo_with_one_file();
    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let (published, _) = a_published_thread_on_uncommitted_work(&ctx);
    let settled = settle_the_seeded_thread(&ctx, &published);
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let open_thread = store
        .read(|c| threads::list_for_review(c, &published, Channel::Human))
        .unwrap()
        .into_iter()
        .find(|thread| thread.id != settled)
        .expect("the published review has its anchored thread")
        .id;
    let watch = WatchChild::spawn_json(&ctx);

    std::fs::write(ctx.repo_path().join("a.txt"), "edited again").unwrap();
    snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 700).unwrap();
    stale::recompute(&store, &canonical).unwrap();

    assert_eq!(
        [watch.next_event(), watch.next_event()],
        [
            serde_json::json!({
                "event": "review_state_changed",
                "review": published,
                "from": "open",
                "to": "stale",
            }),
            serde_json::json!({
                "event": "thread_stale_changed",
                "review": published,
                "thread": open_thread,
                "stale": true,
            }),
        ],
    );
}

fn settle_the_seeded_thread(ctx: &TestContext, published: &ReviewId) -> ThreadId {
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let thread = published_thread_id(ctx, published);
    let settled = ThreadState::Done;
    reviewdb::open(ctx.data_dir())
        .unwrap()
        .write(|tx| threads::set_state(tx, &canonical, &thread, settled, Channel::Human, 650))
        .unwrap();
    thread
}

mod after_the_commented_commit_is_rewritten {
    use super::*;

    /// Comment on line 4 of `a.txt` as HEAD has it.
    fn comment_on_the_fourth_line(ctx: &TestContext, review: &ReviewId) -> ThreadId {
        let anchor = Anchor {
            commit_oid: head_of(ctx),
            ..lines_of("a.txt", 4..=4)
        };
        add_comment(ctx, review, comment_on("why four?", on_lines(anchor)), 400)
    }

    fn head_of(ctx: &TestContext) -> String {
        ctx.repo().head().unwrap().target().unwrap().to_string()
    }

    fn git(ctx: &TestContext, args: &[&str]) {
        let ran = Command::new("git")
            .args(args)
            .current_dir(ctx.repo_path())
            .status()
            .unwrap();
        assert!(ran.success());
    }

    /// Move the threads of rewritten commits, as the app does when it reads the graph.
    fn follow_rewrites(ctx: &TestContext) {
        let canonical = ctx.repo_path().canonicalize().unwrap();
        let store = reviewdb::open(ctx.data_dir()).unwrap();
        let mut repo = ctx.repo();
        let captured = trunk_git::graph::capture(&mut repo).unwrap();
        trunk_review::follow::follow_while(
            &store,
            &canonical,
            &repo,
            &captured.commits,
            500,
            || true,
        )
        .unwrap();
    }

    #[test]
    fn watch_json_reports_the_thread_following_it() {
        let ctx = TestContext::builder()
            .with_file("a.txt", "one\ntwo\nthree\n")
            .with_commit("base")
            .with_remote("origin")
            .with_pushed("origin", "main")
            .with_tracking("origin", "main")
            .with_remote_commit(RemoteCommit {
                remote: "origin".into(),
                branch: "main".into(),
                path: "a.txt".into(),
                content: "zero\none\ntwo\nthree\n".into(),
                message: "upstream adds zero".into(),
            })
            .with_file("a.txt", "one\ntwo\nthree\nfour\n")
            .with_commit("local adds four")
            .build();
        let (_, published) = seed_reviews(&ctx);
        let thread = comment_on_the_fourth_line(&ctx, &published);
        let written_on = head_of(&ctx);
        let watch = WatchChild::spawn_json(&ctx);
        git(&ctx, &["pull", "--rebase", "--quiet"]);

        follow_rewrites(&ctx);

        assert_eq!(
            watch.next_event(),
            serde_json::json!({
                "event": "thread_followed",
                "review": published,
                "thread": thread,
                "from": written_on,
                "to": head_of(&ctx),
                "start_line": 5,
                "end_line": 5,
            })
        );
    }

    #[test]
    fn watch_json_reports_changed_lines_as_followed_before_stale() {
        let ctx = TestContext::builder()
            .with_file("a.txt", "one\ntwo\nthree\nfour\n")
            .with_commit("local adds four")
            .build();
        let (_, published) = seed_reviews(&ctx);
        let thread = comment_on_the_fourth_line(&ctx, &published);
        let watch = WatchChild::spawn_json(&ctx);
        std::fs::write(ctx.repo_path().join("a.txt"), "one\ntwo\nthree\nFOUR\n").unwrap();
        git(
            &ctx,
            &["commit", "--quiet", "--all", "--amend", "--no-edit"],
        );

        follow_rewrites(&ctx);

        let thread_events: Vec<String> = std::iter::repeat_with(|| watch.next_event())
            .filter(|event| event["thread"] == thread.as_str())
            .take(2)
            .map(|event| event["event"].as_str().unwrap().to_owned())
            .collect();
        assert_eq!(thread_events, ["thread_followed", "thread_stale_changed"]);
    }
}

/// A collected anchor is the one staleness case that can never clear: the code
/// is unrecoverable, so the marker must not flicker back off. Non-reversal is
/// asserted as the recompute's own count rather than as a silence over some
/// duration, which would decide pass or fail on a wait.
#[test]
fn watch_json_reports_a_collected_anchor_stale_and_keeps_it_stale() {
    let ctx = repo_with_one_file();
    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let (published, snapshot) = a_published_thread_on_uncommitted_work(&ctx);
    let watch = WatchChild::spawn_json(&ctx);

    crate::common::snapshots::collect_the_object(&ctx, &snapshot);
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let changed = stale::recompute(&store, &canonical).unwrap();

    assert_eq!(changed, 1, "the thread on {snapshot} must have gone stale");
    let event = watch.next_event();
    assert_eq!(event["event"], "thread_stale_changed");
    assert_eq!(event["review"], published.as_str());
    assert_eq!(event["stale"], true);
    assert_eq!(
        stale::recompute(&store, &canonical).unwrap(),
        0,
        "while the anchor stays collected the verdict cannot change, so no later \
         event can carry stale:false",
    );
}
