use std::process::Command;
use trunk_review::channel::Channel;
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb::{self, threads};
use trunk_review::target::{Scope, Target};
use trunk_review::thread_state::ThreadState;

use crate::common::context::TestContext;
use crate::fixtures::store::{published_thread_id, seed_reviews};
use crate::fixtures::watch_child::WatchChild;

/// A published review holding one thread anchored to a fresh workdir snapshot
/// of an edited `a.txt`. Returns the review id and the snapshot oid.
fn a_published_thread_on_uncommitted_work(ctx: &TestContext) -> (String, String) {
    use trunk_review::snapshot::SnapshotKind;
    use trunk_review::snapshot_pins;

    let canonical = ctx.repo_path().canonicalize().unwrap();
    let (_, published) = seed_reviews(ctx);
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let snapshot = snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 500).unwrap();

    store
        .write(|tx| {
            threads::insert(
                tx,
                &published,
                threads::NewThread {
                    text: "this uncommitted line is wrong".to_string(),
                    target: Target::Diff {
                        anchor: trunk_review::anchor::Anchor {
                            commit_oid: snapshot.clone(),
                            file_path: "a.txt".to_string(),
                            source: trunk_review::anchor::Source::Diff,
                            side: trunk_review::anchor::Side::New,
                            start_line: 1,
                            end_line: 1,
                        },
                        scope: Scope::Lines,
                    },
                    cached_excerpt: Some("edited".to_string()),
                    delivery: Delivery::Send,
                },
                600,
            )
        })
        .unwrap();

    (published, snapshot)
}

/// The `thread_stale_changed` event was unreachable until something computed
/// the flag: nothing wrote `stale`, so no poll could ever see it differ.
#[test]
fn watch_json_reports_a_thread_going_stale() {
    use trunk_review::reviewdb::stale;
    use trunk_review::snapshot::SnapshotKind;
    use trunk_review::snapshot_pins;

    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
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
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn watch_json_reports_a_review_going_stale_with_its_last_open_thread() {
    use trunk_review::reviewdb::stale;
    use trunk_review::snapshot::SnapshotKind;
    use trunk_review::snapshot_pins;

    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let (published, _) = a_published_thread_on_uncommitted_work(&ctx);
    let note = published_thread_id(&ctx, &published);
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    store
        .write(|tx| {
            threads::set_state(
                tx,
                &canonical,
                &note,
                ThreadState::Done,
                Channel::Human,
                650,
            )
        })
        .unwrap();
    let open_thread = store
        .read(|c| threads::list_for_review(c, &published, Channel::Human))
        .unwrap()
        .into_iter()
        .find(|thread| thread.id != note)
        .expect("the published review has its anchored thread")
        .id;
    let watch = WatchChild::spawn_json(&ctx);

    std::fs::write(ctx.repo_path().join("a.txt"), "edited again").unwrap();
    snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 700).unwrap();
    stale::recompute(&store, &canonical).unwrap();
    let events = [watch.next_event(), watch.next_event()];

    assert_eq!(
        events,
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

#[test]
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn watch_json_reports_a_thread_following_its_rewritten_commit() {
    use trunk_review::anchor::{Anchor, Side, Source};

    let ctx = TestContext::builder()
        .with_file("a.txt", "one\ntwo\nthree\n")
        .with_commit("base")
        .with_remote("origin")
        .with_pushed("origin", "main")
        .with_tracking("origin", "main")
        .with_remote_commit(
            "origin",
            "main",
            "a.txt",
            "zero\none\ntwo\nthree\n",
            "upstream adds zero",
        )
        .with_file("a.txt", "one\ntwo\nthree\nfour\n")
        .with_commit("local adds four")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let written_on = ctx.repo().head().unwrap().target().unwrap().to_string();
    let (_, published) = seed_reviews(&ctx);
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let thread = store
        .write(|tx| {
            threads::insert(
                tx,
                &published,
                threads::NewThread {
                    text: "why four?".to_string(),
                    target: Target::Diff {
                        anchor: Anchor {
                            commit_oid: written_on.clone(),
                            file_path: "a.txt".to_string(),
                            source: Source::Diff,
                            side: Side::New,
                            start_line: 4,
                            end_line: 4,
                        },
                        scope: Scope::Lines,
                    },
                    cached_excerpt: None,
                    delivery: Delivery::Send,
                },
                400,
            )
        })
        .unwrap();
    let watch = WatchChild::spawn_json(&ctx);
    let pulled = Command::new("git")
        .args(["pull", "--rebase", "--quiet"])
        .current_dir(ctx.repo_path())
        .status()
        .unwrap();
    assert!(pulled.success());
    let mut repo = ctx.repo();
    let replayed = repo.head().unwrap().target().unwrap().to_string();
    let captured = trunk_git::graph::capture(&mut repo).unwrap();

    reviewdb::follow::follow(&store, &canonical, &repo, &captured.commits, 500).unwrap();

    assert_eq!(
        watch.next_event(),
        serde_json::json!({
            "event": "thread_followed",
            "review": published,
            "thread": thread,
            "from": written_on,
            "to": replayed,
            "start_line": 5,
            "end_line": 5,
        })
    );
}

#[test]
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn watch_json_reports_a_follow_that_changed_the_threads_lines_before_its_stale_marker() {
    use trunk_review::anchor::{Anchor, Side, Source};

    let ctx = TestContext::builder()
        .with_file("a.txt", "one\ntwo\nthree\nfour\n")
        .with_commit("local adds four")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let written_on = ctx.repo().head().unwrap().target().unwrap().to_string();
    let (_, published) = seed_reviews(&ctx);
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let thread = store
        .write(|tx| {
            threads::insert(
                tx,
                &published,
                threads::NewThread {
                    text: "why four?".to_string(),
                    target: Target::Diff {
                        anchor: Anchor {
                            commit_oid: written_on.clone(),
                            file_path: "a.txt".to_string(),
                            source: Source::Diff,
                            side: Side::New,
                            start_line: 4,
                            end_line: 4,
                        },
                        scope: Scope::Lines,
                    },
                    cached_excerpt: None,
                    delivery: Delivery::Send,
                },
                400,
            )
        })
        .unwrap();
    let watch = WatchChild::spawn_json(&ctx);
    std::fs::write(ctx.repo_path().join("a.txt"), "one\ntwo\nthree\nFOUR\n").unwrap();
    let amended = Command::new("git")
        .args(["commit", "--quiet", "--all", "--amend", "--no-edit"])
        .current_dir(ctx.repo_path())
        .status()
        .unwrap();
    assert!(amended.success());
    let mut repo = ctx.repo();
    let captured = trunk_git::graph::capture(&mut repo).unwrap();

    reviewdb::follow::follow(&store, &canonical, &repo, &captured.commits, 500).unwrap();

    let thread_events: Vec<String> = std::iter::repeat_with(|| watch.next_event())
        .filter(|event| event["thread"] == thread.as_str())
        .take(2)
        .map(|event| event["event"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(thread_events, ["thread_followed", "thread_stale_changed"]);
}

/// A collected anchor is the one staleness case that can never clear: the code
/// is unrecoverable, so the marker must not flicker back off. Non-reversal is
/// asserted as the recompute's own count rather than as a silence over some
/// duration, which would decide pass or fail on a wait.
#[test]
fn watch_json_reports_a_collected_anchor_stale_and_keeps_it_stale() {
    use trunk_review::reviewdb::stale;

    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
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
